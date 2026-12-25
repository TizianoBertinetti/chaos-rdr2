//! El motor corre en un hilo propio con tokio, aparte de la ventana: así el Chaos sigue andando
//! aunque la ventana esté minimizada mientras se juega.
//!
//! - Cada 250 ms: `Chaos::tick`.
//! - Chat y alertas de las plataformas: votos y eventos del stream.
//! - Conexión con el juego: la abre o la cierra según lo que pida el motor (`take_link`).

use crate::bus::Bus;
use crate::engine::{link, link::LinkEvent, Chaos, LinkOrder};
use crate::events::{HubEvent, Platform, PlatformStatus};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio::task::JoinHandle;

const MAX_LOG: usize = 300;
const MAX_CHAT: usize = 80;

/// Una línea del historial: (salió bien, hora, texto).
pub type LogLine = (bool, String, String);

/// Lo que la ventana lee para dibujar.
#[derive(Default)]
pub struct Shared {
    pub status: PlatformStatus,
    pub log: VecDeque<LogLine>,
    /// Últimos mensajes del chat: (plataforma, usuario, texto).
    pub chat: VecDeque<(Platform, String, String)>,
    /// La versión nueva publicada, si hay.
    pub update: Option<String>,
}

pub enum Command {
    /// Conecta los canales dados (los vacíos quedan desconectados).
    Connect(Vec<(Platform, String)>),
    /// Hay que pasarle al juego y al historial lo que dejó el motor después de un cambio desde la ventana.
    Sync,
    /// Mira si el repo (`dueño/nombre`) publicó una versión nueva.
    CheckUpdate(&'static str),
}

pub struct Service {
    pub engine: Arc<Mutex<Chaos>>,
    pub shared: Arc<Mutex<Shared>>,
    commands: UnboundedSender<Command>,
    _thread: std::thread::JoinHandle<()>,
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

fn push_log(shared: &Mutex<Shared>, ok: bool, line: String) {
    crate::logfile::write(&line);
    let mut s = lock(shared);
    s.log.push_back((ok, now(), line));
    while s.log.len() > MAX_LOG {
        s.log.pop_front();
    }
}

impl Service {
    /// `repaint`: avisa a la ventana que hay algo nuevo para dibujar.
    pub fn start(engine: Chaos, repaint: impl Fn() + Send + Sync + 'static) -> Self {
        let engine = Arc::new(Mutex::new(engine));
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (commands, mut command_rx) = unbounded_channel::<Command>();
        let (engine_bg, shared_bg) = (engine.clone(), shared.clone());
        let thread = std::thread::Builder::new()
            .name("chaos-motor".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime de tokio");
                runtime.block_on(async move {
                    let (bus, mut bus_rx) = Bus::new();
                    let (link_tx, mut link_rx) = unbounded_channel::<LinkEvent>();
                    let mut game: Option<UnboundedSender<String>> = None;
                    let mut platforms: Vec<(Platform, JoinHandle<()>)> = Vec::new();
                    let mut ticker = tokio::time::interval(Duration::from_millis(250));
                    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                    let (update_tx, mut update_rx) = unbounded_channel::<String>();
                    loop {
                        // Chat, estado o historial nuevos: la ventana tiene que redibujarse
                        let mut news = false;
                        tokio::select! {
                            _ = ticker.tick() => lock(&engine_bg).tick(),
                            Some(event) = bus_rx.recv() => { news = true; match event {
                                HubEvent::Chat(message) => {
                                    {
                                        let mut s = lock(&shared_bg);
                                        s.chat.push_back((message.platform, message.username.clone(), message.message.clone()));
                                        while s.chat.len() > MAX_CHAT {
                                            s.chat.pop_front();
                                        }
                                    }
                                    lock(&engine_bg).handle_chat(&message);
                                }
                                HubEvent::Alert(alert, _) => {
                                    push_log(&shared_bg, true, format!("Evento: {} de @{} ({})", alert.kind, alert.username, alert.platform));
                                    lock(&engine_bg).handle_alert(&alert);
                                }
                                HubEvent::Status(status) => lock(&shared_bg).status = status,
                                HubEvent::Log(line) => {
                                    let ok = !line.starts_with('×') && !line.starts_with('△');
                                    push_log(&shared_bg, ok, line.trim_start_matches(['○', '×', '△', '※', ' ']).to_string());
                                }
                            }},
                            Some(event) = link_rx.recv() => {
                                let mut e = lock(&engine_bg);
                                match event {
                                    LinkEvent::Connected(connected) => e.on_connection(connected),
                                    LinkEvent::Message(data) => e.on_game_message(&data),
                                    LinkEvent::Failed(error) => e.link_failed(error),
                                    LinkEvent::Rejected(reason) => e.link_rejected(reason),
                                }
                            }
                            Some(version) = update_rx.recv() => {
                                news = true;
                                push_log(&shared_bg, true, format!("Hay una versión nueva: {version}"));
                                lock(&shared_bg).update = Some(version);
                            }
                            command = command_rx.recv() => match command {
                                None => break,
                                Some(Command::Sync) => {}
                                Some(Command::CheckUpdate(repo)) => {
                                    let found = update_tx.clone();
                                    tokio::spawn(async move {
                                        if let Some(version) = crate::update::check(repo).await {
                                            let _ = found.send(version);
                                        }
                                    });
                                }
                                Some(Command::Connect(channels)) => {
                                    for (platform, handle) in platforms.drain(..) {
                                        handle.abort();
                                        bus.set_platform(platform, false, "");
                                    }
                                    for (platform, channel) in channels {
                                        let channel = channel.trim().to_string();
                                        if channel.is_empty() {
                                            continue;
                                        }
                                        push_log(&shared_bg, true, format!("Conectando con {} ({channel})…", platform.label()));
                                        let handle = match platform {
                                            Platform::Kick => crate::kick::spawn(bus.clone(), channel),
                                            Platform::Twitch => crate::twitch::spawn(bus.clone(), channel),
                                            Platform::Youtube => crate::youtube::spawn(bus.clone(), channel),
                                            Platform::Tiktok => crate::tiktok::spawn(bus.clone(), channel),
                                        };
                                        platforms.push((platform, handle));
                                    }
                                }
                            },
                        }
                        // Lo que dejó el motor: órdenes de conexión, mensajes al juego e historial
                        let (orders, outgoing, logs) = {
                            let mut e = lock(&engine_bg);
                            (e.take_link(), e.take_outgoing(), e.take_logs())
                        };
                        // Primero lo pendiente (p. ej. el `idle` de Detener): la conexión vieja lo manda antes de cerrarse
                        if let Some(sender) = &game {
                            for message in outgoing {
                                let _ = sender.send(message.to_string());
                            }
                        }
                        for order in orders {
                            // Soltar el canal cierra la conexión anterior
                            game = None;
                            if let LinkOrder::Start { port, app_connects } = order {
                                let (sender, outgoing) = unbounded_channel();
                                game = Some(sender);
                                let events = link_tx.clone();
                                tokio::spawn(async move {
                                    let emit = move |event| {
                                        let _ = events.send(event);
                                    };
                                    if app_connects {
                                        link::connect(port, outgoing, emit).await;
                                    } else {
                                        link::serve(port, outgoing, emit).await;
                                    }
                                });
                            }
                        }
                        news |= !logs.is_empty();
                        for (ok, line) in logs {
                            push_log(&shared_bg, ok, line);
                        }
                        if lock(&engine_bg).take_changed() || news {
                            repaint();
                        }
                    }
                });
            })
            .expect("hilo del motor");
        Service { engine, shared, commands, _thread: thread }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// Cambia algo del motor desde la ventana y pasa el resultado al juego enseguida.
    pub fn act<R>(&self, action: impl FnOnce(&mut Chaos) -> R) -> R {
        let result = action(&mut lock(&self.engine));
        self.send(Command::Sync);
        result
    }

    pub fn log(&self, ok: bool, line: impl Into<String>) {
        push_log(&self.shared, ok, line.into());
    }
}
