//! Aviso de versión nueva: se mira la última release publicada en GitHub. No manda datos.
//! Sin red, sin releases o con cualquier respuesta rara, no dice nada.

use serde_json::Value;
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// La página de descargas. Se arma acá: no se abre ninguna dirección que venga en la respuesta.
pub fn releases_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest")
}

/// `v1.2.3` o `1.2.3` (lo que siga a `-` o `+` se ignora).
fn parse(version: &str) -> Option<[u64; 3]> {
    let version = version.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut parts = version.split('.').map(|p| p.parse::<u64>().ok());
    let out = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(out)
}

/// La versión de `release` (la respuesta de GitHub) si es más nueva que `current`.
pub fn newer(release: &Value, current: &str) -> Option<String> {
    let found = parse(release["tag_name"].as_str()?)?;
    (found > parse(current)?).then(|| found.map(|n| n.to_string()).join("."))
}

pub async fn check(repo: &str) -> Option<String> {
    let client = reqwest::Client::builder().user_agent("chaos-mod").timeout(Duration::from_secs(10)).build().ok()?;
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let release = client.get(url).send().await.ok()?.error_for_status().ok()?.json::<Value>().await.ok()?;
    newer(&release, VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn avisa_solo_si_es_mas_nueva() {
        let tag = |t: &str| json!({ "tag_name": t });
        assert_eq!(newer(&tag("v0.2.0"), "0.1.0"), Some("0.2.0".to_string()));
        assert_eq!(newer(&tag("v0.10.0"), "0.9.9"), Some("0.10.0".to_string()));
        assert_eq!(newer(&tag("v0.1.0"), "0.1.0"), None);
        assert_eq!(newer(&tag("v0.0.9"), "0.1.0"), None);
        for raro in ["", "nightly", "v1", "1.2.3.4"] {
            assert_eq!(newer(&tag(raro), "0.1.0"), None);
        }
        assert_eq!(newer(&json!({ "message": "Not Found" }), "0.1.0"), None);
    }
}
