//! Pestaña Juego: opciones en pantalla, Acerca de y paneles de los mods de GTA SA y RDR2.

use super::{flag, note, panel, primary, ChaosApp};
use crate::engine::Game;
use crate::mods::{install_rdr2, sa_values, write_mod_values, write_rdr2_config, ModConfig, Rdr2Check, MOD_DRAWING_KEYS};
use crate::runtime::{lock, Command};
use crate::theme::t;
use crate::tour::{self, Target};
use crate::{logfile, update};
use eframe::egui::{self, RichText, Ui};
use serde_json::{json, Value};

fn status_line(ui: &mut Ui, ok: bool, text: &str) {
    ui.label(RichText::new(text).color(if ok { t().ok } else { t().warn }));
}

fn sa_status(info: Option<&ModConfig>, path: &str, port: i64, source: &str) -> (bool, String, bool) {
    let mut can_fix = false;
    let (ok, text) = match (info, path.is_empty()) {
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
    (ok, text, can_fix)
}

fn rdr2_status(check: &Rdr2Check, dir: &str, port: i64) -> (bool, String) {
    if dir.is_empty() {
        (false, "Elegí la carpeta del juego para revisar la instalación.".to_string())
    } else {
        let problems = check.problems(port);
        if problems.is_empty() { (true, "Script Hook y el mod están instalados y coinciden con la app.".to_string()) } else { (false, format!("{}.", problems.join("; "))) }
    }
}

impl ChaosApp {
    pub(super) fn game_tab(&mut self, ui: &mut Ui) {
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
            self.sa_file_picker(ui, &path);
            let (computed_ok, computed_text, can_fix) = sa_status(self.sa.info.as_ref(), &path, port, &source);
            let (ok, text) = self.sa.status.clone().unwrap_or((computed_ok, computed_text));
            status_line(ui, ok, &text);
            self.sa_fix_confirm(ui, &path, can_fix);
            if let Some(info) = self.sa.info.clone() {
                self.sa_config_editor(ui, &path, &info, kick_chatroom.as_ref());
            }
            note(ui, "El juego lee el archivo al arrancar: reinicialo para ver los cambios.");
            ui.add_space(6.0);
            note(ui, "Para instalar el mod: hace falta GTA San Andreas 1.0 US (las versiones de Steam y Rockstar Launcher necesitan downgrade) y un ASI loader. Copiá en la carpeta del juego todo lo que hay dentro de «mod» en el zip. Los pasos están en LEEME.txt.");
            ui.hyperlink_to("Ultimate ASI Loader", "https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases");
            note(ui, "Si queda en «Esperando al juego»: cargá una partida, revisá que el puerto coincida y mirá el Historial: ahí aparecen las conexiones rechazadas.");
        });
        tour::mark(ui.ctx(), Target::Mod, place);
    }

    fn sa_file_picker(&mut self, ui: &mut Ui, path: &str) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(if path.is_empty() { "TrilogyChaosMod.SA.toml (carpeta del GTA SA)" } else { path }).color(t().muted));
            if ui.button("Buscar…").clicked() {
                if let Some(file) = rfd::FileDialog::new().set_title("Elegí TrilogyChaosMod.SA.toml").add_filter("Configuración del Chaos Mod", &["toml"]).pick_file() {
                    lock(&self.service.engine).settings["mod_config_path"] = json!(file.display().to_string());
                    self.dirty = true;
                    self.sa.status = None;
                    self.reload_mod_files();
                }
            }
        });
    }

    fn sa_fix_confirm(&mut self, ui: &mut Ui, path: &str, can_fix: bool) {
        if can_fix && !self.sa.confirm_fix && ui.button("Que el mod no cuente votos (ChatroomId = 0)").clicked() {
            self.sa.confirm_fix = true;
        }
        if self.sa.confirm_fix {
            ui.label(RichText::new("Se va a poner Kick.ChatroomId = 0 en el archivo. Así el mod no se conecta a Kick y la app cuenta los votos de todas las plataformas.").color(t().warn));
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new("Cambiar el archivo").fill(t().err)).clicked() {
                    let saved = write_mod_values(std::path::Path::new(path), &[("ChatroomId", "0".to_string())]);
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
    }

    fn sa_config_editor(&mut self, ui: &mut Ui, path: &str, info: &ModConfig, kick_chatroom: Option<&Value>) {
        ui.add_space(6.0);
        if info.chatroom_id.is_some() {
            ui.horizontal(|ui| {
                ui.label("ChatroomId");
                ui.add(egui::TextEdit::singleline(&mut self.sa.chatroom).hint_text("0 = el mod no se conecta a Kick").desired_width(140.0));
                if ui.button("Usar el de mi canal de Kick").clicked() {
                    match kick_chatroom.map(|v| v.to_string().trim_matches('"').to_string()) {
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
            let values = sa_values(info, &self.sa.chatroom, &drawing);
            let saved = write_mod_values(std::path::Path::new(path), &values);
            self.reload_mod_files();
            self.sa.status = Some(if saved { (true, "Guardado. Reiniciá el juego para que lo tome.".to_string()) } else { (false, "No se pudo guardar el archivo.".to_string()) });
        }
    }

    fn rdr2_panel(&mut self, ui: &mut Ui) {
        let (dir, port) = {
            let e = lock(&self.service.engine);
            (e.settings["game_dir"].as_str().unwrap_or("").to_string(), e.port())
        };
        let place = panel(ui, "Mod de Red Dead Redemption 2", |ui| {
            self.rdr2_folder_picker(ui, &dir);
            let computed = rdr2_status(&self.rdr2.check, &dir, port);
            let (ok, text) = self.rdr2.status.clone().unwrap_or(computed);
            status_line(ui, ok, &text);
            self.rdr2_install_section(ui, &dir, port);
            self.rdr2_config_editor(ui, &dir);
            note(ui, "Hace falta Script Hook RDR2 (dev-c.com/rdr2/scripthookrdr2): copiá ScriptHookRDR2.dll y dinput8.dll a la carpeta del juego. El mod es ChaosMod.asi (fork para Streamer Hub, código en github.com/TizianoBertinetti/chaos-rdr2) con su carpeta ChaosMod/.");
            note(ui, "Solo anda en el modo historia. Usá una partida aparte: hay efectos que sacan armas, plata u honor.");
        });
        tour::mark(ui.ctx(), Target::Mod, place);
    }

    fn rdr2_folder_picker(&mut self, ui: &mut Ui, dir: &str) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(if dir.is_empty() { "Carpeta del juego (donde está RDR2.exe)" } else { dir }).color(t().muted));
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
    }

    fn rdr2_install_section(&mut self, ui: &mut Ui, dir: &str, port: i64) {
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
                            let result = install_rdr2(dir, port, &bundle);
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
    }

    fn rdr2_config_editor(&mut self, ui: &mut Ui, dir: &str) {
        if self.rdr2.check.config.is_object() {
            ui.checkbox(&mut self.rdr2.timer, "Barra de tiempo arriba de todo");
            if ui.button("Guardar en el archivo").clicked() {
                let saved = write_rdr2_config(dir, &[("drawTimer", json!(self.rdr2.timer))]);
                self.reload_mod_files();
                self.rdr2.status = Some(if saved { (true, "Guardado. En el juego, apretá F7 dos veces para que lo lea.".to_string()) } else { (false, "No se pudo guardar el archivo.".to_string()) });
            }
        }
    }
}
