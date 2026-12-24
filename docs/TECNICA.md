# Chaos RDR2: documentación técnica

Versión descrita: 0.1.0. Para instalar y usar la app está el [README](../README.md);
acá está cómo funciona por dentro.

El código del mod (`ChaosMod.asi`) vive en este mismo repositorio, en `mod/codigo/`. El binario incluido en `mod/`
es la versión `1.3.1-hub` (commit `ef68731` en `mod/ORIGEN.txt`); en `mod/codigo/` ya están los cambios de la
`1.3.2-hub`, pendientes de recompilar.

## 1. Qué resuelve

Un streamer juega el modo historia de Red Dead Redemption 2 y su chat vota qué le pasa: cada ronda hay tres efectos,
la gente escribe `1`, `2` o `3`, y el ganador se aplica en el juego.

El sistema son dos programas:

- **La app** (`ChaosRDR2.exe`, Rust): lee el chat de Kick, Twitch, YouTube y TikTok, cuenta los votos, decide el
  efecto y muestra la ventana de control.
- **El mod** (`ChaosMod.asi`, C++): corre adentro del juego, ejecuta el efecto que le piden y dibuja la votación y la
  barra de tiempo.

Todas las reglas están en la app. Con la app conectada, el mod no sortea nada por su cuenta.

## 2. Mapa de componentes

```mermaid
flowchart LR
    subgraph NET["Internet"]
        KICK["Kick (HTTP + Pusher)"]
        TW["Twitch (IRC por WebSocket)"]
        YT["YouTube (página + polling)"]
        EU["Euler Stream (firma)"]
        TT["TikTok (WebSocket protobuf)"]
        GH["GitHub Releases"]
    end
    subgraph APP["ChaosRDR2.exe"]
        CON["Conectores<br/>kick, twitch, youtube, tiktok"]
        BUS["Bus (canal de tokio)"]
        RT["Service: hilo chaos-motor<br/>runtime.rs"]
        ENG["Chaos: motor<br/>engine.rs"]
        UI["Ventana egui<br/>ui.rs"]
        LINK["engine::link::connect"]
    end
    subgraph GAME["Proceso de RDR2"]
        ASI["ChaosMod.asi<br/>servidor WebSocket"]
        SH["Script Hook RDR2"]
    end
    DISK["%APPDATA%\Chaos RDR2<br/>settings.json, chaos.log"]

    KICK --> CON
    TW --> CON
    YT --> CON
    EU --> CON
    TT <--> CON
    GH -->|"update.rs"| RT
    CON --> BUS --> RT
    RT <--> ENG
    UI <-->|"Mutex + Command"| RT
    UI --> ENG
    RT <--> LINK
    LINK <-->|"ws://127.0.0.1:9149"| ASI
    ASI --> SH
    UI --> DISK
    RT --> DISK
```

El workspace de Cargo tiene dos paquetes: `RDR2/` es el binario y `core/`, todo lo demás. `RDR2/src/main.rs` solo arma
un `GameSpec` (juego, carpeta de ajustes, título, lista de efectos, ícono y repo) y llama a `chaos_core::run`.

Módulos de `core/src/`:

| Módulo | Responsabilidad |
|---|---|
| `engine.rs` | Máquina de estados de las rondas, sorteos, votos y eventos. Adentro, el módulo `link` maneja el WebSocket con el juego |
| `runtime.rs` | Hilo del motor: junta reloj, chat, juego y órdenes de la ventana en un solo bucle |
| `bus.rs`, `events.rs`, `alerts.rs` | Canal interno y tipos comunes a las cuatro plataformas |
| `kick.rs`, `kick_events.rs` | Chat de Kick y traducción de sus eventos |
| `twitch.rs` | Chat y avisos de Twitch |
| `youtube.rs` | Chat, Super Chats y membresías de YouTube |
| `tiktok.rs`, `tiktok_proto.rs` | Chat, regalos, follows y subs de TikTok, con sus mensajes protobuf |
| `mods.rs` | Revisar e instalar el mod en la carpeta del juego |
| `settings.rs`, `logfile.rs`, `update.rs` | Ajustes, registro y aviso de versión nueva |
| `ui.rs`, `theme.rs`, `tour.rs` | Ventana, colores, tipografías y visita guiada del primer arranque |

