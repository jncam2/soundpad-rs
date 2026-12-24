# SoundPad RS

Estación de audio broadcast **100% Rust nativo** enfocada en botonera **SoundPad**, **Editor de Onda estéreo**, **Sound Properties avanzados** y **Doble Playlist simultánea**, diseñada para máxima velocidad y baja latencia en vivo.

## Características Principales (v0.1.0)

* **Botonera SoundPad Moderna:** grilla configurable (`4×4`, `5×4`, `4×3`), páginas dinámicas (`Page A..D` + páginas ilimitadas), vúmetros estéreo L/R en vivo, `Edit Mode`, `Copy / Move / Delete`, `BIG DISPLAY` y candado **`Live Lock`** para uso en vivo.
* **Motor de Audio Multi-Salida (WASAPI):** salidas simultáneas independientes (**Main / Aire**, **Monitor / Cue**, **Aux 1**, **Aux 2**) y selección de **salida de audio y par de canales (Ch 1–8) independiente por cada track**.
* **Entrada de Audio y Grabación Rápida:** monitoreo (*passthrough*) y grabación directa a WAV hacia un pad.
* **Editor de Onda Interactivo:** visualización estéreo con zoom, puntos arrastrables `Start Point` / `End Point`, lectura `MAX dB` / `AVR dB`, `Normalize (-0.5 dB)`, `Main Gain`, `Pitch` (`×`, semitonos y ajuste por duración), `Fade In/Out`, `Attack/Release` y transporte local en Monitor.
* **Sound Properties:** `SOLO MODE`, `SOLO SAFE`, `TIMELINE PLAY / STOP`, ganancias `Channel 1–8`, `MIDI Implementation` (`Omni / Canal 1..16`, `MIDI Learn`, `NEED TO BE ARMED`) y ruteo por track.
* **Doble Playlist Simultánea:** Playlist 1 y 2 en vista completa y dock inferior permanente + `Stop All Pads` y `Stop All Playlists`.
* **Proyectos Ilimitados (Modo Híbrido) y Carpetas Alojadas:** explorador lateral de carpetas con búsqueda, pre-escucha en Cue, drag & drop y exportación de **proyectos portables**.
* **Atajos Globales:** disparo de pads y `Stop All` incluso con la aplicación en segundo plano.

## Descarga (Windows)

Visita la sección **[Releases](../../releases)** para descargar:
* **`SoundPadRS-v0.1.0-Setup-Windows.exe`** — Instalador completo para Windows (100% autocontenido, sin dependencias externas).
* **`SoundPadRS-v0.1.0-Portable-Windows.zip`** — Versión portable (sin instalación; guarda configuración y proyectos en su propia carpeta).

## Compilación desde Código Fuente

```bash
cargo test
cargo build --release
```
