//! Visita guiada: oscurece la ventana menos el control que hay que usar y avanza sola cuando la persona lo usa.
//! Se abre la primera vez, si no hay ningún canal guardado, y se repite desde Juego → Acerca de.

use crate::engine::Game;
use crate::theme::{display, t};
use eframe::egui::{self, Color32, Context, Id, Order, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};

const CARD_WIDTH: f32 = 340.0;
const MARGIN: f32 = 14.0;
const STEPS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Intro,
    Channel,
    Mod,
    Start,
    Connect,
}

/// Lo que la visita puede señalar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    ChatTab,
    GameTab,
    RoundTab,
    Channels,
    Mod,
    StartButton,
    State,
}

/// Lo que se mira de la app para saber si el paso ya está hecho.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    /// Se guardó algún canal desde que empezó la visita.
    pub saved: bool,
    pub connected: bool,
    pub error: String,
    pub mod_ready: bool,
    pub running: bool,
}

/// La pestaña abierta, en los términos de la visita.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Chat,
    Game,
    Round,
    Other,
}

impl Step {
    fn number(self) -> Option<usize> {
        match self {
            Step::Intro => None,
            Step::Channel => Some(1),
            Step::Mod => Some(2),
            Step::Start => Some(3),
            Step::Connect => Some(4),
        }
    }

    fn next(self) -> Option<Step> {
        match self {
            Step::Intro => Some(Step::Channel),
            Step::Channel => Some(Step::Mod),
            Step::Mod => Some(Step::Start),
            Step::Start => Some(Step::Connect),
            Step::Connect => None,
        }
    }

    /// Ya está hecho lo que pide.
    fn done(self, seen: &Seen) -> bool {
        match self {
            Step::Channel => seen.saved && seen.connected,
            Step::Mod => seen.mod_ready,
            Step::Start => seen.running,
            Step::Intro | Step::Connect => false,
        }
    }

    /// Qué señalar: si está en otra pestaña, primero la pestaña.
    fn target(self, place: Place) -> Option<Target> {
        let at = |there: Place, target: Target, tab: Target| Some(if place == there { target } else { tab });
        match self {
            Step::Intro => None,
            Step::Channel => at(Place::Chat, Target::Channels, Target::ChatTab),
            Step::Mod => at(Place::Game, Target::Mod, Target::GameTab),
            Step::Start => at(Place::Round, Target::StartButton, Target::RoundTab),
            Step::Connect => Some(Target::State),
        }
    }
}

#[derive(Default)]
pub struct Tour {
    step: Option<Step>,
    /// El paso ya estaba hecho al llegar: se muestra igual, con «Seguir».
    already: bool,
    card_height: f32,
}

fn key(target: Target) -> Id {
    Id::unique(("visita", target))
}

/// Anota dónde quedó un control para poder señalarlo.
pub fn mark(ctx: &Context, target: Target, rect: Rect) {
    ctx.data_mut(|data| data.insert_temp(key(target), rect));
}

/// Los cuatro rectángulos que rodean el hueco, sin superponerse.
fn around(hole: Rect, view: Rect) -> [Rect; 4] {
    [
        Rect::from_min_max(view.min, Pos2::new(view.right(), hole.top())),
        Rect::from_min_max(Pos2::new(view.left(), hole.bottom()), view.max),
        Rect::from_min_max(Pos2::new(view.left(), hole.top()), hole.left_bottom()),
        Rect::from_min_max(hole.right_top(), Pos2::new(view.right(), hole.bottom())),
    ]
}

/// Dónde va la tarjeta: al costado, abajo o arriba de lo señalado, siempre entera en la ventana.
fn card_place(hole: Option<Rect>, height: f32, view: Rect) -> Pos2 {
    let size = egui::vec2(CARD_WIDTH, height);
    let Some(hole) = hole else { return Rect::from_center_size(view.center(), size).min };
    let max = Pos2::new((view.right() - CARD_WIDTH - MARGIN).max(MARGIN), (view.bottom() - height - MARGIN).max(MARGIN));
    let (x, y) = (hole.left().clamp(MARGIN, max.x), hole.top().clamp(MARGIN, max.y));
    if hole.bottom() + MARGIN <= max.y {
        Pos2::new(x, hole.bottom() + MARGIN)
    } else if hole.right() + MARGIN <= max.x {
        Pos2::new(hole.right() + MARGIN, y)
    } else if hole.left() - MARGIN - CARD_WIDTH >= view.left() {
        Pos2::new(hole.left() - MARGIN - CARD_WIDTH, y)
    } else if hole.top() - MARGIN - height >= view.top() {
        Pos2::new(x, hole.top() - MARGIN - height)
    } else {
        max
    }
}