`core` también tiene código para GTA San Andreas (`Game::Sa`, `sa_panel`, `link::serve`, el tema oscuro). Este binario
no lo usa: `RDR2/src/main.rs` fija `Game::Rdr2`. Los comentarios del código dicen que el motor y los conectores se
copiaron de Streamer Hub.

## 3. Recorridos de punta a punta

### 3.1 De un mensaje del chat a un efecto en el juego

1. El conector recibe el mensaje y lo convierte en `ChatMessage` (`core/src/events.rs`). En Twitch, por ejemplo,
   `parse_line` separa los tags IRC y `translate` arma el mensaje (`core/src/twitch.rs`).
2. `Bus::chat` lo manda por un canal sin límite como `HubEvent::Chat` (`core/src/bus.rs`).
3. El bucle de `Service::start` (`core/src/runtime.rs`) lo guarda entre los últimos 80 mensajes para la ventana y
   llama a `Chaos::handle_chat`.
4. `handle_chat` (`core/src/engine.rs`) cuenta el voto si la fase es `voting`, la plataforma está habilitada y
   `parse_vote` reconoce el texto. Acepta `1`, `#2` u `opción 3`; `voto 1` no vale. La clave del votante es
   `plataforma:usuario` en minúsculas: un voto por persona y ronda, y vale el primero.
5. `Chaos::tick` corre cada 250 ms. Si hubo votos nuevos, manda `votes` al juego (salvo con votos ocultos); una vez por segundo descuenta el
   tiempo y manda `time`.
6. Al llegar a cero, `finish_vote` elige con `winners` y `fire_effect` deja un mensaje `effect` en la cola de salida.
7. Al final de esa vuelta, el bucle vacía la cola con `take_outgoing` y se la pasa a la tarea `link::connect`, que
   escribe en el WebSocket.
8. El mod encola el pedido (`mod/codigo/src/server.cpp`, `OnAppEffect`) y lo ejecuta desde el hilo del juego
   (`mod/codigo/src/app.cpp`, `ProcessAppEffects`). Si el efecto ya estaba activo, reinicia su tiempo.

Por defecto gana el más votado (`most`) y los empates se resuelven al azar. Con `proportional`, cada opción tiene
tantas chances como votos. Si nadie vota, sale una al azar.

### 3.2 Fases de una ronda

```mermaid
stateDiagram-v2
    [*] --> idle
    idle --> voting: Iniciar Chaos
    voting --> cooldown: fin del tiempo (3 s en una fase, interval en dos)
    cooldown --> voting: fin de la espera
    voting --> rapid_fire: canje, evento o botón
    rapid_fire --> cooldown: 15 s fijos de espera
    voting --> idle: Detener
    cooldown --> idle: Detener
    rapid_fire --> idle: Detener
```

- **Una fase** (por defecto): la votación dura `interval` (30 s), deja el ganador visible durante `RESULT_SECONDS`
  (3 s) en `cooldown` y después arranca la siguiente.
- **Dos fases** (`two_phase`): se vota durante `vote_window` (15 s) y se espera `interval`.
- **Fuego rápido**: un efecto cada medio segundo, de 5 s cada uno, durante `rapid_fire_seconds` (15 s). Deja afuera
  los efectos cuyo id contenga alguna de las palabras de `RDR2_RAPID_EXCLUDED` y `RDR2_RAPID_EXCLUDED_MORE`
  (apariciones, teletransportes, clima, cámara y otras).

