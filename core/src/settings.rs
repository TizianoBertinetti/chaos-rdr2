//! Ajustes de cada app en `%APPDATA%\<app>\settings.json`.

use serde_json::Value;
use std::path::PathBuf;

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

pub fn load(app: &str, defaults: &Value) -> Value {
    let saved = std::fs::read_to_string(path(app)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    merge(defaults, &saved)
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
    fn un_tipo_equivocado_vuelve_al_valor_por_defecto() {
        assert_eq!(merge(&json!({ "port": 1 }), &json!({ "port": "abc" })), json!({ "port": 1 }));
        assert_eq!(merge(&json!({ "a": 1 }), &Value::Null), json!({ "a": 1 }));
    }
}
