//! Pestaña Ronda: votación en curso, configuración de tiempos y plataformas, y el historial.

use super::{choice, flag, note, number, panel, primary, ChaosApp, PLATFORMS};
use crate::engine::{modifier_name, phase_name, Chaos, Game};
use crate::runtime::{lock, Command};
use crate::theme::{display, t};
use crate::tour::{self, Target};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::json;
use std::collections::BTreeSet;

const VOTE_SOURCES: [(&str, &str); 2] = [("app", "La app (todas las plataformas)"), ("mod", "El mod (solo Kick, como la GUI original)")];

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

fn current_round_panel(ui: &mut Ui, e: &mut Chaos) -> bool {
    let mut acted = false;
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
        vote_options(ui, e);
        ui.add_space(4.0);
        round_notes(ui, e);
        note(ui, "El chat vota escribiendo 1, 2 o 3 (un voto por persona y ronda).");
    });
    acted
}

fn vote_options(ui: &mut Ui, e: &Chaos) {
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
}

fn round_notes(ui: &mut Ui, e: &Chaos) {
    let running = e.running();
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
}

fn game_connection_panel(ui: &mut Ui, game: Game) {
    panel(ui, "Conexión con el juego", |ui| {
        note(
            ui,
            match game {
                Game::Sa => "El mod (TrilogyChaosMod.SA.asi) se conecta solo a esta app cuando el Chaos está iniciado y el juego abierto. El puerto tiene que coincidir con Chaos.GUIWebsocketPort del .toml del mod. Cerrá la KickChaosGUI y el Chaos de Streamer Hub: usan el mismo puerto.",
                Game::Rdr2 => "La app se conecta sola al mod (ChaosMod.asi, la edición que viene en el ZIP) cuando el Chaos está iniciado y el juego abierto, y el mod se prende solo: no hace falta F7. El puerto tiene que coincidir con «port» de ChaosMod/config.json.",
            },
        );
    });
}

impl ChaosApp {
    pub(super) fn round_tab(&mut self, ui: &mut Ui) {
        let engine = self.service.engine.clone();
        let mut acted = false;
        ui.columns(2, |cols| {
            let mut e = lock(&engine);
            let ui = &mut cols[0];
            acted |= current_round_panel(ui, &mut e);
            self.config_panel(ui, &mut e);
            game_connection_panel(ui, e.game);
            drop(e);
            self.history_panel(&mut cols[1]);
        });
        if acted {
            self.service.send(Command::Sync);
        }
    }

    fn config_panel(&mut self, ui: &mut Ui, e: &mut Chaos) {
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
    }

    fn history_panel(&mut self, ui: &mut Ui) {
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
    }
}
