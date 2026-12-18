//! Los colores y la letra de cada app: GTA SA negro y blanco con el verde de Grove Street de acento y Grenze Gotisch, RDR2 papel envejecido con Rye e IM Fell English.

use crate::engine::Game;
use eframe::egui::{self, Color32, FontFamily, FontId};
use std::sync::{Arc, OnceLock};

pub struct Theme {
    pub dark: bool,
    /// El título partido en dos: la segunda parte va con el color de acento.
    pub title: (&'static str, &'static str),
    pub subtitle: &'static str,
    /// Números de las opciones de la votación.
    pub numbers: [&'static str; 3],
    /// Tamaño de esos números: los dígitos góticos de GTA SA son más bajos que los romanos de RDR2.
    pub number_size: f32,
    /// La letra de los títulos, el reloj y los números.
    pub display_font: &'static str,
    /// La letra del resto del texto (`None`: la de egui).
    pub body_font: Option<&'static str>,
    pub bg: Color32,
    pub panel: Color32,
    pub field: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// El texto arriba de un botón con el color de acento.
    pub on_accent: Color32,
    pub votes: Color32,
    pub progress: Color32,
    pub track: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub err: Color32,
}

const SA: Theme = Theme {
    dark: true,
    title: ("Chaos", "San Andreas"),
    subtitle: "",
    numbers: ["1", "2", "3"],
    number_size: 27.0,
    display_font: "grenze",
    body_font: None,
    bg: Color32::from_rgb(18, 18, 18),
    panel: Color32::from_rgb(26, 26, 26),
    field: Color32::from_rgb(34, 34, 34),
    line: Color32::from_rgb(47, 47, 47),
    text: Color32::from_rgb(242, 242, 242),
    muted: Color32::from_rgb(154, 154, 154),
    accent: Color32::from_rgb(47, 158, 68),
    on_accent: Color32::from_rgb(255, 255, 255),
    votes: Color32::from_rgb(47, 158, 68),
    progress: Color32::from_rgb(242, 242, 242),
    track: Color32::from_rgb(42, 42, 42),
    ok: Color32::from_rgb(76, 187, 94),
    warn: Color32::from_rgb(224, 178, 74),
    err: Color32::from_rgb(217, 83, 79),
};

const RDR2: Theme = Theme {
    dark: false,
    title: ("Chaos", "Redemption"),
    subtitle: "Votado por el chat",
    numbers: ["I", "II", "III"],
    number_size: 19.0,
    display_font: "rye",
    body_font: Some("imfell"),
    bg: Color32::from_rgb(230, 219, 193),
    panel: Color32::from_rgb(237, 227, 204),
    field: Color32::from_rgb(245, 238, 222),
    line: Color32::from_rgb(138, 117, 88),
    text: Color32::from_rgb(43, 33, 24),
    muted: Color32::from_rgb(122, 101, 80),
    accent: Color32::from_rgb(163, 32, 27),
    on_accent: Color32::from_rgb(243, 234, 214),
    votes: Color32::from_rgb(90, 70, 50),
    progress: Color32::from_rgb(163, 32, 27),
    track: Color32::from_rgb(212, 198, 166),
    ok: Color32::from_rgb(61, 107, 46),
    warn: Color32::from_rgb(154, 91, 18),
    err: Color32::from_rgb(163, 32, 27),
};

static ACTIVE: OnceLock<&'static Theme> = OnceLock::new();

/// El tema de la app que está corriendo (GTA SA si todavía no se eligió).
pub fn t() -> &'static Theme {
    ACTIVE.get().copied().unwrap_or(&SA)
}

pub fn for_game(game: Game) -> &'static Theme {
    match game {
        Game::Sa => &SA,
        Game::Rdr2 => &RDR2,
    }
}

/// La letra de los títulos del tema.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

/// Elige el tema y lo aplica a egui: colores, bordes y fuentes.
pub fn apply(ctx: &egui::Context, game: Game) {
    let theme = for_game(game);
    let _ = ACTIVE.set(theme);

    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("grenze", &include_bytes!("../assets/fonts/GrenzeGotisch-SemiBold.ttf")[..]),
        ("rye", &include_bytes!("../assets/fonts/Rye-Regular.ttf")[..]),
        ("imfell", &include_bytes!("../assets/fonts/IMFellEnglish-Regular.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
    }
    // Lo que falte en las fuentes del tema (símbolos, emojis) sale de las de egui
    let mut fallback = fonts.families[&FontFamily::Proportional].clone();
    if let Some(body) = theme.body_font {
        fonts.families.get_mut(&FontFamily::Proportional).expect("egui trae la familia proporcional").insert(0, body.into());
        fallback.insert(0, body.into());
    }
    fallback.insert(0, theme.display_font.into());
    fonts.families.insert(FontFamily::Name("display".into()), fallback);
    ctx.set_fonts(fonts);

    let mut v = if theme.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = theme.bg;
    v.window_fill = theme.panel;
    v.extreme_bg_color = theme.field;
    v.faint_bg_color = theme.panel;
    v.selection.bg_fill = theme.accent;
    v.selection.stroke.color = theme.on_accent;
    v.hyperlink_color = theme.accent;
    v.warn_fg_color = theme.warn;
    v.error_fg_color = theme.err;
    v.window_stroke.color = theme.line;
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::ZERO;
        // El texto va por widget y no con override_text_color, así la pestaña elegida usa on_accent
        w.fg_stroke.color = theme.text;
    }
    v.widgets.noninteractive.bg_stroke.color = theme.line;
    v.widgets.noninteractive.bg_fill = theme.panel;
    v.widgets.inactive.weak_bg_fill = theme.field;
    v.widgets.inactive.bg_fill = theme.field;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, theme.line);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, theme.accent);
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, theme.accent);
    v.window_corner_radius = egui::CornerRadius::ZERO;
    v.menu_corner_radius = egui::CornerRadius::ZERO;
    ctx.set_visuals(v);
}
