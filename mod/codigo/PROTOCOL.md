# Protocolo con Streamer Hub

Fork de [ChaosModRDR](https://github.com/clixff/ChaosModRDR) (GPL-3.0) para que
Streamer Hub elija los efectos con los votos del chat de todas las plataformas.

El mod abre un servidor WebSocket en `ws://127.0.0.1:<port>` (`port` en
`ChaosMod/config.json`, 9149 por defecto) y la app se conecta como cliente.
Un solo cliente a la vez: si se conecta otro, la conexión vieja se cierra.
Todos los mensajes son JSON `{"type": "...", "data": {...}}`.

El saludo (handshake) no puede traer la cabecera `Origin`: los navegadores la mandan siempre y las
apps de escritorio no, así que con `Origin` el mod contesta 403 y no toca la conexión que ya tenía.

Los mensajes `time`, `votes` y `effect` son los mismos que usa
TrilogyChaosMod (GTA SA): el motor de la app es el mismo para los dos juegos.

## Modos

- **Con la app** (desde que se conecta un cliente): el mod se prende solo, no
  sortea efectos ni metaefectos por su cuenta y dibuja la barra de tiempo y la
  votación que le manda la app. Si la app se desconecta, el mod queda en pausa
  esperándola. Apretando F7 dos veces vuelve al modo solo.
- **Solo** (nunca se conectó la app): igual que el mod original, sin Twitch.

## De la app al mod

| type | data | Qué hace |
| --- | --- | --- |
| `time` | `remaining` (s), `cooldown` (s), `mode`, `rapidFire` (bool) | Barra de tiempo de arriba (dorada en fuego rápido) |
| `votes` | `effects` (nombres), `votes` (−1 = oculto), `pickedChoice` (−1 o máscara de ganadores) | Votación arriba a la izquierda. Nombres vacíos = no dibujarla |
| `effect` | `effectID`, `displayName`, `duration` (ms), `subtext` | Lanza el efecto. Si ya está activo, reinicia su tiempo. Un id que el mod no conoce solo se muestra en la lista (metaefectos de la app) |
| `viewer_name` | `name` | Respuesta a `request_viewer_name` |
| `idle` | — | La app detuvo el Chaos: deja de dibujar barra y votación |

## Del mod a la app

| type | data | Cuándo |
| --- | --- | --- |
| `hello` | `version`, `protocol` (1), `enabled`, `effects` (`id`, `name`, `timed`, `duration`) | Al conectarse la app |
| `status` | `enabled` | Al prender o apagar el mod (F7) |
| `request_viewer_name` | — | Salió "Aparece alguien del chat" |

## config.json

Además de las claves del original (`interval`, `votingDuration`, `metaInterval`,
`controls`, `effects`, `meta`):

- `app` (true): abrir el servidor para Streamer Hub.
- `port` (9149).
- `drawTimer` / `drawVotes` (true): dibujar la barra y la votación de la app.

La clave `twitch` y el programa `ChaosModRDRTwitch.exe` ya no se usan.

## Compilar

Visual Studio Build Tools 2022 (v143, C++20) y el SDK de Script Hook RDR2 en
`../_sdk/rdr2_sdk` (de https://www.dev-c.com/rdr2/scripthookrdr2/):

```
git submodule update --init
MSBuild ChaosMod.vcxproj /p:Configuration=Release /p:Platform=x64
tools\test_origin.cmd
```

Sale `bin/Release/ChaosMod.asi`. Para Streamer Hub se copia, junto con
`dist/ChaosMod/config.json`, a `streamer_hub/assets/mods/rdr2`.

La lista de efectos de la app y el `config.json` se regeneran con
`tools/extract_effects.py` (lee el código) y `tools/effects_es.py` (nombres en
español, categoría y gravedad).
