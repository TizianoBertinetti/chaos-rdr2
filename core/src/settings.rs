//! Ajustes de cada app en `%APPDATA%\<app>\settings.json`.

use serde_json::Value;
use std::path::{Path, PathBuf};

pub fn path(app: &str) -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join(app).join("settings.json")
}

/// Completa lo guardado con los valores por defecto que falten (también adentro de objetos).
pub fn merge(defaults: &Value, saved: &Value) -> Value {
    match (defaults, saved) {
        (Value::Object(d), Value::Object(s)) => {
            let mut out = s.clone();
            for (key, value) in d {
                let merged = match s.get(key) {
                    Some(found) => merge(value, found),
                    None => value.clone(),
                };
                out.insert(key.clone(), merged);
            }
            Value::Object(out)
        }
        // `null` en los defaults: cualquier cosa guardada vale (p. ej. `disabled_effects`)
        (Value::Null, found) => found.clone(),
        (d, s) if std::mem::discriminant(d) == std::mem::discriminant(s) => s.clone(),
        // Número entero o con coma: los dos son números
        (Value::Number(_), Value::Number(_)) => saved.clone(),
        (d, _) => d.clone(),
    }
}

/// Los ajustes y, si el archivo no se pudo leer, un aviso para el historial.
pub fn load(app: &str, defaults: &Value) -> (Value, Option<String>) {
    load_file(&path(app), defaults)
}

/// Un archivo dañado se aparta como `settings.json.roto`: guardar encima borraría los canales y las reglas.
fn load_file(file: &Path, defaults: &Value) -> (Value, Option<String>) {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (defaults.clone(), None),
        Err(e) => return (defaults.clone(), Some(format!("No se pudieron leer los ajustes ({e}): se usan los de fábrica."))),
    };
    // El Bloc de notas puede guardar con BOM
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    if let Some(saved) = serde_json::from_slice::<Value>(text).ok().filter(Value::is_object) {
        return (merge(defaults, &saved), None);
    }
    let name = |n: u32| file.with_extension(if n == 1 { "json.roto".to_string() } else { format!("json.roto-{n}") });
    let kept = (1..).map(name).find(|p| !p.exists()).expect("siempre hay un nombre libre");
    let warning = match std::fs::rename(file, &kept).or_else(|_| std::fs::copy(file, &kept).map(|_| ())) {
        Ok(()) => format!("El archivo de ajustes estaba dañado: se usan los de fábrica y el anterior quedó en {}.", kept.display()),
        Err(e) => format!("El archivo de ajustes está dañado y no se pudo hacer una copia ({e}): el próximo cambio lo va a reemplazar."),
    };
    (defaults.clone(), Some(warning))
}

/// Escribe a un archivo temporal y lo renombra: si se corta a la mitad, queda el anterior.
pub fn save(app: &str, settings: &Value) -> std::io::Result<()> {
    let file = path(app);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(settings).unwrap_or_default() + "\n";
    std::fs::write(&tmp, &text)?;
    if std::fs::rename(&tmp, &file).is_err() {
        // Algunas carpetas virtualizadas de Windows no dejan renombrar: se escribe directo
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(&file, text)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn completa_lo_que_falta_sin_pisar_lo_guardado() {
        let defaults = json!({ "port": 42069, "events": { "gap": 8, "enabled": true }, "disabled_effects": null });
        let saved = json!({ "port": 1234, "events": { "gap": 3 }, "disabled_effects": ["a"], "port_typo": "x" });
        let merged = merge(&defaults, &saved);
        assert_eq!(merged["port"], 1234);
        assert_eq!(merged["events"], json!({ "gap": 3, "enabled": true }));
        assert_eq!(merged["disabled_effects"], json!(["a"]));
    }

    #[test]
    fn un_archivo_dañado_se_aparta_sin_perderlo() {
        let dir = std::env::temp_dir().join(format!("chaos_core_ajustes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        let defaults = json!({ "port": 1 });
        assert_eq!(load_file(&file, &defaults), (defaults.clone(), None), "la primera vez no avisa");
        std::fs::write(&file, "\u{feff}{ \"port\": 2 }").unwrap();
        assert_eq!(load_file(&file, &defaults), (json!({ "port": 2 }), None), "con BOM se lee igual");
        for (broken, kept) in [("{ \"port\": 3,", "settings.json.roto"), ("", "settings.json.roto-2"), ("[]", "settings.json.roto-3")] {
            std::fs::write(&file, broken).unwrap();
            let (settings, warning) = load_file(&file, &defaults);
            assert_eq!(settings, defaults);
            assert!(warning.expect("avisa").contains(kept));
            assert_eq!(std::fs::read_to_string(dir.join(kept)).unwrap(), broken);
            assert!(!file.exists());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn un_tipo_equivocado_vuelve_al_valor_por_defecto() {
        assert_eq!(merge(&json!({ "port": 1 }), &json!({ "port": "abc" })), json!({ "port": 1 }));
        assert_eq!(merge(&json!({ "a": 1 }), &Value::Null), json!({ "a": 1 }));
    }
}
