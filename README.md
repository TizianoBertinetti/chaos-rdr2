<img src="RDR2/assets/icon.png" alt="" width="72">

# Chaos RDR2

![Windows](https://img.shields.io/badge/Windows-10%2F11-0078D6?logo=windows&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-egui-B7410E?logo=rust&logoColor=white)
![Licencia: MIT y GPL-3.0](https://img.shields.io/badge/licencia-MIT%20%2B%20GPL--3.0-blue)

**El chat de Kick, Twitch, YouTube y TikTok vota qué le pasa a quien juega Red Dead Redemption 2.** La gente escribe `1`, `2` o `3`, y el efecto ganador se aplica en la partida.

[Versiones](https://github.com/TizianoBertinetti/chaos-rdr2/releases) · [Documentación técnica](docs/TECNICA.md) · [Cambios](CHANGELOG.md) · [Reportar un problema](https://github.com/TizianoBertinetti/chaos-rdr2/issues)

![Ventana principal de Chaos RDR2](docs/capturas/app.png)

> [!WARNING]
> Es una **beta** (0.1.0) y es **solo para el modo historia**. No lo uses en Red Dead Online: antes de entrar, sacá `dinput8.dll` de la carpeta del juego. Usá una partida aparte, porque hay efectos que sacan armas, plata u honor.

## Por qué existe

En un directo el chat mira. Acá juega: decide qué te pasa en medio de una misión, y vos tenés que arreglártelas. Y si transmitís en más de un lado, votan todos juntos, porque lee las cuatro plataformas a la vez.

## Qué hace

- **El chat vota entre tres efectos** en cada ronda, con un voto por persona. Alcanza con escribir tu canal: no pide iniciar sesión.
- **195 efectos.** Apagás los que no querés y decidís qué tan graves son y qué tan seguido salen.
- **Gana el más votado, o lo sorteás** dándole más chances al que tiene más votos, para que nunca esté todo dicho.
- **Rondas que cambian las reglas,** para que no se vuelva previsible: votos ocultos, gana el menos votado, doble o triple caos.
- **Follows, subs, regalos, bits, donaciones y raids** disparan un efecto, o una ráfaga de uno cada medio segundo.

Son dos programas: la app cuenta los votos y un mod aplica los efectos en el juego. El mod es una edición propia de [ChaosModRDR](https://github.com/clixff/ChaosModRDR), de clixff; el original no se conecta con la app.

## Instalar

Necesitás Windows 10 u 11 de 64 bits, Red Dead Redemption 2 para PC y [Script Hook RDR2](http://www.dev-c.com/rdr2/scripthookrdr2/), que no viene incluido.

**Todavía no hay una versión publicada.** Cuando salga va a estar en [Releases](https://github.com/TizianoBertinetti/chaos-rdr2/releases); hasta entonces hay que [compilarla](#compilar).

1. Bajá `ChaosRDR2-<versión>.zip` y extraelo entero. Para comprobar que es el original, abrí PowerShell en esa carpeta, escribí `Get-FileHash .\ChaosRDR2-<versión>.zip` y compará el resultado con el archivo `.sha256`.
2. Del zip de Script Hook, copiá `ScriptHookRDR2.dll` y `dinput8.dll` a la carpeta del juego (donde está `RDR2.exe`). Algún antivirus puede desconfiar de estos archivos.
3. Abrí `ChaosRDR2.exe`. Windows puede mostrar «Windows protegió su PC» porque el programa todavía no tiene firma digital. Si lo bajaste de acá, tocá **Más información → Ejecutar de todas formas**.
4. La visita guiada te muestra cómo copiar el mod al juego, cargar tus canales e iniciar la votación.

<details>
<summary><b>Si algo no anda</b></summary>

| Qué pasa | Qué revisar |
|---|---|
| Queda en «Esperando al juego» | Cargá una partida del modo historia. La pestaña Juego dice qué falta |
| El mod no carga | Script Hook tiene que ser compatible con tu versión del juego: después de una actualización puede tardar en salir la nueva |
| «Mod apagado (F7)» | Apretá F7 en el juego |
| El juego quedó trabado | F12 mata al personaje |
| No copia el mod | Cerrá el juego. Si está en `Archivos de programa`, copialo a mano |

Para reportar un problema, adjuntá `%APPDATA%\Chaos RDR2\chaos.log` y la versión del juego. Revisalo antes: tiene nombres de usuarios.

</details>

<details>
<summary><b>Desinstalar</b></summary>

Con el juego y la app cerrados, en la carpeta del juego:

1. Si querés recuperar un mod anterior, copiá afuera los archivos terminados en `.original`. Uno está **adentro** de `ChaosMod/`. Si hay varios numerados, el que no tiene número es el más viejo.
2. Borrá `ChaosMod.asi` y la carpeta `ChaosMod/`.
3. Para volver al anterior, devolvé cada `.original` a su lugar y sacale esa terminación.
4. Si no usás otros mods, borrá `dinput8.dll` y `ScriptHookRDR2.dll`.

Los ajustes de la app están en `%APPDATA%\Chaos RDR2`.

</details>

## Límites conocidos

- **No está verificado con qué versiones del juego y de Script Hook funciona.** El mod original declaraba la 1.0.1311.23 y la 1.0.1436.28.
- No usa APIs oficiales: si una plataforma cambia, ese chat puede dejar de leerse.
- En YouTube, dos personas con el mismo nombre comparten el voto.
- El impacto en los FPS del juego no está medido.

## Cómo funciona

```mermaid
flowchart LR
    CHAT["Chat público de las 4 plataformas"] --> APP["App en Rust: votos y rondas"]
    APP <-->|"WebSocket local"| MOD["Mod en C++: aplica y dibuja"]
    MOD -->|"Script Hook RDR2"| GAME["Red Dead Redemption 2"]
```

- **Las reglas viven en la app y el mod solo ejecuta.** Así las votaciones se prueban sin abrir el juego. A cambio, sin la app no hay votos.
- **Chat público, sin cuentas.** Alcanza con escribir el canal y no se guardan claves. A cambio, solo llegan los eventos que se ven en público.
- **Solo escucha en tu PC y rechaza páginas web.** A cambio, no hay clave: otro programa de la misma PC podría hacerse pasar por la app.

El protocolo, el armado del paquete y el resto de las decisiones están en la [documentación técnica](docs/TECNICA.md).

## Compilar

Con [Rust](https://rustup.rs) estable y las Build Tools de Visual Studio, desde Windows PowerShell:

```powershell
cargo build --release
cargo test --workspace             # 75 pruebas
.\scripts\empaquetar.ps1           # arma el zip con el mod ya compilado
```

El código del mod está en [`mod/codigo/`](mod/codigo/). Las pruebas no cubren la ventana ni la conexión real con el juego.

## Privacidad y licencia

Sin cuentas ni telemetría. La app se conecta a las plataformas de los canales que cargues, a `api.eulerstream.com` para leer TikTok y a GitHub para avisar si hay una versión nueva (se apaga en la pestaña Juego).

La app es [MIT](LICENSE) © Tiziano Bertinetti y el mod es GPL-3.0, basado en el trabajo de clixff. El detalle está en [THIRD-PARTY.md](THIRD-PARTY.md). Sin relación con Rockstar Games, Take-Two ni las plataformas.
