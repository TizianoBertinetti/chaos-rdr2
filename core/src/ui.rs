//! La ventana, igual para los dos juegos: Ronda, Chat, Reglas, Efectos y Juego.
//! Port de `chaos_page.rs` de StreamerHub a egui; la pestaña Juego cambia según el mod.

mod chat;
mod effects;
mod game;
mod round;
mod rules;

use crate::engine::{default_settings, phase_name, Chaos, Game};
use crate::events::Platform;
use crate::mods::{bundled_rdr2_mod, check_rdr2, read_mod_config, ModConfig, Rdr2Check};
use crate::runtime::{lock, Command, Service};
use crate::settings;
use crate::theme::{self, display, t};
use crate::tour::{self, Place, Seen, Target, Tour};
use crate::{logfile, update};
use eframe::egui_wgpu::{wgpu, WgpuSetup, WgpuSetupCreateNew};
use eframe::egui::{self, RichText, Ui};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

const PLATFORMS: [Platform; 4] = [Platform::Kick, Platform::Twitch, Platform::Youtube, Platform::Tiktok];

/// Lo que distingue a cada app.
pub struct GameSpec {
    pub game: Game,
    /// Carpeta de los ajustes dentro de `%APPDATA%`.
    pub app_id: &'static str,
    pub title: &'static str,
    /// La lista de efectos del mod, en JSON.
    pub effects: &'static str,
    /// El ícono de la ventana, en PNG.
    pub icon: &'static [u8],
    /// El repo de GitHub (`dueño/nombre`) donde se publican las releases.
    pub repo: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Round,
    Chat,
    Rules,
    Effects,
    Game,
}

struct SaMod {
    info: Option<ModConfig>,
    chatroom: String,
    drawing: BTreeMap<String, bool>,
    status: Option<(bool, String)>,
    confirm_fix: bool,
}

struct Rdr2Mod {
    check: Rdr2Check,
    /// La carpeta con el mod que viene con la app, si está.
    bundle: Option<std::path::PathBuf>,
    confirm_install: bool,
    timer: bool,
    status: Option<(bool, String)>,
}

pub struct ChaosApp {
    spec: GameSpec,
    service: Service,
    tab: Tab,
    port: String,
    channels: BTreeMap<&'static str, String>,
    query: String,
    category: Option<String>,
    severity: Option<&'static str>,
    selected: BTreeSet<String>,
    sa: SaMod,
    rdr2: Rdr2Mod,
    dirty: bool,
    tour: Tour,
    /// Se guardaron canales desde que empezó la visita guiada.
    tour_saved: bool,
}

pub fn run(spec: GameSpec) -> eframe::Result {
    logfile::init(spec.app_id);
    logfile::write(&format!("{} {} abierta.", spec.app_id, update::VERSION));
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]).with_min_inner_size([820.0, 520.0]).with_title(spec.title);
    // Un PNG roto no debería impedir que abra la app: sin ícono, la ventana usa el del .exe
    if let Ok(icon) = eframe::icon_data::from_png_bytes(spec.icon) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        // Iniciar todos los motores gráficos a la vez ocupa unos 270 MB de más
        if wgpu::Backends::from_env().is_none() && has_opengl() {
            setup.instance_descriptor.backends = wgpu::Backends::GL;
        }
    }
    let title = spec.title;
    let result = eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            style(&cc.egui_ctx, spec.game);
            Ok(Box::new(ChaosApp::new(spec, cc.egui_ctx.clone())))
        }),
    );
    // Sin consola, si la ventana no abre no se vería nada
    if let Err(e) = &result {
        logfile::write(&format!("No se pudo abrir la ventana: {e}"));
        let log = logfile::path().map(|p| p.display().to_string()).unwrap_or_default();
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title(title).set_description(format!("No se pudo abrir la ventana: {e}\n\nDetalle en {log}")).show();
    }
    result
}

/// Si la placa ofrece OpenGL. En una máquina virtual o por escritorio remoto puede faltar.
fn has_opengl() -> bool {
    let mut descriptor = WgpuSetupCreateNew::without_display_handle().instance_descriptor;
    descriptor.backends = wgpu::Backends::GL;
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() else { return false };
    runtime.block_on(wgpu::Instance::new(descriptor).request_adapter(&wgpu::RequestAdapterOptions::default())).is_ok()
}

fn style(ctx: &egui::Context, game: Game) {
    theme::apply(ctx, game);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
    });
}

/// El botón principal de cada panel, con el color de acento del juego.
fn primary(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).strong().color(t().on_accent)).fill(t().accent)
}

fn set(v: &mut Value, pointer: &str, value: Value) {
    if let Some(slot) = v.pointer_mut(pointer) {
        *slot = value;
    }
}