Las opciones salen de `Chaos::pick`, un sorteo pesado sin repetición: común pesa 10, raro 3 y muy raro 1. En las rondas y en el triple caos se evitan
los efectos de las últimas `no_repeat_rounds` rondas (4) mientras queden suficientes; los efectos de eventos y el fuego
rápido no miran ese historial. Hacen falta al menos 3 efectos
habilitados para iniciar.

En el 15 % de las rondas (`meta_chance`) una de las tres opciones es un **metaefecto**. Cuatro cambian la votación
siguiente: votos ocultos, gana el menos votado, doble caos y votación relámpago (10 s). El quinto, triple caos, lanza
tres efectos en el momento. Una ronda que ya tiene una regla especial no ofrece otro metaefecto.

### 3.3 De un evento del stream a un efecto

1. El conector traduce el evento a `AlertInput` y `alerts::format` lo normaliza: tipo conocido, monto no negativo y
   textos recortados (`core/src/alerts.rs`).
2. `Chaos::handle_alert` busca la regla del tipo en `events.types`: una acción (`none`, `suave`, `random`, `heavy` o
   `rapid_fire`) y un mínimo. Los regalos de TikTok usan su propia clave (`tiktok_gift`), separada de las subs
   regaladas (`gift`).
3. Si pasa, entra en una cola de 10. Con la cola llena se descarta y queda anotado en el historial.
4. `run_events` saca de a uno, con `events.gap` segundos entre medio (8). El fuego rápido espera a que haya una
   votación abierta.

Los conectores evitan contar dos veces lo mismo: `GiftBombs` en `core/src/twitch.rs` anuncia una vez los regalos
masivos, y `KickEvents` en `core/src/kick_events.rs` ignora durante 15 s la sub de quien la recibió de regalo.

### 3.4 Instalación del mod

1. En la pestaña Juego se elige la carpeta. `check_rdr2` (`core/src/mods.rs`) mira si están `RDR2.exe`,
   `ScriptHookRDR2.dll`, `dinput8.dll` y `ChaosMod.asi`, compara el `.asi` byte a byte con el que trae la app y lee
   `ChaosMod/config.json`.
2. `Rdr2Check::problems` lo pasa a texto: falta Script Hook, el mod es otro, la configuración no tiene `"app": true` o
   los puertos no coinciden.
3. Con confirmación, `install_rdr2` lee los archivos nuevos, guarda en memoria lo anterior, respalda **todo** lo
   distinto que hubiera (`.original`, `.original-2`…) y recién entonces escribe. Si falla un respaldo no se pisó nada;
   si falla una escritura a la mitad, revierte lo ya escrito a como estaba.
4. Si la app usa un puerto distinto de 9149, lo escribe en el `config.json` que copia.

La copia solo aparece si `ChaosMod.asi` y `ChaosMod/config.json` están al lado del `.exe`, como en el zip. Al correr
desde `target\release` no están.

## 4. Datos y dónde se guardan

No hay base de datos. Rondas, votos y chat viven en memoria y se pierden al cerrar.

| Qué | Dónde | Detalle |
|---|---|---|
| Ajustes | `%APPDATA%\Chaos RDR2\settings.json` | Un solo JSON |
| Registro | `%APPDATA%\Chaos RDR2\chaos.log` | Al llegar a 1 MB pasa a `chaos.log.1` y empieza otro |
| Efectos | `RDR2/assets/chaos_effects_rdr2.json` | Compilado dentro del `.exe` |
| Configuración del mod | `ChaosMod/config.json`, en la carpeta del juego | Copia de `mod/ChaosMod/config.json` |

**Ajustes.** Los valores por defecto están en `default_settings` (`core/src/engine.rs`). `settings::merge` completa lo
que falte y descarta valores de otro tipo, así que un archivo de una versión vieja sigue sirviendo; no hay número de
versión ni migraciones. `settings::load` acepta UTF-8 con BOM; si el JSON está dañado, lo aparta en
`settings.json.roto` (`settings.json.roto-2`…), avisa en el historial y usa los valores por defecto. Se guarda
escribiendo un temporal y renombrándolo; si Windows no deja renombrar, se escribe directo.

