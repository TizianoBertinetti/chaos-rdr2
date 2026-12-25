//! Los archivos de cada mod: el `.toml` de TrilogyChaosMod (GTA SA) y la carpeta de RDR2.
//! Copiado de StreamerHub (`crates/hub/src/chaos.rs`). El instalador de RDR2 copia el mod que viene
//! en el zip, al lado del `.exe`.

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

/// Lo que se guarda en el `.toml` desde la app. `ChatroomId` solo existe en la edición del mod que
/// trae la app: con otro `.toml`, pedirlo haría fallar todo el guardado.
pub fn sa_values<'a>(info: &ModConfig, chatroom: &str, drawing: &[(&'a str, bool)]) -> Vec<(&'a str, String)> {
    let chatroom_id = info.chatroom_id.map(|_| ("ChatroomId", chatroom.trim().parse::<i64>().unwrap_or(0).clamp(0, 2_000_000_000).to_string()));
    chatroom_id.into_iter().chain(drawing.iter().map(|(key, on)| (*key, on.to_string()))).collect()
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
    /// El `ChaosMod.asi` instalado no es el mismo que viene con la app.
    pub mod_differs: bool,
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
        } else if self.mod_differs {
            found.push("el ChaosMod.asi instalado no es el que trae esta versión de la app".to_string());
        }
        if self.mod_installed && !self.config.is_object() {
            found.push("falta ChaosMod/config.json o está roto".to_string());
        }
        if self.config.is_object() {
            if self.config["app"] == false {
                found.push("el config.json del mod tiene \"app\": false (no abre la conexión)".to_string());
            } else if self.config["app"] != true {
                found.push("el config.json es de otra edición del mod (no tiene \"app\": true)".to_string());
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

const RDR2_ASI: &str = "ChaosMod.asi";
const RDR2_DEFAULT_PORT: i64 = 9149;

/// La carpeta de la app si trae el mod al lado (como en el zip de la release).
pub fn bundled_rdr2_mod() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    has_rdr2_mod(&dir).then_some(dir)
}

fn has_rdr2_mod(dir: &Path) -> bool {
    dir.join(RDR2_ASI).is_file() && rdr2_config(dir).is_file()
}

/// El primer nombre libre para guardar lo que se va a pisar: nunca se pierde un respaldo anterior.
fn backup_path(path: &Path) -> PathBuf {
    let name = |n: u32| PathBuf::from(if n == 1 { format!("{}.original", path.display()) } else { format!("{}.original-{n}", path.display()) });
    (1..).map(name).find(|p| !p.exists()).expect("siempre hay un nombre libre")
}

/// Copia el mod a la carpeta del juego. Lo distinto que hubiera queda guardado con «.original».
/// Devuelve los respaldos que se hicieron.
pub fn install_rdr2(dir: &str, port: i64, bundle: &Path) -> Result<Vec<PathBuf>, String> {
    if !has_rdr2_mod(bundle) {
        return Err("No están ChaosMod.asi y ChaosMod/config.json al lado de la app.".to_string());
    }
    let game = Path::new(dir);
    if dir.is_empty() || !game.join("RDR2.exe").is_file() {
        return Err("En esa carpeta no está RDR2.exe.".to_string());
    }
    let read = |path: PathBuf| std::fs::read(&path).map_err(|e| format!("No se pudo leer {}: {e}", path.display()));
    let asi = read(bundle.join(RDR2_ASI))?;
    let mut config = read(rdr2_config(bundle))?;
    if port != RDR2_DEFAULT_PORT {
        let mut data = serde_json::from_slice::<Value>(&config).ok().filter(Value::is_object).ok_or("El config.json que viene con la app está roto.")?;
        data["port"] = port.into();
        config = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    }
    let files = [(game.join(RDR2_ASI), asi), (rdr2_config(game), config)];
    let failed = |e: std::io::Error| {
        let hint = if e.kind() == std::io::ErrorKind::PermissionDenied { " Si está en Archivos de programa, copiá ChaosMod.asi y la carpeta ChaosMod a mano." } else { "" };
        format!("No se pudo copiar: {e}. Cerrá el juego y probá de nuevo.{hint}")
    };
    std::fs::create_dir_all(game.join("ChaosMod")).map_err(failed)?;
    // Primero todos los respaldos: si alguno falla, no se pisa nada
    let mut backups = Vec::new();
    let mut before = Vec::new();
    for (path, content) in &files {
        before.push(if path.is_file() { Some(std::fs::read(path).map_err(failed)?) } else { None });
        if before.last().is_some_and(|old| old.as_ref().is_some_and(|old| old != content)) {
            let backup = backup_path(path);
            std::fs::copy(path, &backup).map_err(failed)?;
            backups.push(backup);
        }
    }
    for (i, (path, content)) in files.iter().enumerate() {
        if let Err(e) = std::fs::write(path, content) {
            // Un .asi nuevo con la configuración vieja no sirve: vuelve todo a como estaba
            for ((path, _), old) in files.iter().zip(&before).take(i + 1) {
                let _ = match old {
                    Some(old) => std::fs::write(path, old),
                    None => std::fs::remove_file(path),
                };
            }
            return Err(failed(e));
        }
    }
    Ok(backups)
}

/// `bundle`: la carpeta con el mod que trae la app, para comparar.
pub fn check_rdr2(dir: &str, bundle: Option<&Path>) -> Rdr2Check {
    let dir = Path::new(dir);
    if dir.as_os_str().is_empty() || !dir.is_dir() {
        return Rdr2Check::default();
    }
    Rdr2Check {
        game_found: dir.join("RDR2.exe").is_file(),
        scripthook: dir.join("ScriptHookRDR2.dll").is_file(),
        asi_loader: dir.join("dinput8.dll").is_file(),
        mod_installed: dir.join(RDR2_ASI).is_file(),
        mod_differs: bundle.is_some_and(|b| matches!((std::fs::read(dir.join(RDR2_ASI)), std::fs::read(b.join(RDR2_ASI))), (Ok(x), Ok(y)) if x != y)),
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
    fn guarda_en_un_toml_sin_chatroom() {
        let text = "[Chaos]\nGUIWebsocketPort = 42069\n[Drawing]\nRainbowColors = true\n";
        let info = read_mod_config(text);
        let values = sa_values(&info, "123", &[("RainbowColors", false)]);
        assert_eq!(replace_mod_values(text, &values).unwrap(), text.replace("= true", "= false"));

        let text = format!("{text}[Kick]\nChatroomId = 0\n");
        let values = sa_values(&read_mod_config(&text), " 123 ", &[]);
        assert!(replace_mod_values(&text, &values).unwrap().contains("ChatroomId = 123"));
    }

    #[test]
    fn revisa_la_instalacion_de_rdr2() {
        let check = Rdr2Check { game_found: true, scripthook: true, asi_loader: true, mod_installed: true, mod_differs: false, config: json!({ "app": true, "port": 1000 }) };
        assert_eq!(check.problems(9149), vec!["el mod usa el puerto 1000 y la app el 9149".to_string()]);
        assert_eq!(Rdr2Check::default().problems(9149).len(), 1);
    }

    #[test]
    fn no_da_por_bueno_el_mod_original() {
        let ok = Rdr2Check { game_found: true, scripthook: true, asi_loader: true, mod_installed: true, mod_differs: false, config: json!({ "app": true }) };
        assert!(ok.problems(9149).is_empty());
        for config in [json!({ "twitch": false }), json!({ "app": false }), Value::Null] {
            assert_eq!(Rdr2Check { config, ..ok.clone() }.problems(9149).len(), 1);
        }
        assert_eq!(Rdr2Check { mod_differs: true, ..ok }.problems(9149).len(), 1);
    }

    /// Una carpeta de prueba vacía, con `bundle/` (lo que trae la app) y `game/` (el juego).
    fn folders(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("chaos_core_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (bundle, game) = (root.join("bundle"), root.join("game"));
        std::fs::create_dir_all(bundle.join("ChaosMod")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(bundle.join("ChaosMod.asi"), "nuevo").unwrap();
        std::fs::write(rdr2_config(&bundle), r#"{"app":true,"port":9149}"#).unwrap();
        std::fs::write(game.join("RDR2.exe"), "").unwrap();
        (root, bundle, game)
    }

    #[test]
    fn copia_el_mod_y_respalda_lo_que_pisa() {
        let (root, bundle, game) = folders("instala");
        let dir = game.display().to_string();
        assert_eq!(install_rdr2(&dir, 9149, &bundle).unwrap(), Vec::<PathBuf>::new());
        let check = check_rdr2(&dir, Some(&bundle));
        assert!(check.mod_installed && !check.mod_differs && check.config["app"] == true);
        // Otra vez lo mismo: no hay nada que respaldar
        assert!(install_rdr2(&dir, 9149, &bundle).unwrap().is_empty());

        std::fs::write(game.join("ChaosMod.asi"), "viejo").unwrap();
        assert!(check_rdr2(&dir, Some(&bundle)).mod_differs);
        let first = install_rdr2(&dir, 9149, &bundle).unwrap();
        std::fs::write(game.join("ChaosMod.asi"), "más viejo").unwrap();
        let second = install_rdr2(&dir, 9149, &bundle).unwrap();
        assert_eq!(std::fs::read_to_string(&first[0]).unwrap(), "viejo");
        assert_eq!(std::fs::read_to_string(&second[0]).unwrap(), "más viejo");
        assert_eq!(std::fs::read_to_string(game.join("ChaosMod.asi")).unwrap(), "nuevo");

        install_rdr2(&dir, 5000, &bundle).unwrap();
        assert_eq!(check_rdr2(&dir, Some(&bundle)).config["port"], 5000);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn si_falla_a_la_mitad_deja_el_mod_como_estaba() {
        let (root, bundle, game) = folders("a_medias");
        // Una carpeta con el nombre del archivo hace fallar la segunda escritura
        std::fs::create_dir_all(rdr2_config(&game)).unwrap();
        assert!(install_rdr2(&game.display().to_string(), 9149, &bundle).is_err());
        assert!(!game.join("ChaosMod.asi").exists());
        std::fs::write(game.join("ChaosMod.asi"), "viejo").unwrap();
        assert!(install_rdr2(&game.display().to_string(), 9149, &bundle).is_err());
        assert_eq!(std::fs::read_to_string(game.join("ChaosMod.asi")).unwrap(), "viejo");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_copia_fuera_de_la_carpeta_del_juego() {
        let (root, bundle, game) = folders("sin_juego");
        std::fs::remove_file(game.join("RDR2.exe")).unwrap();
        assert!(install_rdr2(&game.display().to_string(), 9149, &bundle).is_err());
        assert!(install_rdr2("", 9149, &bundle).is_err());
        assert!(!game.join("ChaosMod.asi").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
