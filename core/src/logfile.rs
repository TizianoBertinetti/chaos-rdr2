//! Registro en `%APPDATA%\<app>\chaos.log`: el historial de la ventana y los errores graves.
//! No se guardan los mensajes del chat.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Al pasar este tamaño, el archivo se guarda como `chaos.log.1` y se empieza otro.
const MAX_BYTES: u64 = 1024 * 1024;

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// Empieza a registrar y anota los panics (sin consola, si no se perderían).
pub fn init(app: &str) {
    if FILE.set(crate::settings::path(app).with_file_name("chaos.log")).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write(&format!("PANIC: {info}"));
        previous(info);
    }));
}

pub fn path() -> Option<&'static Path> {
    FILE.get().map(PathBuf::as_path)
}

/// Si no se puede escribir, la app sigue igual.
pub fn write(line: &str) {
    if let Some(file) = path() {
        let _ = append(file, line, MAX_BYTES);
    }
}

fn append(file: &Path, line: &str, max: u64) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if std::fs::metadata(file).is_ok_and(|m| m.len() >= max) {
        std::fs::rename(file, file.with_extension("log.1"))?;
    }
    let mut out = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(out, "{} {line}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrega_lineas_y_rota() {
        let dir = std::env::temp_dir().join(format!("chaos_core_log_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("chaos.log");
        append(&file, "uno", 30).unwrap();
        append(&file, "dos", 30).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap().lines().count(), 2);
        append(&file, "tres", 30).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().ends_with("tres\n"));
        assert!(std::fs::read_to_string(dir.join("chaos.log.1")).unwrap().contains("uno"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