Claves principales:

| Clave | Por defecto | Uso |
|---|---|---|
| `port` | 9149 | Puerto del mod. La ventana lo limita a 1025–65535 |
| `interval`, `vote_window`, `two_phase` | 30, 15, `false` | Tiempos de ronda |
| `severity_seconds` | 60, 45, 30, 20 | Duración para suave, normal, fuerte y extremo |
| `disabled_effects` | `null` | `null` = primera vez; después, lista de ids |
| `effect_overrides` | `{}` | Gravedad o frecuencia cambiadas a mano; solo lo que difiere |
| `vote_mode`, `no_repeat_rounds` | `most`, 4 | Reglas del sorteo |
| `meta_chance`, `meta_disabled` | 15, `[]` | Metaefectos |
| `events` | `enabled`, `gap` 8 | Acción y mínimo por tipo. Por defecto: follow nada; sub, resub y donación al azar; subs regaladas y regalos de TikTok (`tiktok_gift`) efecto heavy desde 5; bits al azar desde 100; raid fuego rápido desde 5 |
| `channels`, `platforms` | vacíos, todas en `true` | Canales y plataformas que cuentan |
| `rapid_fire_reward` | `Rapid Fire` | Título exacto del canje de Kick que lo dispara |
| `check_updates`, `game_dir`, `game_voting`, `tour_seen` | `true`, `""`, `true`, `false` | Aviso de versión, carpeta del juego, votación en pantalla y si ya se vio la visita guiada |

`mod_config_path` y `vote_source` también se guardan, pero solo los usa GTA San Andreas.

**Efectos.** Son 195, con `id`, `name`, `name_en`, `category`, `severity`, `rarity`, `instant` y `enabled`. Hay 118
instantáneos y 77 con duración. Los ids coinciden uno a uno con los de `mod/ChaosMod/config.json`. Según
`mod/codigo/PROTOCOL.md`, las dos listas se regeneran con `tools/extract_effects.py` y `tools/effects_es.py` en
`mod/codigo/`.

Para agregar un efecto hay que programarlo en `mod/codigo/`, regenerar las listas, recompilar el mod y actualizar el
JSON de la app. Si solo se agrega a la app, el mod muestra el nombre y no hace nada; al conectarse, el historial avisa
qué efectos le faltan.

## 5. Protocolos y contratos

### 5.1 App y mod

WebSocket en `ws://127.0.0.1:9149`. **El mod es el servidor y la app el cliente.** Los mensajes son texto JSON con la
forma `{"type": "...", "data": {...}}`. La referencia es `mod/codigo/PROTOCOL.md`.

| Dirección | `type` | `data` |
|---|---|---|
| App → mod | `votes` | `effects` (3 textos), `effectIDs`, `votes` (-1 = oculto), `pickedChoice` |
| App → mod | `time` | `remaining`, `cooldown` (segundos), `mode`, `rapidFire` |
| App → mod | `effect` | `effectID`, `displayName`, `duration` (ms), `subtext` |
| App → mod | `viewer_name` | `name` |
| App → mod | `idle` | Sin `data`: dejar de dibujar |
| Mod → app | `hello` | `version`, `protocol` (1), `enabled`, `effects` |
| Mod → app | `status` | `enabled` (cambió con F7) |
| Mod → app | `request_viewer_name` | Sin `data`: pide un nombre para un personaje |

Detalles que importan al tocarlo:

- `pickedChoice` es `-1` durante la votación y después una **máscara de bits**: `1`, `2` y `4` son las opciones una,
  dos y tres; con doble caos se suman.
