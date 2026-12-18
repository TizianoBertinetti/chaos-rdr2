//! Eventos del stream (follows, subs, regalos, bits, donaciones, raids) ya normalizados.
//! Recorte de StreamerHub (`crates/hub/src/alerts.rs`): solo lo que usan los conectores y el motor.

use serde::Serialize;

pub const ALERT_TYPES: [&str; 8] = ["follow", "sub", "resub", "gift", "bits", "donation", "raid", "other"];

/// Un evento antes de normalizar: lo arma cada plataforma.
#[derive(Debug, Clone, Default)]
pub struct AlertInput {
    pub kind: &'static str,
    pub platform: &'static str,
    pub username: String,
    pub amount: Option<f64>,
    pub amount_text: String,
    pub title: String,
    pub message: String,
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    #[serde(rename = "type")]
    pub kind: String,
    pub platform: String,
    pub username: String,
    pub amount: f64,
    pub amount_text: String,
    pub title: String,
    pub message: String,
    pub image_url: String,
}

/// Monto explícito (aunque sea 0), nunca negativo; sin número válido, 1.
pub fn parse_amount(raw: Option<f64>) -> f64 {
    match raw {
        Some(n) if n.is_finite() => n.max(0.0),
        _ => 1.0,
    }
}

/// Lo mismo desde texto ("42", "-10", "", "invalido").
pub fn parse_amount_text(raw: &str) -> f64 {
    if raw.trim().is_empty() {
        return 1.0;
    }
    parse_amount(raw.trim().parse::<f64>().ok())
}

fn cut(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

pub fn format(ev: AlertInput) -> Alert {
    let kind = if ALERT_TYPES.contains(&ev.kind) { ev.kind } else { "other" };
    let username = if ev.username.is_empty() { "Alguien".to_string() } else { ev.username };
    Alert {
        kind: kind.to_string(),
        platform: ev.platform.to_string(),
        username: cut(&username, 60),
        amount: parse_amount(ev.amount),
        amount_text: cut(&ev.amount_text, 30),
        title: cut(&ev.title, 200),
        message: cut(ev.message.trim(), 300),
        image_url: if ev.image_url.starts_with("https://") { ev.image_url } else { String::new() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respeta_el_0_explicito_y_limita_negativos() {
        assert_eq!(parse_amount(Some(0.0)), 0.0);
        assert_eq!(parse_amount(Some(-5.0)), 0.0);
        assert_eq!(parse_amount(None), 1.0);
        assert_eq!(parse_amount_text("42"), 42.0);
        assert_eq!(parse_amount_text("invalido"), 1.0);
    }

    #[test]
    fn valores_por_defecto_y_recortes() {
        let alert = format(AlertInput { kind: "rara", platform: "kick", username: String::new(), image_url: "http://x".into(), ..Default::default() });
        assert_eq!((alert.kind.as_str(), alert.username.as_str(), alert.image_url.as_str()), ("other", "Alguien", ""));
    }
}