fn words(step: Step, target: Option<Target>, game: Game) -> (&'static str, &'static str) {
    match (step, target) {
        (Step::Intro, _) => ("Dejalo andando con el juego", "Te muestro en la app qué tocar: tu canal, el mod y el comienzo de la votación. Podés saltar cualquier paso."),
        (Step::Channel, Some(Target::ChatTab)) => ("Conectá tu chat", "Tocá la pestaña «Chat»."),
        (Step::Channel, _) => ("Conectá tu chat", "Escribí tu usuario en una plataforma o en varias y tocá «Guardar y conectar». No hace falta iniciar sesión."),
        (Step::Mod, Some(Target::GameTab)) => ("Poné el mod en el juego", "Tocá la pestaña «Juego»."),
        (Step::Mod, _) => match game {
            Game::Rdr2 => ("Poné el mod en el juego", "Tocá «Buscar…» y elegí la carpeta donde está RDR2.exe. La app revisa qué falta y copia el mod. Script Hook RDR2 se baja aparte."),
            Game::Sa => ("Poné el mod en el juego", "Copiá en la carpeta del GTA lo que hay dentro de «mod» en el ZIP y abrí el juego una vez. Después tocá «Buscar…» y elegí TrilogyChaosMod.SA.toml, que está en «scripts»."),
        },
        (Step::Start, Some(Target::RoundTab)) => ("Empezá la votación", "Tocá la pestaña «Ronda»."),
        (Step::Start, _) => ("Empezá la votación", "Tocá «Iniciar Chaos». El chat vota escribiendo 1, 2 o 3."),
        (Step::Connect, _) => ("Abrí el juego", "Cargá una partida. Arriba va a cambiar de «Esperando al juego» a «Juego conectado». Si no cambia, mirá el Historial en Ronda. Para ver esta visita de nuevo: Juego, «Acerca de»."),
    }
}

fn draw_backdrop(ctx: &Context, view: Rect, hole: Option<Rect>) {
    let shade = Color32::from_black_alpha(if t().dark { 170 } else { 120 });
    let parts = hole.map_or_else(|| vec![view], |hole| around(hole, view).to_vec());
    for (i, part) in parts.into_iter().enumerate().filter(|(_, part)| part.is_positive()) {
        // El área frena los clics: fuera del hueco no se toca nada sin querer
        egui::Area::new(Id::unique(("visita-sombra", i))).order(Order::Foreground).fixed_pos(part.min).constrain(false).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(part.size(), Sense::click_and_drag());
            ui.painter().rect_filled(rect, 0.0, shade);
        });
    }
    if let Some(hole) = hole {
        let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("visita-borde")));
        painter.rect_stroke(hole, 3.0, Stroke::new(2.5, t().accent), StrokeKind::Inside);
    }
}

impl Tour {
    pub fn active(&self) -> bool {
        self.step.is_some()
    }

    pub fn start(&mut self) {
        self.step = Some(Step::Intro);
    }

    fn go(&mut self, step: Option<Step>, seen: &Seen) {
        self.already = step.is_some_and(|step| step.done(seen));
        self.step = step;
    }

    /// Avanza si la persona terminó el paso desde que llegó.
    fn follow(&mut self, seen: &Seen) {
        if let Some(step) = self.step {
            if step.done(seen) && !self.already {
                self.go(step.next(), seen);
            }
        }
    }