- Nombres vacíos en `effects` significan «no dibujes la votación». Así funciona la opción de ocultarla.
- Un `effectID` que el mod no conoce se muestra en la lista sin ejecutar nada. Los metaefectos lo usan a propósito con
  `effect__generic_empty`.
- La app acepta también un mensaje `rapid_fire`, pero el protocolo del mod no lo define.
- El mod acepta un cliente a la vez: si llega otro, cierra el anterior.
- La app compara `protocol` con `MOD_PROTOCOL` (`1`) en `on_hello`: si no coincide, avisa en el historial que el mod
  puede no andar bien.

### 5.2 Plataformas

Ninguna pide iniciar sesión.

| Plataforma | Cómo se conecta | Reintentos | Eventos que traduce |
|---|---|---|---|
| Kick | `GET kick.com/api/v1/channels/<canal>` da los ids; se pide la clave vigente de Pusher (si falla, usa una fija) y se abre `wss://ws-<cluster>.pusher.com` | 5 s, se duplica hasta 60 s. Un 404 corta: el canal no existe | sub, resub, regalos, raid, follow, KICKs (como donación) y canjes |
| Twitch | `wss://irc-ws.chat.twitch.tv` con usuario anónimo `justinfan<n>` | 5 s, hasta 60 s. A los 6 min sin tráfico se da por muerta | sub, resub, regalos, raid y bits |
| YouTube | Lee la página `/live` del canal y consulta `youtubei/v1/live_chat/get_live_chat` cada 1,5 s | 30 s, hasta 5 min. Cinco fallas seguidas cortan | Super Chat y Super Sticker (donación) y miembro nuevo (sub) |
| TikTok | Busca la sala en `tiktok.com`, pide la conexión firmada a `api.eulerstream.com` y abre un WebSocket protobuf con latido cada 10 s | 30 s, hasta 5 min | regalos, follow y sub |

El canje que dispara el fuego rápido solo puede venir de Kick: es el único conector que marca mensajes como `reward`.

### 5.3 Otros

- **GitHub**: `GET api.github.com/repos/TizianoBertinetti/chaos-rdr2/releases/latest` al abrir, si el aviso está
  prendido. Solo muestra un enlace; no descarga nada (`core/src/update.rs`).
- La app **no abre ningún puerto** en esta edición.

## 6. Concurrencia

- **Hilo principal**: egui. Lee y modifica el motor tomando su `Mutex`.
- **Hilo `chaos-motor`**: un runtime de tokio con dos workers y un único `tokio::select!`. Está separado para que el
  Chaos siga andando con la ventana minimizada.
- **Tareas de tokio**: una por plataforma, una para el juego y una para el aviso de versión.

Hay dos objetos compartidos: `Arc<Mutex<Chaos>>` (motor y ajustes) y `Arc<Mutex<Shared>>` (historial, chat y estados).
El resto son canales.

El motor **no hace red**. Deja mensajes, registros y órdenes de conexión en colas, y el bucle las vacía con
`take_outgoing`, `take_logs` y `take_link` después de cada evento. Por eso se puede probar sin red ni reloj: los tests
llaman a `tick` a mano.

Reglas para no romperlo:

- Si se necesitan los dos locks, primero el del motor y después `Shared`. Así lo hace `effects_tab`; el orden inverso
  puede trabar la app.
- No sostener un `Mutex` a través de un `.await`.
- Al cambiar el motor desde la ventana, mandar `Command::Sync`. Sin eso, lo pendiente sale recién en el próximo tick
  (250 ms como mucho).
- Soltar el canal de salida cierra la conexión con el juego. El bucle manda primero lo pendiente para que el `idle` de
  «Detener» llegue antes del cierre.

«Guardar y conectar» aborta las cuatro tareas de plataforma y las crea de nuevo, aunque haya cambiado un solo canal.

## 7. Manejo de errores

