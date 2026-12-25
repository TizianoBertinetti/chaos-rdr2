//! Núcleo compartido de los Chaos Mod standalone (GTA SA y RDR2): motor de votaciones,
//! conexión con el juego, chat de Kick, Twitch, YouTube y TikTok, y la ventana.
//!
//! El motor y los conectores de chat vienen de StreamerHub (`streamer_hub_rs/crates/hub`).

pub mod alerts;
pub mod bus;
pub mod engine;
pub mod events;
pub mod kick;
pub mod kick_events;
pub mod logfile;
pub mod mods;
pub mod runtime;
pub mod settings;
pub mod theme;
pub mod tiktok;
pub mod tiktok_proto;
mod tour;
pub mod twitch;
pub mod ui;
pub mod update;
pub mod youtube;

pub use ui::{run, GameSpec};

/// El navegador con el que se presentan los pedidos a TikTok, YouTube y otras páginas: se actualiza acá.
pub(crate) const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