fn number(ui: &mut Ui, v: &mut Value, pointer: &str, range: RangeInclusive<i64>, suffix: &str) -> bool {
    let mut n = v.pointer(pointer).and_then(Value::as_i64).unwrap_or(*range.start());
    let changed = ui.add(egui::DragValue::new(&mut n).range(range).suffix(suffix)).changed();
    if changed {
        set(v, pointer, json!(n));
    }
    changed
}

fn flag(ui: &mut Ui, v: &mut Value, pointer: &str, text: &str) -> bool {
    let mut on = v.pointer(pointer).and_then(Value::as_bool).unwrap_or(false);
    let changed = ui.checkbox(&mut on, text).changed();
    if changed {
        set(v, pointer, json!(on));
    }
    changed
}

fn choice(ui: &mut Ui, id: &str, v: &mut Value, pointer: &str, options: &[(&'static str, &'static str)]) -> bool {
    let current = v.pointer(pointer).and_then(Value::as_str).unwrap_or(options[0].0).to_string();
    let shown = options.iter().find(|(k, _)| *k == current).map_or(options[0].1, |(_, n)| n);
    let mut picked = current.clone();
    egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        for (key, name) in options {
            ui.selectable_value(&mut picked, key.to_string(), *name);
        }
    });
    if picked != current {
        set(v, pointer, json!(picked));
        return true;
    }
    false
}

fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(t().muted).size(12.0));
}

/// Un panel con título. Devuelve dónde quedó, para la visita guiada.
fn panel(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) -> egui::Rect {
    let frame = egui::Frame::group(ui.style()).fill(t().panel).inner_margin(12.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).font(display(17.0)).strong().color(t().accent));
        ui.add_space(4.0);
        // `ui.columns` estira todo a lo ancho: adentro de cada panel, cada cosa con su tamaño
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), body);
    });
    ui.add_space(8.0);
    frame.response.rect
}

impl ChaosApp {
    fn new(spec: GameSpec, ctx: egui::Context) -> Self {
        let (saved, warning) = settings::load(spec.app_id, &default_settings(spec.game));
        let engine = Chaos::new(saved, spec.game, spec.effects);
        let port = engine.port().to_string();
        let channels = PLATFORMS.iter().map(|p| (p.key(), engine.settings["channels"][p.key()].as_str().unwrap_or("").to_string())).collect::<BTreeMap<_, _>>();
        let repaint = ctx.clone();
        let service = Service::start(engine, move || repaint.request_repaint());
        let mut app = ChaosApp {
            spec,
            service,
            tab: Tab::Round,
            port,
            channels,
            query: String::new(),
            category: None,
            severity: None,
            selected: BTreeSet::new(),
            sa: SaMod { info: None, chatroom: String::new(), drawing: BTreeMap::new(), status: None, confirm_fix: false },
            rdr2: Rdr2Mod { check: Rdr2Check::default(), bundle: bundled_rdr2_mod(), confirm_install: false, timer: true, status: None },
            dirty: false,
            tour: Tour::default(),
            tour_saved: false,
        };
        // A quien ya usaba la app no le aparece sola
        let (seen, used) = {
            let e = lock(&app.service.engine);
            (e.settings["tour_seen"].as_bool().unwrap_or(false), app.channels.values().any(|c| !c.trim().is_empty()))
        };
        if !seen && !used {
            app.tour.start();
        }
        let count = lock(&app.service.engine).effects.len();
        app.service.log(true, format!("{} listo: {count} efectos.", app.spec.game.name()));
        if let Some(warning) = warning {
            app.service.log(false, warning);
        }
        app.connect();
        app.check_updates();
        app.reload_mod_files();
        app
    }

    fn connect(&self) {
        let channels = PLATFORMS.iter().map(|p| (*p, self.channels.get(p.key()).cloned().unwrap_or_default())).collect();
        self.service.send(Command::Connect(channels));
    }

    /// Solo si el aviso está prendido.
    fn check_updates(&self) {
        if lock(&self.service.engine).settings["check_updates"].as_bool().unwrap_or(true) {
            self.service.send(Command::CheckUpdate(self.spec.repo));
        }
    }

    fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let snapshot = lock(&self.service.engine).settings.clone();
        if let Err(e) = settings::save(self.spec.app_id, &snapshot) {
            self.service.log(false, format!("No se pudieron guardar los ajustes: {e}"));
        }
    }

    fn reload_mod_files(&mut self) {
        let (path, dir) = {
            let e = lock(&self.service.engine);
            (e.settings["mod_config_path"].as_str().unwrap_or("").to_string(), e.settings["game_dir"].as_str().unwrap_or("").to_string())
        };
        match self.spec.game {
            Game::Sa => {
                self.sa.info = std::fs::read_to_string(&path).ok().map(|t| read_mod_config(&t));
                if let Some(info) = &self.sa.info {
                    self.sa.chatroom = info.chatroom_id.unwrap_or(0).to_string();
                    self.sa.drawing = info.drawing.iter().cloned().collect();
                }
            }
            Game::Rdr2 => {
                self.rdr2.check = check_rdr2(&dir, self.rdr2.bundle.as_deref());
                self.rdr2.timer = self.rdr2.check.config["drawTimer"].as_bool().unwrap_or(true);
            }
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let (running, connected, mod_enabled, phase) = {
            let e = lock(&self.service.engine);
            (e.running(), e.connected, e.mod_enabled, e.phase.clone())
        };
        ui.horizontal(|ui| {
            let (first, second) = t().title;
            ui.label(RichText::new(first).font(display(26.0)).strong());
            ui.label(RichText::new(second).font(display(26.0)).strong().color(t().accent));
            if !t().subtitle.is_empty() {
                ui.label(RichText::new(t().subtitle).italics().color(t().muted));
            }
            ui.label(RichText::new(format!("v{}", update::VERSION)).color(t().muted).size(11.0));
            if let Some(version) = lock(&self.service.shared).update.clone() {
                ui.hyperlink_to(RichText::new(format!("Hay versión {version}")).color(t().warn).size(12.0), update::releases_url(self.spec.repo));
            }
            ui.add_space(12.0);
            for (tab, name) in [(Tab::Round, "Ronda"), (Tab::Chat, "Chat"), (Tab::Rules, "Reglas"), (Tab::Effects, "Efectos"), (Tab::Game, "Juego")] {
                let shown = ui.selectable_value(&mut self.tab, tab, name);
                match tab {
                    Tab::Round => tour::mark(ui.ctx(), Target::RoundTab, shown.rect),
                    Tab::Chat => tour::mark(ui.ctx(), Target::ChatTab, shown.rect),
                    Tab::Game => tour::mark(ui.ctx(), Target::GameTab, shown.rect),
                    Tab::Rules | Tab::Effects => {}
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (color, text) = if !running {
                    (t().muted, "Apagado")
                } else if connected && mod_enabled == Some(false) {
                    (t().warn, "Mod apagado (F7)")
                } else if connected {
                    (t().ok, "Juego conectado")
                } else {
                    (t().warn, "Esperando al juego")
                };
                let state = ui.label(RichText::new(format!("● {text}")).color(color));
                tour::mark(ui.ctx(), Target::State, state.rect);
                if running {
                    ui.label(RichText::new(phase_name(&phase)).color(t().muted));
                }
                let status = lock(&self.service.shared).status.clone();
                for p in PLATFORMS.iter().rev() {
                    if !self.channels.get(p.key()).is_some_and(|c| !c.trim().is_empty()) {
                        continue;
                    }
                    let on = status.is_connected(*p);
                    ui.label(RichText::new(p.label()).color(if on { t().ok } else { t().muted })).on_hover_text(if on { "Conectado" } else { status.error(*p) });
                }
            });
        });
    }

    /// La visita guiada, encima de todo. Al cerrarla queda anotada para que no vuelva a abrirse sola.
    fn show_tour(&mut self, ctx: &egui::Context) {
        if !self.tour.active() {
            return;
        }
        let (running, port) = {
            let e = lock(&self.service.engine);
            (e.running(), e.port())
        };
        let status = lock(&self.service.shared).status.clone();
        let used: Vec<Platform> = PLATFORMS.into_iter().filter(|p| self.channels.get(p.key()).is_some_and(|c| !c.trim().is_empty())).collect();
        let seen = Seen {
            saved: self.tour_saved,
            connected: used.iter().any(|p| status.is_connected(*p)),
            error: used.iter().map(|p| status.error(*p)).find(|e| !e.is_empty()).unwrap_or_default().to_string(),
            mod_ready: match self.spec.game {
                Game::Sa => self.sa.info.is_some(),
                Game::Rdr2 => self.rdr2.check.problems(port).is_empty(),
            },
            running,
        };
        let place = match self.tab {
            Tab::Chat => Place::Chat,
            Tab::Game => Place::Game,
            Tab::Round => Place::Round,
            Tab::Rules | Tab::Effects => Place::Other,
        };
        self.tour.show(ctx, self.spec.game, place, &seen);
        if !self.tour.active() {
            lock(&self.service.engine).settings["tour_seen"] = json!(true);
            self.dirty = true;
        }
    }
}

impl eframe::App for ChaosApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("encabezado").show(ui, |ui| {
            ui.add_space(4.0);
            self.header(ui);
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Round => self.round_tab(ui),
            Tab::Chat => self.chat_tab(ui),
            Tab::Rules => self.rules_tab(ui),
            Tab::Effects => self.effects_tab(ui),
            Tab::Game => self.game_tab(ui),
        });
        self.show_tour(ui.ctx());
        self.save();
        if lock(&self.service.engine).running() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}