- **Juego cerrado**: `link::connect` reintenta cada 2 s con un tiempo máximo de 5 s por intento (`CONNECT`). Al
  conectarse en medio de una votación reenvía opciones y tiempo. Sin conexión, el motor sigue contando y los mensajes se
  descartan, no se acumulan.
- **Plataforma caída**: reintenta sola y muestra el motivo junto al canal, recortado a 160 caracteres. No afecta a las
  demás.
- **JSON inesperado del juego o de una plataforma**: se ignora.
- **Panics**: `logfile::init` los anota en `chaos.log`, porque la versión final no tiene consola. Un lock envenenado
  por un panic se recupera y se sigue usando.
- **Registro sin permiso de escritura**: la app sigue igual.

## 8. Seguridad y privacidad

- El mod escucha solo en `127.0.0.1` y contesta 403 si el saludo trae la cabecera `Origin`: los navegadores la mandan
  siempre, así que una página web no puede controlar el juego (`mod/codigo/src/origin.h`). **No hay autenticación**:
  cualquier programa local puede conectarse y reemplazar a la app.
- El mod borra `~`, `<` y `>` de los textos de efectos y opciones, porque el juego los interpreta como formato
  (`mod/codigo/src/server.cpp`, `SanitizeText`). En `mod/codigo/` (`1.3.2-hub`) también se limpia `viewer_name`, pero el
  `.asi` incluido (`1.3.1-hub`) todavía no tiene esa compilación.
- El enlace de descarga se arma con el nombre fijo del repo y no con lo que responda GitHub.
- La app no guarda contraseñas ni tokens, y no hay telemetría en el código.
- `chaos.log` guarda canales, opciones de cada ronda, eventos con nombre de usuario y errores. No registra los
  mensajes del chat; de un evento de Kick **no reconocido** guarda solo el nombre del evento (`format_unknown` en
  `core/src/kick_events.rs`). Conviene revisarlo antes de compartirlo por los nombres de usuario y canales.
- `api.eulerstream.com` recibe el id de la sala de TikTok y, como cualquier servidor, la IP de quien se conecta.
- El `.exe` se empaqueta sin rutas de la PC donde se compiló: `scripts/empaquetar.ps1` las recorta y después las busca
  en el binario; si encuentra una, falla.

## 9. Decisiones técnicas

| Decisión | Alternativa | Qué se gana | Qué cuesta |
|---|---|---|---|
| Reglas en la app, mod como ejecutor | Votar adentro del mod, como en el original | Un motor probado sin el juego y las cuatro plataformas en un solo lugar | Sin la app, no hay votos del chat |
| Fork del mod con WebSocket | Usar el mod original de clixff | La app elige los efectos | Hay que mantener el fork y publicar su código (GPL-3.0). El original no sirve con la app |
| App y mod en archivos separados | Un solo binario | La app puede ser MIT y el mod GPL-3.0 | Dos piezas que tienen que coincidir; por eso `check_rdr2` las compara |
| Leer el chat público sin cuentas | APIs oficiales con inicio de sesión | Alcanza con escribir el canal, sin guardar tokens | Son interfaces que pueden cambiar sin aviso, y solo llegan los eventos visibles en público |
| Firma de TikTok con Euler Stream | No hay otra en el código | Permite abrir el chat de TikTok | Depende de un tercero con límites propios (la app contempla las respuestas 429 y 402) |
| `core` copiado de Streamer Hub | Una biblioteca compartida | Este repo compila solo | Los arreglos hay que portarlos a mano y queda código que acá no se usa |
| Runtime de C enlazado estático (`.cargo/config.toml`) | Pedir el Redistributable de VC++ | El usuario no instala nada más | No medido |
| Script Hook RDR2 afuera del zip | Incluirlo | No se redistribuye software ajeno | Un paso manual en la instalación |

## 10. Rendimiento

