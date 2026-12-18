<img src="RDR2/assets/icon.png" alt="Logo de Chaos RDR2" width="88">

# Chaos RDR2

![Rust](https://img.shields.io/badge/Rust-egui-B7410E?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078D6?logo=windows&logoColor=white)
![Licencia MIT](https://img.shields.io/badge/licencia-MIT-blue)

Aplicación standalone en Rust para que el chat de Kick, Twitch, YouTube y TikTok vote efectos en Red Dead Redemption 2 en tiempo real, sin necesidad de tener StreamerHub abierto.

## Arquitectura

```mermaid
flowchart LR
    CHAT["Chat público (Kick, Twitch, YouTube, TikTok)"] -->|"Mensajes y eventos"| ENG["ChaosRDR2.exe (motor de votación)"]
    ENG <-->|"WebSocket local :9149"| MOD["ChaosMod.asi (fork GPL-3.0)"]
    MOD -->|"Script Hook RDR2"| GAME["Red Dead Redemption 2"]
```

El motor corre en un hilo separado de la interfaz (`egui`), así que las rondas siguen corriendo aunque la ventana esté minimizada.

## Requisitos y compilación

Necesita Windows 10/11 y [Rust](https://rustup.rs) estable.

```powershell
cargo build --release          # genera target\release\ChaosRDR2.exe
cargo test --workspace         # tests del motor, conectores y ajustes
```

El ejecutable es autónomo e incluye la lista de efectos adentro. La configuración se guarda en `%APPDATA%\Chaos RDR2\settings.json`.

## Uso

1. En Chat, escribí el canal de cada plataforma y tocá "Guardar y conectar". Se lee el chat público sin iniciar sesión, y de ahí mismo salen los eventos del stream (subs, regalos, raids, bits, Super Chats y regalos de TikTok).
2. Tocá "Iniciar Chaos" y abrí el juego. El chat vota escribiendo `1`, `2` o `3`.
3. En Reglas y Efectos podés ajustar la duración por gravedad, metaefectos, eventos del stream y qué efectos pueden salir.
4. En Juego apuntá a la carpeta de instalación de Red Dead Redemption 2.

Requiere Script Hook RDR2 y el fork `ChaosMod.asi` de StreamerHub ([TizianoBertinetti/ChaosModRDR](https://github.com/TizianoBertinetti/ChaosModRDR), rama `streamer-hub`, GPL-3.0). Esta app no lo instala: copialo a mano a la carpeta del juego junto con su carpeta `ChaosMod/`.

## Estructura y créditos

| Carpeta | Contenido |
|---|---|
| `RDR2/` | Binario `ChaosRDR2`, `build.rs`, ícono y configuración propia |
| `core/` | Motor de votaciones, conectores de las 4 plataformas, interfaz `egui` y tema papel envejecido |

Las tipografías `Rye` (títulos) e `IM Fell English` (cuerpo), con licencia SIL OFL 1.1, viven en `core/assets/fonts/`. El ícono de la app está en `RDR2/assets/icon.png` e incrustado en el `.exe` desde `build.rs`.

## Licencia

[MIT](https://opensource.org/licenses/MIT) © Tiziano Bertinetti (el mod `ChaosMod.asi` aparte mantiene su licencia GPL-3.0).
