//! Los archivos de cada mod: el `.toml` de TrilogyChaosMod (GTA SA) y la carpeta de RDR2.
//! Copiado de StreamerHub (`crates/hub/src/chaos.rs`), sin el instalador del mod de RDR2.

use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const MOD_DRAWING_KEYS: [(&str, &str); 3] = [
    ("DrawRemainingTimeBar", "Barra de tiempo arriba de todo"),
    ("DrawVotesOnTop", "Votación arriba (abajo se pisa con los subtítulos)"),
    ("RainbowColors", "Colores arcoíris"),
];

/// Lo que dice el `.toml` del mod de GTA SA.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModConfig {
    pub port: Option<i64>,
    pub chatroom_id: Option<i64>,
    pub drawing: Vec<(String, bool)>,
}

pub fn read_mod_config(text: &str) -> ModConfig {
    let number = |key: &str| Regex::new(&format!(r"(?m)^\s*{key}\s*=\s*(\d+)")).ok()?.captures(text)?[1].parse::<i64>().ok();
    let drawing = MOD_DRAWING_KEYS
        .iter()
        .filter_map(|(key, _)| {
            let found = Regex::new(&format!(r"(?mi)^\s*{key}\s*=\s*(true|false)")).ok()?.captures(text)?[1].to_lowercase();
            Some((key.to_string(), found == "true"))
        })
        .collect();
    ModConfig { port: number("GUIWebsocketPort"), chatroom_id: number("ChatroomId"), drawing }
}

/// Cambia valores del `.toml` sin tocar el resto (comentarios incluidos).
pub fn replace_mod_values(text: &str, values: &[(&str, String)]) -> Option<String> {
    let mut out = text.to_string();
    for (key, shown) in values {
        let re = Regex::new(&format!(r"(?m)^(\s*{key}\s*=\s*)\S+")).ok()?;
        if !re.is_match(&out) {
            return None;
        }
        out = re.replace_all(&out, |c: &regex::Captures<'_>| format!("{}{shown}", &c[1])).into_owned();
    }
    Some(out)
}

pub fn write_mod_values(path: &Path, values: &[(&str, String)]) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    replace_mod_values(&text, values).is_some_and(|next| std::fs::write(path, next).is_ok())
}

/// Qué hay en la carpeta de Red Dead Redemption 2.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rdr2Check {
    pub game_found: bool,
    pub scripthook: bool,
    pub asi_loader: bool,
    pub mod_installed: bool,
    pub config: Value,
}

impl Rdr2Check {
    pub fn problems(&self, app_port: i64) -> Vec<String> {
        if !self.game_found {
            return vec!["en esa carpeta no está RDR2.exe".to_string()];
        }
        let mut found = Vec::new();
        if !self.scripthook || !self.asi_loader {
            found.push("falta Script Hook RDR2 (ScriptHookRDR2.dll y dinput8.dll)".to_string());
        }
        if !self.mod_installed {
            found.push("el mod (ChaosMod.asi) no está instalado".to_string());
        }
        if self.config.is_object() {
            if self.config["app"] == false {
                found.push("el config.json del mod tiene \"app\": false (no abre la conexión)".to_string());
            }
            let port = self.config["port"].as_i64().unwrap_or(9149);
            if port != app_port {
                found.push(format!("el mod usa el puerto {port} y la app el {app_port}"));
            }
        }
        found
    }
}

fn rdr2_config(dir: &Path) -> PathBuf {
    dir.join("ChaosMod").join("config.json")
}

pub fn check_rdr2(dir: &str) -> Rdr2Check {
    let dir = Path::new(dir);
    if dir.as_os_str().is_empty() || !dir.is_dir() {
        return Rdr2Check::default();
    }
    Rdr2Check {
        game_found: dir.join("RDR2.exe").is_file(),
        scripthook: dir.join("ScriptHookRDR2.dll").is_file(),
        asi_loader: dir.join("dinput8.dll").is_file(),
        mod_installed: dir.join("ChaosMod.asi").is_file(),
        config: std::fs::read_to_string(rdr2_config(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null),
    }
}

/// Cambia valores del `config.json` del mod sin tocar el resto.
pub fn write_rdr2_config(dir: &str, values: &[(&str, Value)]) -> bool {
    let path = rdr2_config(Path::new(dir));
    let Some(mut data) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object) else { return false };
    for (key, value) in values {
        data[*key] = value.clone();
    }
    serde_json::to_string_pretty(&data).is_ok_and(|text| std::fs::write(&path, text + "\n").is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lee_y_cambia_el_archivo_del_mod() {
        let text = "# puerto\nGUIWebsocketPort = 42069\nChatroomId = 123\nDrawVotesOnTop = false\n";
        let config = read_mod_config(text);
        assert_eq!((config.port, config.chatroom_id), (Some(42069), Some(123)));
        assert_eq!(config.drawing, vec![("DrawVotesOnTop".to_string(), false)]);
        let next = replace_mod_values(text, &[("ChatroomId", "0".to_string())]).unwrap();
        assert!(next.contains("ChatroomId = 0") && next.starts_with("# puerto"));
        assert!(replace_mod_values(text, &[("Nada", "1".to_string())]).is_none());
    }

    #[test]
    fn revisa_la_instalacion_de_rdr2() {
        let check = Rdr2Check { game_found: true, scripthook: true, asi_loader: true, mod_installed: true, config: json!({ "port": 1000 }) };
        assert_eq!(check.problems(9149), vec!["el mod usa el puerto 1000 y la app el 9149".to_string()]);
        assert_eq!(Rdr2Check::default().problems(9149).len(), 1);
    }
}