No hay mediciones de CPU, memoria, latencia ni impacto en los FPS del juego. Lo único medido son tamaños, sobre el
paquete armado el 22/12/2026: 21.069.824 bytes el `.exe`, 1.071.616 el `ChaosMod.asi` y 9.614.558 el zip.

Límites que fija el código:

- La votación se reenvía al juego como mucho 4 veces por segundo, por más votos que lleguen.
- La ventana guarda 80 mensajes de chat y 300 líneas de historial; el motor, 60 nombres.
- Los canales internos no tienen tope: con un chat que supere lo que procesa el bucle crecería la memoria. No se probó
  con qué volumen pasa.

El perfil de release usa LTO completo, una sola unidad de compilación y sin símbolos.

## 11. Pruebas

Hay 75 tests unitarios dentro de los módulos de `core/src/`. No usan internet ni el juego (salvo uno en
`engine::link_tests` que abre un puerto local en `127.0.0.1` para probar el timeout de `link::connect`).

| Módulo | Tests | Qué cubren |
|---|---|---|
| `engine.rs` | 15 | Lectura de votos, ronda completa, ganador visible, puerto válido, metaefectos, eventos, regalos de TikTok, fuego rápido, protocolo del mod y reintento de `link::connect` |
| `tiktok.rs` | 11 | Sala, URL firmada, frames, gzip, chat, regalos, follows y subs |
| `kick_events.rs`, `kick.rs` | 13 | Traducción de eventos, chat, respuestas y canjes |
| `twitch.rs` | 8 | IRC, insignias, bits, subs y regalos masivos |
| `youtube.rs` | 7 | Página del directo, mensajes, Super Chats y montos |
| `mods.rs` | 6 | Revisión, copia, respaldos y reversión si falla a la mitad en carpetas temporales |
| `tour.rs` | 4 | Avance de pasos, pestañas señaladas y ubicación de la tarjeta |
| `events.rs`, `alerts.rs`, `settings.rs`, `logfile.rs`, `update.rs` | 11 | Limpieza de canales, normalización, mezcla y respaldo de ajustes rotos, rotación y versiones |

Qué **no** cubren:

- La ventana (`ui.rs`), el bucle de `runtime.rs` y la conexión completa con el mod real.
- Parte de lo propio de RDR2 en el motor: casi todos los tests lo crean con `Game::Sa` (solo la comprobación de
  `hello` usa `Game::Rdr2`), así que `idle` y las exclusiones del fuego rápido de RDR2 quedan afuera.
- Las plataformas reales: se prueban respuestas armadas a mano. Si una cambia, los tests siguen en verde.
- El mod en la CI. `mod/codigo/` tiene dos pruebas C++ aparte: `mod/codigo/tools/test_origin.cpp` (rechazo de
  `Origin`) y `mod/codigo/tools/test_server.cpp` (servidor WebSocket, limpieza de `viewer_name`, recarga de partida,
  cierre bajo carga y lectura de `config.json`).

La CI (`.github/workflows/ci.yml`) corre en `windows-2022`, en cada push a `main` y en cada pull request: clippy con
las advertencias como errores, tests y compilación de release.

## 12. Compilar, empaquetar y publicar

Hace falta Windows, Rust estable y las Build Tools de Visual Studio con el SDK de Windows.

```powershell
cargo test --workspace
cargo run -p chaos_rdr2            # versión de desarrollo, con consola
cargo build --release              # target\release\ChaosRDR2.exe
```

**El mod.** `scripts/actualizar-mod.ps1` compila `mod\codigo` con MSBuild y deja en `mod/` el `.asi`, su configuración y
las licencias. También escribe `mod/ORIGEN.txt` con el commit, el SHA-256 y si `mod\codigo` estaba limpio y pusheado.
Antes hace falta inicializar los submódulos (`git submodule update --init`) y tener el SDK de Script Hook RDR2 en
`mod\_sdk\rdr2_sdk`, como explican `scripts/actualizar-mod.ps1` y `mod/codigo/PROTOCOL.md`.

