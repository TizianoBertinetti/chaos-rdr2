//! Pestaña Chat: canales conectados y mensajes en vivo.

use super::{note, panel, primary, ChaosApp, PLATFORMS};
use crate::events::{Platform, PlatformStatus};
use crate::runtime::lock;
use crate::theme::t;
use crate::tour::{self, Target};
use eframe::egui::{self, RichText, Ui};
use serde_json::json;

impl ChaosApp {
    pub(super) fn chat_tab(&mut self, ui: &mut Ui) {
        let status = lock(&self.service.shared).status.clone();
        ui.columns(2, |cols| {
            self.channels_panel(&mut cols[0], &status);
            self.live_chat_panel(&mut cols[1]);
        });
    }

    fn channels_panel(&mut self, ui: &mut Ui, status: &PlatformStatus) {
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
    }

    fn live_chat_panel(&self, ui: &mut Ui) {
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
    }
}
