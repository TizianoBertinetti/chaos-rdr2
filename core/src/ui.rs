//! La ventana, igual para los dos juegos: Ronda, Chat, Reglas, Efectos y Juego.
//! Port de `chaos_page.rs` de StreamerHub a egui; la pestaña Juego cambia según el mod.

use crate::engine::{default_settings, modifier_name, phase_name, rarity_name, severity_name, Chaos, Effect, Game, EVENT_ACTIONS, EVENT_TYPES, META_EFFECTS, RARITIES, SEVERITIES};
use crate::events::Platform;
use crate::mods::{bundled_rdr2_mod, check_rdr2, install_rdr2, read_mod_config, sa_values, write_mod_values, write_rdr2_config, ModConfig, Rdr2Check, MOD_DRAWING_KEYS};
use crate::runtime::{lock, Command, Service};
use crate::settings;
use crate::theme::{self, display, t};
use crate::tour::{self, Place, Seen, Target, Tour};
use crate::{logfile, update};
use eframe::egui_wgpu::{wgpu, WgpuSetup, WgpuSetupCreateNew};
use eframe::egui::{self, Color32, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

const VOTE_SOURCES: [(&str, &str); 2] = [("app", "La app (todas las plataformas)"), ("mod", "El mod (solo Kick, como la GUI original)")];
const VOTE_MODES: [(&str, &str); 2] = [("most", "Gana el más votado"), ("proportional", "Sorteo según los votos")];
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

fn status_line(ui: &mut Ui, ok: bool, text: &str) {
    ui.label(RichText::new(text).color(if ok { t().ok } else { t().warn }));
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

/// Barra de progreso simple (la de egui dibuja un punto aunque esté en 0).
fn bar(ui: &mut Ui, fraction: f32, width: f32, height: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let radius = 0.0;
    ui.painter().rect_filled(rect, radius, t().track);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let mut filled = rect;
        filled.set_width((rect.width() * fraction).max(2.0));
        ui.painter().rect_filled(filled, radius, color);
    }
}

fn clock(seconds: i64) -> String {
    format!("{:02}:{:02}", seconds.max(0) / 60, seconds.max(0) % 60)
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

    fn round_tab(&mut self, ui: &mut Ui) {
        let engine = self.service.engine.clone();
        let mut acted = false;
        ui.columns(2, |cols| {
            let mut e = lock(&engine);
            let ui = &mut cols[0];
            panel(ui, "Ronda actual", |ui| {
                let running = e.running();
                ui.label(RichText::new(phase_name(&e.phase).to_uppercase()).color(t().muted));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if running { clock(e.time_left) } else { "--:--".into() }).font(display(40.0)).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let start = if running { egui::Button::new(RichText::new("Detener").strong()).fill(t().track) } else { primary("Iniciar Chaos") };
                        let start = ui.add(start);
                        tour::mark(ui.ctx(), Target::StartButton, start.rect);
                        if start.clicked() {
                            if running {
                                e.stop();
                            } else {
                                e.start();
                            }
                            acted = true;
                        }
                        if e.phase == "voting" && ui.button("Fuego rápido").clicked() {
                            e.trigger_rapid_fire();
                            acted = true;
                        }
                    });
                });
                let progress = if running { e.time_left.max(0) as f32 / e.phase_total.max(1) as f32 } else { 0.0 };
                bar(ui, progress, ui.available_width(), 6.0, t().progress);
                ui.add_space(6.0);
                let total = e.votes.iter().sum::<i64>().max(1);
                let hidden = e.votes_hidden();
                let show = matches!(e.phase.as_str(), "voting" | "cooldown");
                for i in 0..3 {
                    let option = e.options.get(i).filter(|_| show);
                    ui.horizontal(|ui| {
                        ui.add_sized([28.0, 20.0], egui::Label::new(RichText::new(t().numbers[i]).font(display(t().number_size)).strong().color(t().accent)));
                        let name = option.map_or("—".to_string(), |o| if o.is_meta() { format!("{}  · meta", o.name) } else { o.name.clone() });
                        let width = (ui.available_width() - 230.0).max(60.0);
                        ui.allocate_ui_with_layout(egui::vec2(width, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_width(width);
                            ui.add(egui::Label::new(name).truncate());
                        });
                        let votes = e.votes[i];
                        let share = if option.is_some() && !hidden { votes as f32 / total as f32 } else { 0.0 };
                        bar(ui, share, 150.0, 10.0, t().votes);
                        let count = match option {
                            None => String::new(),
                            Some(_) if hidden => "? votos".into(),
                            Some(_) => format!("{votes} voto{}", if votes == 1 { "" } else { "s" }),
                        };
                        ui.label(RichText::new(count).color(t().muted));
                    });
                }
                ui.add_space(4.0);
                let last = if e.last_effect.is_empty() { "Todavía no salió ningún efecto".to_string() } else { e.last_effect.clone() };
                ui.label(format!("Último efecto: {last}"));
                let list = |set: &BTreeSet<String>| set.iter().map(|m| modifier_name(m)).collect::<Vec<_>>().join(", ");
                let mut notes = Vec::new();
                if running && !e.modifiers.is_empty() {
                    notes.push(format!("Esta ronda: {}", list(&e.modifiers)));
                }
                if running && !e.next_modifiers.is_empty() {
                    notes.push(format!("Próxima: {}", list(&e.next_modifiers)));
                }
                let pending = e.pending_events();
                if running && pending > 0 {
                    notes.push(format!("{pending} evento{} en cola", if pending == 1 { "" } else { "s" }));
                }
                if !notes.is_empty() {
                    ui.label(RichText::new(notes.join(" · ")).color(t().warn));
                }
                note(ui, "El chat vota escribiendo 1, 2 o 3 (un voto por persona y ronda).");
            });
            let running = e.running();
            let game = e.game;
            panel(ui, "Configuración", |ui| {
                egui::Grid::new("config").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Puerto del mod");
                    ui.horizontal(|ui| {
                        let edit = ui.add_enabled(!running, egui::TextEdit::singleline(&mut self.port).desired_width(70.0));
                        if edit.lost_focus() {
                            let saved = e.port();
                            let next = self.port.trim().parse::<i64>().map_or(saved, |n| n.clamp(1025, 65535));
                            self.port = next.to_string();
                            if next != saved {
                                e.settings["port"] = json!(next);
                                self.dirty = true;
                            }
                        }
                        if running {
                            ui.label(RichText::new("detené el Chaos para cambiarlo").color(t().muted).size(12.0));
                        }
                    });
                    ui.end_row();
                    ui.label("Votación");
                    self.dirty |= number(ui, &mut e.settings, "/interval", 10..=600, " s");
                    ui.end_row();
                    ui.label("");
                    self.dirty |= flag(ui, &mut e.settings, "/two_phase", "Dos fases: votación corta y espera entre efectos");
                    ui.end_row();
                    ui.label("Ventana de votación");
                    self.dirty |= number(ui, &mut e.settings, "/vote_window", 5..=300, " s");
                    ui.end_row();
                    ui.label("Cuenta los votos");
                    if game == Game::Sa {
                        self.dirty |= choice(ui, "vote_source", &mut e.settings, "/vote_source", &VOTE_SOURCES);
                    } else {
                        ui.label(RichText::new("La app (el mod de RDR2 no cuenta votos)").color(t().muted));
                    }
                    ui.end_row();
                    ui.label("Plataformas");
                    ui.horizontal(|ui| {
                        for p in PLATFORMS {
                            self.dirty |= flag(ui, &mut e.settings, &format!("/platforms/{}", p.key()), p.label());
                        }
                    });
                    ui.end_row();
                    ui.label("Canje de fuego rápido");
                    let mut reward = e.settings["rapid_fire_reward"].as_str().unwrap_or("").to_string();
                    if ui.add(egui::TextEdit::singleline(&mut reward).hint_text("título exacto del canje (vacío = desactivado)")).changed() {
                        e.settings["rapid_fire_reward"] = json!(reward);
                        self.dirty = true;
                    }
                    ui.end_row();
                    ui.label("Fuego rápido dura");
                    self.dirty |= number(ui, &mut e.settings, "/rapid_fire_seconds", 5..=120, " s");
                    ui.end_row();
                });
                note(ui, "Los cambios de tiempos se aplican desde la próxima ronda.");
            });
            panel(ui, "Conexión con el juego", |ui| {
                note(
                    ui,
                    match game {
                        Game::Sa => "El mod (TrilogyChaosMod.SA.asi) se conecta solo a esta app cuando el Chaos está iniciado y el juego abierto. El puerto tiene que coincidir con Chaos.GUIWebsocketPort del .toml del mod. Cerrá la KickChaosGUI y el Chaos de Streamer Hub: usan el mismo puerto.",
                        Game::Rdr2 => "La app se conecta sola al mod (ChaosMod.asi, la edición que viene en el ZIP) cuando el Chaos está iniciado y el juego abierto, y el mod se prende solo: no hace falta F7. El puerto tiene que coincidir con «port» de ChaosMod/config.json.",
                    },
                );
            });
            drop(e);
            let ui = &mut cols[1];
            panel(ui, "Historial", |ui| {
                ui.horizontal(|ui| {
                    if ui.small_button("Limpiar").clicked() {
                        lock(&self.service.shared).log.clear();
                    }
                });
                egui::ScrollArea::vertical().auto_shrink(false).max_height(ui.available_height() - 20.0).stick_to_bottom(true).show(ui, |ui| {
                    for (ok, time, line) in lock(&self.service.shared).log.iter() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(time).color(t().muted).monospace().size(11.0));
                            ui.label(RichText::new(line).color(if *ok { t().text } else { t().err }).size(12.5));
                        });
                    }
                });
            });
        });
        if acted {
            self.service.send(Command::Sync);
        }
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

    fn chat_tab(&mut self, ui: &mut Ui) {
        let status = lock(&self.service.shared).status.clone();
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            let channels = panel(ui, "Canales", |ui| {
                egui::Grid::new("canales").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
                    for p in PLATFORMS {
                        ui.label(p.label());
                        let hint = match p {
                            Platform::Kick => "usuario del canal",
                            Platform::Twitch => "usuario del canal",
                            Platform::Youtube => "@handle o id UC… del canal",
                            Platform::Tiktok => "@usuario (tiene que estar en vivo)",
                        };
                        let value = self.channels.entry(p.key()).or_default();
                        ui.add_sized([230.0, 22.0], egui::TextEdit::singleline(value).hint_text(hint));
                        let (color, text) = if value.trim().is_empty() {
                            (t().muted, "sin canal".to_string())
                        } else if status.is_connected(p) {
                            (t().ok, "conectado".to_string())
                        } else if !status.error(p).is_empty() {
                            (t().warn, status.error(p).to_string())
                        } else {
                            (t().muted, "conectando…".to_string())
                        };
                        ui.add(egui::Label::new(RichText::new(text).color(color).size(12.0)).wrap());
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                if ui.add(primary("Guardar y conectar")).clicked() {
                    {
                        let mut e = lock(&self.service.engine);
                        for (key, channel) in &self.channels {
                            e.settings["channels"][*key] = json!(channel.trim());
                        }
                    }
                    self.dirty = true;
                    self.tour_saved = self.channels.values().any(|c| !c.trim().is_empty());
                    self.connect();
                }
                note(ui, "Se lee el chat público, sin iniciar sesión. Los votos (1, 2 o 3) y los eventos del stream que aparecen en el chat (subs, regalos, raids, bits, Super Chats, regalos de TikTok) llegan de cada plataforma tildada en Ronda → Plataformas.");
                note(ui, "TikTok usa un servicio externo (Euler Stream) para firmar la conexión y YouTube lee la página del directo: si cambian, pueden dejar de andar.");
            });
            tour::mark(ui.ctx(), Target::Channels, channels);
            let ui = &mut cols[1];
            panel(ui, "Chat en vivo", |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).max_height(ui.available_height() - 20.0).stick_to_bottom(true).show(ui, |ui| {
                    for (platform, user, message) in lock(&self.service.shared).chat.iter() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(platform.label()).color(t().muted).size(11.0));
                            ui.label(RichText::new(user).strong());
                            ui.label(message);
                        });
                    }
                });
            });
        });
    }

    fn rules_tab(&mut self, ui: &mut Ui) {
        let engine = self.service.engine.clone();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.columns(2, |cols| {
                let mut e = lock(&engine);
                let settings = &mut e.settings;
                let ui = &mut cols[0];
                panel(ui, "Duración por gravedad", |ui| {
                    let hints = [
                        "Visuales y graciosos: peatones girando, autos chiquitos, letras raras.",
                        "Cambian la forma de jugar sin ser un castigo.",
                        "Todos contra vos, controles bloqueados, cámara imposible.",
                        "Lo más probable es que mueras: gravedad demente, morir de un golpe.",
                    ];
                    for ((key, name, _), hint) in SEVERITIES.iter().zip(hints) {
                        ui.horizontal(|ui| {
                            ui.add_sized([70.0, 18.0], egui::Label::new(*name));
                            self.dirty |= number(ui, settings, &format!("/severity_seconds/{key}"), 5..=600, " s");
                        });
                        note(ui, hint);
                    }
                    note(ui, "La gravedad de cada efecto se cambia en Efectos. Los efectos instantáneos (muerte, teletransportes, dinero) no usan la duración.");
                });
                panel(ui, "Votación", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Ganador");
                        self.dirty |= choice(ui, "vote_mode", settings, "/vote_mode", &VOTE_MODES);
                    });
                    note(ui, "Sorteo según los votos: una opción con 30 % de los votos tiene 30 % de chances de ganar.");
                    ui.horizontal(|ui| {
                        ui.label("No repetir durante");
                        self.dirty |= number(ui, settings, "/no_repeat_rounds", 0..=20, " rondas");
                    });
                    note(ui, "La frecuencia de cada efecto (común, raro, muy raro) se cambia en Efectos: un efecto común sale unas 10 veces más que uno muy raro.");
                });
                panel(ui, "Metaefectos", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Aparecen en");
                        self.dirty |= number(ui, settings, "/meta_chance", 0..=100, " % de las rondas");
                    });
                    let mut disabled: BTreeSet<String> = settings["meta_disabled"].as_array().map(|l| l.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
                    let mut changed = false;
                    for (id, name, description) in META_EFFECTS {
                        let mut on = !disabled.contains(id);
                        if ui.checkbox(&mut on, name).changed() {
                            changed = true;
                            if on {
                                disabled.remove(id);
                            } else {
                                disabled.insert(id.to_string());
                            }
                        }
                        note(ui, description);
                    }
                    if changed {
                        settings["meta_disabled"] = json!(disabled);
                        self.dirty = true;
                    }
                    note(ui, "Un metaefecto ocupa una de las tres opciones. Si gana, cambia las reglas de la votación siguiente. Solo funcionan cuando la app cuenta los votos.");
                });
                let ui = &mut cols[1];
                panel(ui, "Eventos del stream", |ui| {
                    self.dirty |= flag(ui, settings, "/events/enabled", "Subs, donaciones y raids lanzan caos");
                    egui::Grid::new("eventos").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
                        for (key, name) in EVENT_TYPES {
                            ui.label(name);
                            self.dirty |= choice(ui, &format!("evento_{key}"), settings, &format!("/events/types/{key}/action"), &EVENT_ACTIONS);
                            if matches!(key, "follow" | "sub") {
                                ui.label("");
                            } else {
                                let unit = match key {
                                    "gift" => " subs",
                                    "tiktok_gift" => " regalos",
                                    "bits" => " bits",
                                    "raid" => " personas",
                                    "resub" => " meses",
                                    _ => "",
                                };
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("mínimo").color(t().muted).size(12.0));
                                    self.dirty |= number(ui, settings, &format!("/events/types/{key}/min"), 0..=100_000, unit);
                                });
                            }
                            ui.end_row();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Separación");
                        self.dirty |= number(ui, settings, "/events/gap", 0..=120, " s");
                    });
                    note(ui, "Si llegan varios eventos juntos, se lanzan de a uno con esta pausa (como mucho 10 en cola).");
                    note(ui, "Solo funcionan con el Chaos iniciado. «Efecto heavy» elige entre los fuertes y extremos; el fuego rápido espera a la próxima votación. El mínimo de donación es en la moneda en que llega. Sin cuenta conectada solo llegan los eventos que aparecen en el chat público.");
                });
            });
        });
    }

    fn effects_tab(&mut self, ui: &mut Ui) {
        let engine = self.service.engine.clone();
        let mut e = lock(&engine);
        let categories: BTreeSet<String> = e.effects.iter().map(|x| x.category.clone()).collect();
        let query = self.query.trim().to_lowercase();
        let visible: Vec<Effect> = e
            .effects
            .iter()
            .filter(|x| self.category.as_ref().is_none_or(|c| x.category == *c))
            .filter(|x| self.severity.is_none_or(|s| e.severity_of(&x.id) == s))
            .filter(|x| query.is_empty() || x.name.to_lowercase().contains(&query) || x.id.contains(&query))
            .cloned()
            .collect();
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Buscar efecto…").desired_width(220.0));
            egui::ComboBox::from_id_salt("categoria").selected_text(self.category.clone().unwrap_or_else(|| "Todas las categorías".into())).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.category, None, "Todas las categorías");
                for c in &categories {
                    ui.selectable_value(&mut self.category, Some(c.clone()), c);
                }
            });
            egui::ComboBox::from_id_salt("gravedad").selected_text(self.severity.map_or("Toda gravedad", severity_name)).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.severity, None, "Toda gravedad");
                for (key, name, _) in SEVERITIES {
                    ui.selectable_value(&mut self.severity, Some(key), name);
                }
            });
            for (text, enabled) in [("Habilitar visibles", true), ("Deshabilitar visibles", false)] {
                if ui.button(text).clicked() {
                    visible.iter().for_each(|x| e.set_effect_enabled(&x.id, enabled));
                    changed = true;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("{} de {} habilitados", e.enabled_effects().len(), e.effects.len())).color(t().muted));
            });
        });
        // Editor de lo elegido, abajo de todo
        egui::Panel::bottom("editor").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let text = match self.selected.len() {
                    0 => "Elegí uno o varios efectos haciendo clic en el nombre.".to_string(),
                    1 => e.effects.iter().find(|x| self.selected.contains(&x.id)).map_or(String::new(), |x| x.name.clone()),
                    n => format!("{n} efectos elegidos"),
                };
                ui.label(text);
                if self.selected.is_empty() {
                    return;
                }
                ui.separator();
                ui.label("Gravedad");
                for (key, name, _) in SEVERITIES {
                    if ui.small_button(name).clicked() {
                        self.selected.iter().for_each(|id| e.set_effect_level(id, Some(key), None));
                        changed = true;
                    }
                }
                ui.separator();
                ui.label("Frecuencia");
                for (key, name, _) in RARITIES {
                    if ui.small_button(name).clicked() {
                        self.selected.iter().for_each(|id| e.set_effect_level(id, None, Some(key)));
                        changed = true;
                    }
                }
                ui.separator();
                if ui.small_button("Valores por defecto").clicked() {
                    self.selected.iter().for_each(|id| e.reset_effect_levels(id));
                    changed = true;
                }
                if ui.small_button("Quitar selección").clicked() {
                    self.selected.clear();
                }
                if self.selected.len() == 1 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(primary("Lanzar ahora")).clicked() {
                            if e.connected {
                                if let Some(id) = self.selected.iter().next().cloned() {
                                    e.fire_by_id(&id);
                                }
                            } else {
                                self.service.log(false, "El juego no está conectado: iniciá el Chaos y abrí el juego.");
                            }
                        }
                    });
                }
            });
            note(ui, "Tildá los efectos que pueden salir en las votaciones. La gravedad define cuánto dura (se ajusta en Reglas) y la frecuencia, cuántas chances tiene de salir. Un * marca un valor cambiado a mano.");
        });
        egui::CentralPanel::default().show(ui, |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(28.0))
                .column(Column::remainder().at_least(200.0))
                .column(Column::exact(160.0))
                .column(Column::exact(80.0))
                .column(Column::exact(80.0))
                .column(Column::exact(80.0))
                .header(22.0, |mut header| {
                    for title in ["", "Efecto", "Categoría", "Gravedad", "Duración", "Frecuencia"] {
                        header.col(|ui| {
                            ui.label(RichText::new(title).strong());
                        });
                    }
                })
                .body(|body| {
                    body.rows(24.0, visible.len(), |mut row| {
                        let effect = &visible[row.index()];
                        let id = effect.id.clone();
                        let overrides = e.level_override(&id).clone();
                        let severity = e.severity_of(&id);
                        let star = |key: &str| if overrides.get(key).is_some() { " *" } else { "" };
                        let duration = if e.is_instant(&id) { "al instante".to_string() } else { format!("{} s", e.severity_seconds(&severity)) };
                        let rarity = format!("{}{}", rarity_name(&e.rarity_of(&id)), star("rarity"));
                        let severity = format!("{}{}", severity_name(&severity), star("severity"));
                        row.col(|ui| {
                            let mut on = e.is_enabled(&id);
                            if ui.checkbox(&mut on, "").changed() {
                                e.set_effect_enabled(&id, on);
                                changed = true;
                            }
                        });
                        row.col(|ui| {
                            let picked = self.selected.contains(&id);
                            if ui.selectable_label(picked, &effect.name).on_hover_text(&id).clicked() && !self.selected.remove(&id) {
                                self.selected.insert(id.clone());
                            }
                        });
                        for text in [effect.category.clone(), severity, duration, rarity] {
                            row.col(|ui| {
                                ui.label(RichText::new(text).color(t().muted));
                            });
                        }
                    });
                });
        });
        drop(e);
        if changed {
            self.dirty = true;
            self.service.send(Command::Sync);
        }
    }

    fn game_tab(&mut self, ui: &mut Ui) {
        let engine = self.service.engine.clone();
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            panel(ui, "En el juego", |ui| {
                let mut e = lock(&engine);
                if flag(ui, &mut e.settings, "/game_voting", "Mostrar la votación en el juego") {
                    e.refresh_game_voting();
                    self.dirty = true;
                    drop(e);
                    self.service.send(Command::Sync);
                }
                note(ui, "Para verla mientras jugás. Se aplica al momento. Si la ronda tiene votos ocultos, en el juego aparece «?%» hasta que cierra la votación. La lista de efectos activos la dibuja siempre el mod.");
            });
            self.about_panel(ui);
            let ui = &mut cols[1];
            match self.spec.game {
                Game::Sa => self.sa_panel(ui),
                Game::Rdr2 => self.rdr2_panel(ui),
            }
        });
    }

    fn about_panel(&mut self, ui: &mut Ui) {
        panel(ui, "Acerca de", |ui| {
            ui.label(format!("Versión {}", update::VERSION));
            let mut on = lock(&self.service.engine).settings["check_updates"].as_bool().unwrap_or(true);
            if ui.checkbox(&mut on, "Avisarme si hay una versión nueva").changed() {
                lock(&self.service.engine).settings["check_updates"] = json!(on);
                self.dirty = true;
                if on {
                    self.check_updates();
                } else {
                    lock(&self.service.shared).update = None;
                }
            }
            note(ui, "Consulta la última release en GitHub, sin mandar datos tuyos.");
            if ui.button("Ver la visita guiada").clicked() {
                self.tour_saved = false;
                self.tour.start();
            }
            ui.hyperlink_to("Descargas", update::releases_url(self.spec.repo));
            if let Some(dir) = logfile::path().and_then(std::path::Path::parent) {
                if ui.button("Abrir la carpeta del registro (chaos.log)").clicked() {
                    if let Err(e) = std::process::Command::new("explorer").arg(dir).spawn() {
                        self.service.log(false, format!("No se pudo abrir la carpeta: {e}"));
                    }
                }
            }
        });
    }

    fn sa_panel(&mut self, ui: &mut Ui) {
        let (path, port, source) = {
            let e = lock(&self.service.engine);
            (e.settings["mod_config_path"].as_str().unwrap_or("").to_string(), e.port(), e.settings["vote_source"].as_str().unwrap_or("app").to_string())
        };
        let kick_chatroom = lock(&self.service.shared).status.kick_chatroom_id.clone();
        let place = panel(ui, "Archivo del mod", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(if path.is_empty() { "TrilogyChaosMod.SA.toml (carpeta del GTA SA)" } else { &path }).color(t().muted));
                if ui.button("Buscar…").clicked() {
                    if let Some(file) = rfd::FileDialog::new().set_title("Elegí TrilogyChaosMod.SA.toml").add_filter("Configuración del Chaos Mod", &["toml"]).pick_file() {
                        lock(&self.service.engine).settings["mod_config_path"] = json!(file.display().to_string());
                        self.dirty = true;
                        self.sa.status = None;
                        self.reload_mod_files();
                    }
                }
            });
            let mut can_fix = false;
            let computed = match (&self.sa.info, path.is_empty()) {
                (_, true) => (false, "Elegí el archivo para revisarlo y cambiarlo desde acá.".to_string()),
                (None, false) => (false, "No se encontró el archivo.".to_string()),
                (Some(info), false) => {
                    let chatroom = info.chatroom_id.unwrap_or(0);
                    let mut problems = Vec::new();
                    if let Some(file_port) = info.port.filter(|p| *p != port) {
                        problems.push(format!("el mod usa el puerto {file_port} y la app el {port}"));
                    }
                    if chatroom != 0 && source == "app" {
                        problems.push(format!("ChatroomId = {chatroom}: solo el mod que viene en el zip deja de contar Kick con «La app»; con un .asi anterior, esos votos se suman dos veces"));
                        can_fix = true;
                    }
                    if chatroom == 0 && source == "mod" {
                        problems.push("el mod no tiene ChatroomId: en modo «El mod» no va a contar votos".to_string());
                    }
                    if problems.is_empty() { (true, "La configuración del mod coincide con la app.".to_string()) } else { (false, format!("{}.", problems.join("; "))) }
                }
            };
            let (ok, text) = self.sa.status.clone().unwrap_or(computed);
            status_line(ui, ok, &text);
            if can_fix && !self.sa.confirm_fix && ui.button("Que el mod no cuente votos (ChatroomId = 0)").clicked() {
                self.sa.confirm_fix = true;
            }
            if self.sa.confirm_fix {
                ui.label(RichText::new("Se va a poner Kick.ChatroomId = 0 en el archivo. Así el mod no se conecta a Kick y la app cuenta los votos de todas las plataformas.").color(t().warn));
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Cambiar el archivo").fill(t().err)).clicked() {
                        let saved = write_mod_values(std::path::Path::new(&path), &[("ChatroomId", "0".to_string())]);
                        if saved {
                            self.service.log(true, "ChatroomId del mod puesto en 0. Reiniciá el juego.");
                        }
                        self.sa.confirm_fix = false;
                        self.sa.status = None;
                        self.reload_mod_files();
                        if !saved {
                            self.sa.status = Some((false, "No se pudo guardar el archivo. Fijate que no sea de solo lectura.".to_string()));
                        }
                    }
                    if ui.button("No").clicked() {
                        self.sa.confirm_fix = false;
                    }
                });
            }
            if let Some(info) = self.sa.info.clone() {
                ui.add_space(6.0);
                if info.chatroom_id.is_some() {
                    ui.horizontal(|ui| {
                        ui.label("ChatroomId");
                        ui.add(egui::TextEdit::singleline(&mut self.sa.chatroom).hint_text("0 = el mod no se conecta a Kick").desired_width(140.0));
                        if ui.button("Usar el de mi canal de Kick").clicked() {
                            match kick_chatroom.as_ref().map(|v| v.to_string().trim_matches('"').to_string()) {
                                Some(id) => self.sa.chatroom = id,
                                None => self.sa.status = Some((false, "Conectá Kick en la pestaña Chat y probá de nuevo.".to_string())),
                            }
                        }
                    });
                    note(ui, "Solo hace falta si «Cuenta los votos» es «El mod». Con «La app», los votos de Kick llegan por la pestaña Chat, igual que los de las otras plataformas, y acá conviene 0.");
                }
                for (key, text) in MOD_DRAWING_KEYS {
                    if info.drawing.iter().any(|(k, _)| k == key) {
                        let value = self.sa.drawing.entry(key.to_string()).or_insert(false);
                        ui.checkbox(value, text);
                    }
                }
                if ui.add(primary("Guardar en el archivo")).clicked() {
                    let drawing: Vec<(&str, bool)> = MOD_DRAWING_KEYS.iter().filter_map(|(k, _)| self.sa.drawing.get(*k).map(|on| (*k, *on))).collect();
                    let values = sa_values(&info, &self.sa.chatroom, &drawing);
                    let saved = write_mod_values(std::path::Path::new(&path), &values);
                    self.reload_mod_files();
                    self.sa.status = Some(if saved { (true, "Guardado. Reiniciá el juego para que lo tome.".to_string()) } else { (false, "No se pudo guardar el archivo.".to_string()) });
                }
            }
            note(ui, "El juego lee el archivo al arrancar: reinicialo para ver los cambios.");
            ui.add_space(6.0);
            note(ui, "Para instalar el mod: hace falta GTA San Andreas 1.0 US (las versiones de Steam y Rockstar Launcher necesitan downgrade) y un ASI loader. Copiá en la carpeta del juego todo lo que hay dentro de «mod» en el zip. Los pasos están en LEEME.txt.");
            ui.hyperlink_to("Ultimate ASI Loader", "https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases");
            note(ui, "Si queda en «Esperando al juego»: cargá una partida, revisá que el puerto coincida y mirá el Historial: ahí aparecen las conexiones rechazadas.");
        });
        tour::mark(ui.ctx(), Target::Mod, place);
    }

    fn rdr2_panel(&mut self, ui: &mut Ui) {
        let (dir, port) = {
            let e = lock(&self.service.engine);
            (e.settings["game_dir"].as_str().unwrap_or("").to_string(), e.port())
        };
        let place = panel(ui, "Mod de Red Dead Redemption 2", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(if dir.is_empty() { "Carpeta del juego (donde está RDR2.exe)" } else { &dir }).color(t().muted));
                if ui.button("Buscar…").clicked() {
                    if let Some(folder) = rfd::FileDialog::new().set_title("Elegí la carpeta de Red Dead Redemption 2").pick_folder() {
                        lock(&self.service.engine).settings["game_dir"] = json!(folder.display().to_string());
                        self.dirty = true;
                        self.rdr2.status = None;
                        self.rdr2.confirm_install = false;
                        self.reload_mod_files();
                    }
                }
                if !dir.is_empty() && ui.button("Revisar de nuevo").clicked() {
                    self.rdr2.status = None;
                    self.reload_mod_files();
                }
            });
            let computed = if dir.is_empty() {
                (false, "Elegí la carpeta del juego para revisar la instalación.".to_string())
            } else {
                let problems = self.rdr2.check.problems(port);
                if problems.is_empty() { (true, "Script Hook y el mod están instalados y coinciden con la app.".to_string()) } else { (false, format!("{}.", problems.join("; "))) }
            };
            let (ok, text) = self.rdr2.status.clone().unwrap_or(computed);
            status_line(ui, ok, &text);
            match self.rdr2.bundle.clone() {
                None => note(ui, "Para copiar el mod desde acá, ChaosMod.asi y la carpeta ChaosMod/ tienen que estar al lado de ChaosRDR2.exe (como vienen en el zip)."),
                Some(bundle) if self.rdr2.check.game_found => {
                    if !self.rdr2.confirm_install && ui.add(primary("Copiar el mod a la carpeta del juego")).clicked() {
                        self.rdr2.confirm_install = true;
                    }
                    if self.rdr2.confirm_install {
                        ui.label(RichText::new(format!("Se van a copiar ChaosMod.asi y ChaosMod/config.json a {dir}. Si ya hay archivos distintos (incluida tu configuración del mod), antes se guardan con «.original». Cerrá el juego. Es solo para el modo historia.")).color(t().warn));
                        ui.horizontal(|ui| {
                            if ui.add(egui::Button::new("Copiar").fill(t().err).min_size(egui::vec2(80.0, 0.0))).clicked() {
                                self.rdr2.confirm_install = false;
                                let result = install_rdr2(&dir, port, &bundle);
                                self.reload_mod_files();
                                let (ok, text) = match result {
                                    Ok(backups) if backups.is_empty() => (true, "Mod copiado.".to_string()),
                                    Ok(backups) => (true, format!("Mod copiado. Respaldo de lo anterior: {}.", backups.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy()).collect::<Vec<_>>().join(", "))),
                                    Err(e) => (false, e),
                                };
                                self.service.log(ok, text.clone());
                                // Si sigue faltando algo (Script Hook), se ve en la revisión
                                self.rdr2.status = (!ok || self.rdr2.check.problems(port).is_empty()).then_some((ok, text));
                            }
                            if ui.button("Cancelar").clicked() {
                                self.rdr2.confirm_install = false;
                            }
                        });
                    }
                }
                Some(_) => {}
            }
            if self.rdr2.check.config.is_object() {
                ui.checkbox(&mut self.rdr2.timer, "Barra de tiempo arriba de todo");
                if ui.button("Guardar en el archivo").clicked() {
                    let saved = write_rdr2_config(&dir, &[("drawTimer", json!(self.rdr2.timer))]);
                    self.rdr2.status = Some(if saved { (true, "Guardado. En el juego, apretá F7 dos veces para que lo lea.".to_string()) } else { (false, "No se pudo guardar el archivo.".to_string()) });
                }
            }
            note(ui, "Hace falta Script Hook RDR2 (dev-c.com/rdr2/scripthookrdr2): copiá ScriptHookRDR2.dll y dinput8.dll a la carpeta del juego. El mod es ChaosMod.asi (fork para Streamer Hub, código en github.com/TizianoBertinetti/chaos-rdr2) con su carpeta ChaosMod/.");
            note(ui, "Solo anda en el modo historia. Usá una partida aparte: hay efectos que sacan armas, plata u honor.");
        });
        tour::mark(ui.ctx(), Target::Mod, place);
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
