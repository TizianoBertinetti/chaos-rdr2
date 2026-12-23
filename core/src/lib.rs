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
