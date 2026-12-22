//! Chaos Mod de Red Dead Redemption 2: ChaosMod.asi abre el WebSocket y la app se conecta.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chaos_core::engine::Game;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    chaos_core::run(chaos_core::GameSpec {
        game: Game::Rdr2,
        app_id: "Chaos RDR2",
        title: "Chaos Mod · Red Dead Redemption 2",
        effects: include_str!("../assets/chaos_effects_rdr2.json"),
        icon: include_bytes!("../assets/icon.png"),
        repo: "TizianoBertinetti/chaos-rdr2",
    })?;
    Ok(())
}