**El paquete.** `scripts/empaquetar.ps1`, con Windows PowerShell 5.1:

1. Comprueba que `CHANGELOG.md` tenga la versión y que el hash de `ChaosMod.asi` coincida con `mod/ORIGEN.txt`.
2. Corre los tests y compila con las rutas recortadas.
3. Arma `dist\ChaosRDR2-<versión>`, con las licencias de las dependencias que junta `scripts/avisos.ps1`.
4. Firma si existe `CHAOS_PFX`; si no, avisa que va sin firmar.
5. Genera el zip y su `.sha256`.

**La release:**

1. Cambiar la versión en `Cargo.toml` (`[workspace.package]`, único lugar) y sumar la entrada a `CHANGELOG.md`.
2. Subir la etiqueta `vX.Y.Z`. `.github/workflows/release.yml` corre el script con `-Publicacion -Etiqueta`: falla si
   la etiqueta no coincide con la versión o si el mod no salió de un commit limpio.
3. Revisar y publicar a mano la release, que queda en **borrador**.

La 0.1.0 todavía figura «sin publicar» en `CHANGELOG.md`.

## 13. Limitaciones y deuda conocida

De funcionamiento:

- No está verificado con qué versiones de RDR2 y de Script Hook anda esta edición del mod.
- El `ChaosMod.asi` incluido en `mod/` es `1.3.1-hub`; los cambios de `1.3.2-hub` en `mod/codigo/` todavía requieren
  recompilar el `.asi`.
- Los votantes se distinguen por nombre visible. En YouTube, dos personas con el mismo nombre comparten el voto.
- Un mensaje con bits en Twitch cuenta como evento, no como voto.
- El mínimo de donación no convierte monedas (KICKs y Super Chats en distintas divisas comparten el mismo umbral).
- El paquete sale sin firma digital mientras no haya certificado.

De código:

- `core` arrastra partes sin uso en este binario: lo de GTA San Andreas y `Service::act` en `core/src/runtime.rs`.
- Las fases, gravedades y acciones son textos sueltos, no enums: un error de tipeo no lo marca el compilador.
- Los ajustes son un `serde_json::Value` y no una estructura.

## 14. Mapa del repo

| Ruta | Contenido |
|---|---|
| `Cargo.toml`, `.cargo/config.toml` | Workspace, versión, perfil de release y runtime estático |
| `RDR2/` | Punto de entrada, datos del `.exe` (`RDR2/build.rs`, `RDR2/app.rc`), íconos y lista de efectos |
| `core/` | Motor, conectores, ventana e instalación (sección 2); tipografías en `core/assets/fonts/` |
| `mod/` | Mod compilado, configuración, licencias y `mod/ORIGEN.txt` |
| `mod/codigo/` | Código C++ del mod, fork de `clixff/ChaosModRDR` (GPL-3.0) |
| `scripts/` | Actualizar el mod, juntar licencias y empaquetar |
| `.github/workflows/` | CI y release |
| `docs/capturas/` | Imagen del README |
| `LEEME.txt`, `THIRD-PARTY.md`, `CHANGELOG.md` | Instrucciones del zip, avisos de terceros y cambios |

Por dónde empezar según lo que quieras cambiar:

| Quiero… | Mirar |
|---|---|
| Cambiar reglas de votación o tiempos | `tick`, `start_round` y `winners` en `core/src/engine.rs` |
| Agregar un ajuste | `default_settings` en `core/src/engine.rs` y la pestaña en `core/src/ui.rs` |
| Arreglar una plataforma | Su módulo en `core/src/`; los tests traen ejemplos de mensajes |
| Sumar un mensaje con el juego | `on_game_message` o `send` en `core/src/engine.rs`, y en `mod/codigo/` `src/server.cpp` y `PROTOCOL.md` |
| Cambiar colores o letras | `core/src/theme.rs` |
