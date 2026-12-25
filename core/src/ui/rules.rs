//! Pestaña Reglas: duración por gravedad, votación, metaefectos y eventos del stream.

use super::{choice, flag, note, number, panel, ChaosApp};
use crate::engine::{EVENT_ACTIONS, EVENT_TYPES, META_EFFECTS, SEVERITIES};
use crate::runtime::lock;
use crate::theme::t;
use eframe::egui::{self, RichText, Ui};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const VOTE_MODES: [(&str, &str); 2] = [("most", "Gana el más votado"), ("proportional", "Sorteo según los votos")];

fn severity_duration_panel(ui: &mut Ui, settings: &mut Value) -> bool {
    let mut dirty = false;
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
                dirty |= number(ui, settings, &format!("/severity_seconds/{key}"), 5..=600, " s");
            });
            note(ui, hint);
        }
        note(ui, "La gravedad de cada efecto se cambia en Efectos. Los efectos instantáneos (muerte, teletransportes, dinero) no usan la duración.");
    });
    dirty
}

fn voting_rules_panel(ui: &mut Ui, settings: &mut Value) -> bool {
    let mut dirty = false;
    panel(ui, "Votación", |ui| {
        ui.horizontal(|ui| {
            ui.label("Ganador");
            dirty |= choice(ui, "vote_mode", settings, "/vote_mode", &VOTE_MODES);
        });
        note(ui, "Sorteo según los votos: una opción con 30 % de los votos tiene 30 % de chances de ganar.");
        ui.horizontal(|ui| {
            ui.label("No repetir durante");
            dirty |= number(ui, settings, "/no_repeat_rounds", 0..=20, " rondas");
        });
        note(ui, "La frecuencia de cada efecto (común, raro, muy raro) se cambia en Efectos: un efecto común sale unas 10 veces más que uno muy raro.");
    });
    dirty
}

fn meta_effects_panel(ui: &mut Ui, settings: &mut Value) -> bool {
    let mut dirty = false;
    panel(ui, "Metaefectos", |ui| {
        ui.horizontal(|ui| {
            ui.label("Aparecen en");
            dirty |= number(ui, settings, "/meta_chance", 0..=100, " % de las rondas");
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
            dirty = true;
        }
        note(ui, "Un metaefecto ocupa una de las tres opciones. Si gana, cambia las reglas de la votación siguiente. Solo funcionan cuando la app cuenta los votos.");
    });
    dirty
}

fn stream_events_panel(ui: &mut Ui, settings: &mut Value) -> bool {
    let mut dirty = false;
    panel(ui, "Eventos del stream", |ui| {
        dirty |= flag(ui, settings, "/events/enabled", "Subs, donaciones y raids lanzan caos");
        egui::Grid::new("eventos").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
            for (key, name) in EVENT_TYPES {
                ui.label(name);
                dirty |= choice(ui, &format!("evento_{key}"), settings, &format!("/events/types/{key}/action"), &EVENT_ACTIONS);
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
                        dirty |= number(ui, settings, &format!("/events/types/{key}/min"), 0..=100_000, unit);
                    });
                }
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Separación");
            dirty |= number(ui, settings, "/events/gap", 0..=120, " s");
        });
        note(ui, "Si llegan varios eventos juntos, se lanzan de a uno con esta pausa (como mucho 10 en cola).");
        note(ui, "Solo funcionan con el Chaos iniciado. «Efecto heavy» elige entre los fuertes y extremos; el fuego rápido espera a la próxima votación. El mínimo de donación es en la moneda en que llega. Sin cuenta conectada solo llegan los eventos que aparecen en el chat público.");
    });
    dirty
}

impl ChaosApp {
    pub(super) fn rules_tab(&mut self, ui: &mut Ui) {
        let engine = self.service.engine.clone();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.columns(2, |cols| {
                let mut e = lock(&engine);
                let settings = &mut e.settings;
                let ui = &mut cols[0];
                self.dirty |= severity_duration_panel(ui, settings);
                self.dirty |= voting_rules_panel(ui, settings);
                self.dirty |= meta_effects_panel(ui, settings);
                self.dirty |= stream_events_panel(&mut cols[1], settings);
            });
        });
    }
}