    fn draw_card(
        &self,
        ctx: &Context,
        step: Step,
        target: Option<Target>,
        game: Game,
        seen: &Seen,
        place: Pos2,
    ) -> (f32, Option<Option<Step>>) {
        let mut next = None;
        let card = egui::Area::new(Id::unique("visita-tarjeta")).order(Order::Tooltip).fixed_pos(place).constrain(false).show(ctx, |ui| {
            egui::Frame::new().fill(t().panel).stroke(Stroke::new(1.0, t().line)).corner_radius(4.0).inner_margin(16.0).show(ui, |ui| {
                ui.set_width(CARD_WIDTH - 34.0);
                let (title, text) = words(step, target, game);
                if let Some(number) = step.number() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Paso {number} de {STEPS}")).color(t().muted).size(12.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if step != Step::Connect && ui.button("Salir").clicked() {
                                next = Some(None);
                            }
                        });
                    });
                }
                // La gótica del GTA es para el logo: en una frase cuesta leerla
                let font = if game == Game::Sa { egui::FontId::proportional(19.0) } else { display(20.0) };
                ui.label(RichText::new(title).font(font).strong().color(t().text));
                ui.label(RichText::new(text).color(t().text).size(14.0));
                let waiting = step == Step::Channel && seen.saved && !seen.connected;
                if waiting {
                    let (color, text) = if seen.error.is_empty() { (t().muted, "Conectando…") } else { (t().warn, seen.error.as_str()) };
                    ui.label(RichText::new(text).color(color).size(12.5));
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let (label, strong) = match step {
                        Step::Intro => ("Empezar", true),
                        Step::Connect => ("Listo", true),
                        _ if self.already => ("Seguir", true),
                        _ if waiting => ("Seguir igual", false),
                        _ => ("Saltar este paso", false),
                    };
                    let button = if strong { egui::Button::new(RichText::new(label).strong().color(t().on_accent)).fill(t().accent) } else { egui::Button::new(label) };
                    if ui.add(button).clicked() {
                        next = Some(step.next());
                    }
                    if step == Step::Intro && ui.button("Ahora no").clicked() {
                        next = Some(None);
                    }
                });
            });
        });
        (card.response.rect.height(), next)
    }

    /// Dibuja la visita encima de la ventana.
    pub fn show(&mut self, ctx: &Context, game: Game, place: Place, seen: &Seen) {
        self.follow(seen);
        let Some(step) = self.step else { return };
        let view = ctx.content_rect();
        let target = step.target(place);
        let hole = target.and_then(|target| ctx.data(|data| data.get_temp::<Rect>(key(target)))).map(|rect| rect.expand(5.0).intersect(view.shrink(2.0))).filter(|rect| rect.is_positive());
        draw_backdrop(ctx, view, hole);
        // El último paso manda a mirar el Historial, que está justo debajo de lo señalado: la tarjeta va al pie
        let place = if step == Step::Connect { view.max - egui::vec2(CARD_WIDTH + MARGIN, self.card_height + MARGIN) } else { card_place(hole, self.card_height, view) };
        let (height, next) = self.draw_card(ctx, step, target, game, seen, place);
        if (height - self.card_height).abs() > 0.5 {
            self.card_height = height;
            ctx.request_repaint();
        }
        if let Some(step) = next {
            self.go(step, seen);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(step: Step) -> Tour {
        Tour { step: Some(step), ..Default::default() }
    }

    #[test]
    fn avanza_con_lo_que_hace_la_persona() {
        let mut tour = at(Step::Channel);
        let mut seen = Seen { connected: true, ..Default::default() };
        tour.follow(&seen);
        assert_eq!(tour.step, Some(Step::Channel), "un canal de antes no cuenta");
        seen.saved = true;
        tour.follow(&seen);
        assert_eq!(tour.step, Some(Step::Mod));
        seen.mod_ready = true;
        tour.follow(&seen);
        assert_eq!(tour.step, Some(Step::Start));
        seen.running = true;
        tour.follow(&seen);
        assert_eq!(tour.step, Some(Step::Connect));
        tour.follow(&seen);
        assert_eq!(tour.step, Some(Step::Connect), "el último se cierra con «Listo»");
    }

    #[test]
    fn lo_que_ya_estaba_hecho_se_muestra_igual() {
        let seen = Seen { mod_ready: true, ..Default::default() };
        let mut tour = at(Step::Channel);
        tour.go(Step::Channel.next(), &seen);
        tour.follow(&seen);
        assert_eq!((tour.step, tour.already), (Some(Step::Mod), true));
    }

    #[test]
    fn primero_senala_la_pestana() {
        assert_eq!(Step::Channel.target(Place::Round), Some(Target::ChatTab));
        assert_eq!(Step::Channel.target(Place::Chat), Some(Target::Channels));
        assert_eq!(Step::Mod.target(Place::Other), Some(Target::GameTab));
        assert_eq!(Step::Start.target(Place::Round), Some(Target::StartButton));
        assert_eq!(Step::Intro.target(Place::Round), None);
    }

    #[test]
    fn la_tarjeta_no_tapa_lo_que_senala_ni_se_sale() {
        for view in [Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 720.0)), Rect::from_min_size(Pos2::ZERO, egui::vec2(820.0, 520.0))] {
            let half = view.width() / 2.0;
            for hole in [
                Rect::from_min_size(Pos2::new(200.0, 8.0), egui::vec2(60.0, 26.0)),
                Rect::from_min_size(Pos2::new(8.0, 50.0), egui::vec2(half - 16.0, 300.0)),
                Rect::from_min_size(Pos2::new(half, 50.0), egui::vec2(half - 8.0, view.height() - 60.0)),
            ] {
                let card = Rect::from_min_size(card_place(Some(hole), 210.0, view), egui::vec2(CARD_WIDTH, 210.0));
                assert!(view.contains_rect(card), "se sale: {card:?}");
                assert!(!card.intersect(hole).is_positive(), "tapa {hole:?}");
                let area: f32 = around(hole, view).iter().map(|r| r.area()).sum();
                assert!((area + hole.area() - view.area()).abs() < 1.0);
            }
        }
    }
}
