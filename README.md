<img src="RDR2/assets/icon.png" alt="Logo de Chaos RDR2" width="88">

# Chaos RDR2

![Rust](https://img.shields.io/badge/Rust-egui-B7410E?logo=rust&logoColor=white)
![Licencia MIT](https://img.shields.io/badge/licencia-MIT-blue)

El chat de Kick, Twitch, YouTube y TikTok vota efectos en **Red Dead Redemption 2** en tiempo real: cada ronda
hay tres opciones, la gente escribe `1`, `2` o `3` y el ganador se aplica en el juego.

Son dos piezas: la app para Windows (`ChaosRDR2.exe`), que lee el chat, cuenta los votos y decide el efecto, y un
mod (`ChaosMod.asi`) que corre dentro del juego, ejecuta lo que la app le pide y dibuja la votación. No hace
falta Streamer Hub.

![Ventana principal de Chaos RDR2](docs/capturas/app.png)

> [!WARNING]
> **Solo modo historia.** No lo uses en Red Dead Online. Antes de entrar al multijugador sacá
> `dinput8.dll` de la carpeta del juego. Usá una partida aparte: hay efectos que sacan armas, plata
> u honor.

## Qué hace

- **195 efectos** con gravedad (suave, normal, fuerte, extremo) y frecuencia (común, raro, muy raro). Cada uno se
  puede apagar o reconfigurar desde la pestaña Efectos.
- **Rondas de votación** de 30 segundos por defecto, o en dos fases (votar y después esperar). El más votado gana,
  o se sortea con chances proporcionales a los votos. Si nadie vota, sale uno al azar.
- **Metaefectos**: en el 15 % de las rondas una opción cambia las reglas (votos ocultos, gana el menos votado,
  doble caos, votación relámpago o triple caos).
- **Eventos del stream** (follows, subs, regalos, bits, donaciones, raids) que disparan un efecto o el **fuego
  rápido**: un efecto cada medio segundo durante 15 segundos.
- Lee el chat público de cada plataforma, sin iniciar sesión.

## Requisitos

- Windows 10 u 11 de 64 bits.
- Red Dead Redemption 2 para PC.
- [Script Hook RDR2](http://www.dev-c.com/rdr2/scripthookrdr2/) (no viene incluido).

## Descargar e instalar

La versión 0.1.0 todavía no está publicada. Cuando salga va a estar en
[Releases](https://github.com/TizianoBertinetti/chaos-rdr2/releases) como `ChaosRDR2-<versión>.zip`, con su
`.sha256` para comprobar la descarga (`Get-FileHash`). Mientras tanto, el zip se arma como se explica en
[Compilar y probar](#compilar-y-probar).

1. Extraé el zip entero en una carpeta tuya.
2. Bajá Script Hook RDR2 del sitio oficial y copiá `ScriptHookRDR2.dll` y `dinput8.dll` a la carpeta
   del juego (donde está `RDR2.exe`).
3. Abrí `ChaosRDR2.exe`. Todavía no está firmado: si aparece «Windows protegió su PC», tocá
   «Más información» → «Ejecutar de todas formas», solo si bajaste el zip de la página oficial de releases.
   Algún antivirus puede desconfiar de los `.asi` y de `dinput8.dll`.
4. En la pestaña **Juego**, elegí la carpeta del juego y tocá **Copiar el mod a la carpeta del
   juego**. Antes de pisar un archivo distinto lo guarda con `.original`. También podés copiar a mano
   `ChaosMod.asi` y la carpeta `ChaosMod/`.

No uses el mod de las releases de clixff: no abre la conexión con la app.

## Primer uso

La primera vez, una visita guiada señala en la ventana qué tocar y avanza sola a medida que lo hacés. Se puede saltar y repetir desde Juego → Acerca de.

1. En **Chat**, escribí el canal de cada plataforma y tocá «Guardar y conectar». Se lee el chat
   público sin iniciar sesión.
2. Tocá **Iniciar Chaos** y abrí el juego. El chat vota escribiendo `1`, `2` o `3` (también `#2` u `opción 3`).
   Un voto por persona y por ronda; vale el primero.
3. En **Reglas** y **Efectos** ajustás tiempos, metaefectos, eventos del stream y qué puede salir.

### Problemas comunes

| Qué pasa | Qué revisar |
|---|---|
| Queda en «Esperando al juego» | El juego tiene que estar en modo historia, ya cargado. La pestaña Juego dice qué falta. El puerto de la app y `port` de `ChaosMod/config.json` tienen que coincidir. |
| El mod no carga | Script Hook RDR2 tiene que ser compatible con tu versión del juego: después de una actualización de RDR2 puede tardar en salir la nueva. |
| «Mod apagado (F7)» | Apretá F7 en el juego. |
| El juego quedó trabado | F12 mata al personaje. |
| No copia el mod | Cerrá el juego. Si está en `Archivos de programa`, puede pedir permisos: copialo a mano. |

### Desinstalar

Cerrá el juego y la app. En la carpeta del juego:

1. Los archivos terminados en `.original` son lo que había antes de copiar el mod. El de la
   configuración está **adentro** de `ChaosMod/` (`config.json.original`): si lo querés conservar,
   copialo afuera antes de borrar. Los numerados (`.original-2`, `-3`…) son copias posteriores; el
   que no tiene número es el más viejo.
2. Borrá `ChaosMod.asi` y la carpeta `ChaosMod/`.
3. Para volver al mod anterior: renombrá `ChaosMod.asi.original` a `ChaosMod.asi`, creá `ChaosMod/`,
   poné ahí el `config.json.original` y renombralo a `config.json`.
4. Si no usás otros mods, borrá `dinput8.dll` y `ScriptHookRDR2.dll`.

Los ajustes y el registro de la app están en `%APPDATA%\Chaos RDR2`.

## Cómo funciona por dentro

```mermaid
flowchart LR
    CHAT["Chat público (Kick, Twitch, YouTube, TikTok)"] -->|"Mensajes y eventos"| ENG["ChaosRDR2.exe (motor de votación)"]
    ENG <-->|"WebSocket local :9149"| MOD["ChaosMod.asi (fork GPL-3.0)"]
    MOD -->|"Script Hook RDR2"| GAME["Red Dead Redemption 2"]
```

Cada plataforma tiene su conector. Todos mandan los mensajes a un canal interno y el motor los procesa en un hilo
propio, aparte de la ventana (`egui`), cada 250 ms. El motor no abre ninguna conexión: deja mensajes en una cola y
el bucle los pasa al juego por un WebSocket en `127.0.0.1:9149`, donde **el mod es el servidor y la app el
cliente**. Si el juego está cerrado, la app reintenta cada 2 segundos.

Decisiones técnicas:

- **Las reglas viven en la app y el mod solo ejecuta.** Así el motor se prueba sin el juego y las cuatro
  plataformas están en un solo lugar. Costo: sin la app no hay votos del chat.
- **Un fork del mod con WebSocket, en un archivo aparte.** La app puede ser MIT y el mod GPL-3.0. Costo: hay que
  mantener el fork, y app y mod tienen que coincidir (la pestaña Juego los compara).
- **Chat público sin cuentas.** Alcanza con escribir el canal y no se guardan tokens. Costo: no son APIs
  oficiales para este uso, pueden cambiar sin aviso y solo llegan los eventos visibles en público.
- **El motor no toca la red ni el reloj.** Deja órdenes en colas y los tests llaman a `tick` a mano. Costo: el
  bucle, la ventana y la conexión real con el juego no tienen tests.

## Compilar y probar

Windows, Windows PowerShell 5.1 (`powershell`, no `pwsh`), [Rust](https://rustup.rs) estable y las Build Tools de Visual Studio con el SDK de Windows
(para compilar el ícono y la versión).

```powershell
cargo test --workspace
cargo build --release              # target\release\ChaosRDR2.exe
.\scripts\actualizar-mod.ps1       # compila mod\codigo y deja el .asi en mod\
.\scripts\empaquetar.ps1           # dist\ChaosRDR2-<versión>.zip + .sha256
```

La versión está solo en `Cargo.toml` (`[workspace.package]`). Subir una etiqueta `vX.Y.Z` corre
`.github/workflows/release.yml`, que deja la release en borrador. Firma opcional con los secretos
`CHAOS_PFX_BASE64` y `CHAOS_PFX_PASSWORD`.

| Carpeta | Contenido |
|---|---|
| `RDR2/` | Binario `ChaosRDR2`, `build.rs`, ícono y lista de efectos |
| `core/` | Motor de votaciones, conectores de las 4 plataformas e interfaz `egui` |
| `mod/` | El mod compilado, su configuración y licencias (ver `mod/ORIGEN.txt`) |
| `mod/codigo/` | El código C++ del mod, fork de [clixff/ChaosModRDR](https://github.com/clixff/ChaosModRDR) (GPL-3.0) |

Hay 75 tests unitarios que no usan red ni el juego (votos, rondas, metaefectos, ajustes, instalación del mod y
conectores con respuestas armadas a mano). La CI corre `clippy`, los tests y la compilación de release en cada
push a `main` y en cada pull request.

## Limitaciones

- **No está verificado con qué versiones de RDR2 y de Script Hook funciona** esta edición del mod.
  El mod original declaraba las versiones 1.0.1311.23 y 1.0.1436.28.
- Las conexiones con las plataformas no son APIs oficiales para este uso y pueden dejar de andar
  sin aviso. TikTok depende de un servicio de terceros, `api.eulerstream.com`, para firmar la
  conexión (tiene sus propios límites); YouTube lee la página del directo.
- Los votantes se distinguen por nombre visible: en YouTube, dos personas con el mismo nombre comparten el voto.
- Un mensaje con bits en Twitch cuenta como evento, no como voto.
- El mod no pide autenticación: cualquier programa de tu PC puede conectarse al puerto local y reemplazar a la
  app. Lo que sí rechaza son las páginas web.
- No hay mediciones de consumo ni de impacto en los FPS del juego.
- La interfaz, el bucle del motor y la conexión real con el juego no tienen tests.

## Datos y privacidad

- Ajustes en `%APPDATA%\Chaos RDR2\settings.json`.
- Registro en `%APPDATA%\Chaos RDR2\chaos.log` (hasta 1 MB, más uno anterior): guarda canales,
  eventos con nombre de usuario y errores. No guarda los mensajes del chat; de un evento de Kick que la app no reconoce anota solo el nombre.
- Se conecta a Kick, Twitch, YouTube y TikTok solo para los canales que cargues. TikTok pasa además
  por `api.eulerstream.com`, que recibe el identificador de la sala del directo.
- El aviso de versión nueva consulta la última release en GitHub al abrir, sin mandar datos tuyos.
  Se apaga en la pestaña Juego. No se actualiza sola.
- El juego y la app se comunican por `127.0.0.1`; el mod rechaza conexiones de páginas web.
- No tiene telemetría ni cuentas.

## Reportar un problema

Abrí un [issue](https://github.com/TizianoBertinetti/chaos-rdr2/issues) con la versión de la app, la
del juego y lo que diga `chaos.log` (revisalo antes: tiene nombres de usuario).

## Licencia

App: [MIT](LICENSE) © Tiziano Bertinetti. Mod: GPL-3.0, código en
[`mod/codigo/`](mod/codigo/). Resto en
[THIRD-PARTY.md](THIRD-PARTY.md).
