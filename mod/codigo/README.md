<p align="center">
   <img src="https://i.imgur.com/uXrlAQW.png" alt="Chaos Mod RDR">
</p>

# Chaos Mod RDR (edición para ChaosRDR2 y Streamer Hub)

Mod de **Red Dead Redemption 2** que aplica efectos de caos elegidos por el chat de Kick, Twitch,
YouTube y TikTok. *Modified GPL-3.0 version of clixff/ChaosModRDR, documented in Spanish.*

> **Versión modificada** de [clixff/ChaosModRDR](https://github.com/clixff/ChaosModRDR), bajo GPL-3.0
> como el original. No es la versión de clixff: no abras pedidos de ayuda sobre esta edición en su repo.
>
> Cambios de Tiziano Bertinetti (rama `streamer-hub`):
> - noviembre de 2026: el mod lo controla una app local por WebSocket en lugar de la integración con
>   Twitch (protocolo en [`PROTOCOL.md`](PROTOCOL.md)); efectos nuevos de jugador, peatones y varios,
>   opciones de configuración nuevas y scripts en `tools/`;
> - diciembre de 2026 (1.3.1-hub): el WebSocket rechaza las conexiones de páginas web (cabecera
>   `Origin`) y el runtime de C++ va enlazado adentro del `.asi`;
> - diciembre de 2026 (1.3.2-hub): el hilo del WebSocket ya no llama funciones del juego y el servidor
>   sobrevive a cargar una partida y se cierra sin cortes; la configuración con valores de tipo
>   equivocado no cierra el juego; `config.json` se busca junto al `.asi`; el nombre del espectador
>   se limpia de códigos de formato; el aviso en pantalla dice «Chaos Mod»; si el puerto está ocupado
>   el mod lo avisa en pantalla; con F7 dos veces también se aplican `port` y `app`.

```mermaid
flowchart LR
    SH["Streamer Hub / ChaosRDR2.exe"] <-->|"WebSocket local :9149"| MOD["ChaosMod.asi (Script Hook RDR2)"]
    MOD -->|"Aplica efectos y votación"| RDR["Red Dead Redemption 2"]
```

## Solo modo historia

No lo uses en Red Dead Online. Antes de entrar al multijugador sacá `dinput8.dll` de la carpeta del
juego. Usá una partida aparte: hay efectos que sacan armas, plata u honor.

## Instalación

No bajes el mod desde las releases del original: esa versión no abre la conexión con la app.

1. Bajá [Script Hook RDR2](http://www.dev-c.com/rdr2/scripthookrdr2/) del sitio oficial y copiá
   `ScriptHookRDR2.dll` y `dinput8.dll` a la carpeta del juego (donde está `RDR2.exe`).
2. Conseguí esta edición del mod:
   - con **ChaosRDR2**, el zip de [sus releases](https://github.com/TizianoBertinetti/chaos-rdr2/releases)
     ya trae el mod, y la pestaña Juego lo copia por vos;
   - **[Streamer Hub](https://github.com/TizianoBertinetti/streamer-hub)** todavía instala desde la
     app la versión anterior (1.3.0-hub), **sin** el rechazo de conexiones web de la sección
     Seguridad. Para tener esta, usá el `.asi` de ChaosRDR2 o compilalo.
3. A mano: copiá `ChaosMod.asi` y la carpeta `ChaosMod/` a la carpeta del juego.

La compatibilidad con la versión actual del juego no está verificada. El original declara haber sido
probado en las versiones 1.0.1311.23 y 1.0.1436.28.

## Uso

Con la app conectada el mod se prende solo y obedece sus votaciones. Sin la app funciona como el
original sin Twitch: un efecto al azar cada cierto tiempo.

| Tecla | Qué hace |
|---|---|
| F7 | Prende o apaga el mod (dos veces: vuelve a leer la configuración; si la app ya no está conectada, sale del modo con app) |
| F8 | Activa o desactiva los efectos |
| F10 | Menú para probar cualquier efecto (flechas y Enter) |
| F12 | Mata al personaje, útil si el juego quedó trabado |

Si el juego tiene demasiados personajes (el límite es 150), apagá el mod con F7 o alejate de la ciudad.

## Configuración

`ChaosMod/config.json`: `interval`, `votingDuration`, `metaInterval`, estado, duración, probabilidad y
nombre de cada efecto, y para la app `app`, `port`, `drawTimer` y `drawVotes`
(ver [`PROTOCOL.md`](PROTOCOL.md)). Después de cambiarlo apretá F7 dos veces.

## Seguridad

El mod escucha solo en `127.0.0.1` y rechaza cualquier conexión con cabecera `Origin`, así que una
página abierta en el navegador no puede lanzar efectos. Cualquier programa que ya esté corriendo en tu
PC sí puede conectarse.

## Compilar

Visual Studio Build Tools 2022 (v143) y el SDK de Script Hook RDR2 en `../_sdk/rdr2_sdk`
(se baja de dev-c.com; no se redistribuye):

```
git submodule update --init
MSBuild ChaosMod.vcxproj /p:Configuration=Release /p:Platform=x64
tools\test_origin.cmd
```

## Problemas y sugerencias

[Issues de este fork](https://github.com/TizianoBertinetti/ChaosModRDR/issues).

## Licencia y créditos

GPL-3.0 ([`LICENSE`](LICENSE)). Mod original de [clixff](https://github.com/clixff/ChaosModRDR).
Usa [Asio](https://github.com/chriskohlhoff/asio) (Boost 1.0),
[WebSocket++](https://github.com/zaphoyd/websocketpp) (BSD de 3 cláusulas) y
[RapidJSON](https://github.com/Tencent/rapidjson) (MIT). Script Hook RDR2 es de Alexander Blade.
No está afiliado a Rockstar Games ni a Take-Two.
