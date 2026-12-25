//! Pestaña Efectos: filtros, editor de selección y tabla de efectos.

use super::{note, primary, ChaosApp};
use crate::engine::{rarity_name, severity_name, Chaos, Effect, RARITIES, SEVERITIES};
use crate::runtime::{lock, Command};
use crate::theme::t;
use eframe::egui::{self, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use std::collections::BTreeSet;

impl ChaosApp {
    pub(super) fn effects_tab(&mut self, ui: &mut Ui) {
        let engine = self.service.engine.clone();
        let mut e = lock(&engine);
        let categories: BTreeSet<String> = e.effects.iter().map(|x| x.category.clone()).collect();
        let query = self.query.trim().to_lowercase();
        let visible: Vec<Effect> = e
            .effects
            .iter()
            .filter(|x| self.category.as_ref().is_none_or(|c| x.category == *c))
            .filter(|x| self.severity.is_none_or(|s| e.severity_of(&x.id) == s))
            .filter(|x| query.is_empty() || x.name.to_lowercase().contains(&query) || x.id.to_lowercase().contains(&query))
            .cloned()
            .collect();
        let mut changed = false;
        changed |= self.effects_toolbar(ui, &mut e, &categories, &visible);
        changed |= self.effects_editor(ui, &mut e);
        changed |= self.effects_table(ui, &mut e, &visible);
        drop(e);
        if changed {
            self.dirty = true;
            self.service.send(Command::Sync);
        }
    }

    fn effects_toolbar(&mut self, ui: &mut Ui, e: &mut Chaos, categories: &BTreeSet<String>, visible: &[Effect]) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Buscar efecto…").desired_width(220.0));
            egui::ComboBox::from_id_salt("categoria").selected_text(self.category.clone().unwrap_or_else(|| "Todas las categorías".into())).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.category, None, "Todas las categorías");
                for c in categories {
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
        changed
    }

    fn effects_editor(&mut self, ui: &mut Ui, e: &mut Chaos) -> bool {
        let mut changed = false;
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
        changed
    }

    fn effects_table(&mut self, ui: &mut Ui, e: &mut Chaos, visible: &[Effect]) -> bool {
        let mut changed = false;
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
        changed
    }
}
