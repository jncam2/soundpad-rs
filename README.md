# SoundPad RS

Estación de audio broadcast **100% Rust nativo** enfocada en botonera **SoundPad** de disparo instantáneo (0 ms), **Editor de Onda estéreo** con pitch de calidad de estudio, **Doble Playlist simultánea** e **Integración bidireccional con Streamer.bot**.

Diseñada por **jncam2** para streams, radio, podcasts y eventos en vivo — ultra liviana en RAM, sin runtimes externos y multiplataforma (**Windows**, **Linux** y **macOS**).

---

## Características Principales (v0.2.0)

* **Botonera SoundPad de Baja Latencia:**
  * Grilla adaptable (`4×4`, `5×4`, `4×3`), páginas ilimitadas editables, `Copy / Move / Delete` con animaciones fluidas de 300 ms (mover un pad en reproducción traslada la voz activa sin cortar el audio).
  * Imágenes de referencia centradas sin deformación, tamaño de texto configurable, vúmetros estéreo L/R en vivo, **Encadenamiento automático ("A continuación")** a otro Pad o Playlist para pads sin Loop, **Temporizador por hora del reloj**, `SOLO MODE` / `SOLO SAFE` y candado **`LIVE LOCK`**.
* **Editor Unificado con Pestañas (`Edición de Onda` + `Propiedades del Sonido`):**
  * Forma de onda estéreo HD (4096+ puntos), zoom hasta `60×`, marcadores arrastrables `[S]` Start Point, `[P]` Start Position (sin recortar Loop) y `[E]` End Point, cursor de reproducción en vivo, `Normalize (-0.5 dB)`, `Fade In/Out`, **Pitch Shift espectral (Signalsmith Stretch)** sin alterar la velocidad, y velocidad/duración independiente.
  * Atajos `Enter` (Aceptar) y `ESC` (Cancelar).
* **Doble Playlist Simultánea (0-RAM estilo Spotify):**
  * Lectura instantánea de duraciones solo por cabeceras (0 MB de RAM de audio) + duración total de la playlist.
  * Reproducción bajo demanda con liberación automática de pistas pasadas para priorizar la RAM en SoundPad.
  * **Cross-Fade maestro** real, **Modo Aleatorio (Shuffle)** sin repeticiones, importación de **carpetas completas con barra de porcentaje**, selección múltiple con **`Shift` / `Ctrl`** (mover bloque y eliminar), botón **Vaciar lista**, y control con **teclas multimedia del teclado** (`Anterior`, `Play/Pausa`, `Stop`, `Siguiente`) cuando la ventana está enfocada.
  * Panel lateral deslizable de Playlist en la vista SoundPad + monitor de **Pads en Reproducción** en el dock inferior de Playlists.
* **Motor de Audio Multi-Salida y Vúmetros en Decibeles (`dB`):**
  * Salidas simultáneas independientes (**Main / Aire**, **Monitor / Cue**, **Aux 1**, **Aux 2**) + salida de audio y par de canales (`Ch 1–8`) independiente por cada Pad o Playlist maestra.
  * Vúmetros `MAIN` y `CUE` con lectura de ganancia y pico en `dB` y reinicio a `0.0 dB` con **doble clic**.
  * Entrada de audio con monitoreo (*passthrough*) y grabación directa a WAV hacia un Pad.
* **Gestión de Memoria RAM (Estándar / LRU / Híbrido Streaming):**
  * En modo **Híbrido (Streaming)** las pistas cortas permanecen 100% en RAM y las pistas largas precargan solo una cabecera de 4 s (~0.75 MB) para disparo en 0 ms mientras leen el resto en segundo plano sin bloqueos (`OnceLock`) y liberan la memoria al terminar (**hasta 97% menos RAM**).
* **Integración Bidireccional con Streamer.bot (100% Configurable):**
  * **SoundPad RS → Streamer.bot (WebSocket):** Conecta con `ws://<host>:<puerto>/` (con autenticación SHA-256 opcional), carga tus Acciones y dispara acciones al iniciar o terminar cualquier Pad (enviando `%padName%`, `%page%`, `%slot%`, `%event%`).
  * **Streamer.bot → SoundPad RS (API HTTP Local):** Controla pads, playlists y volumen desde la sub-acción **Fetch URL**:
    * `GET /api/pad/{pagina}/{slot}/trigger` (ej. `/api/pad/1/1/trigger`)
    * `GET /api/pad/{pagina}/{slot}/stop`
    * `GET /api/stop/pads` · `/api/stop/playlists` · `/api/stop/all`
    * `GET /api/playlist/{1|2}/play` · `/pause` · `/stop` · `/next`
    * `GET /api/volume/main/{db}` · `/api/volume/cue/{db}` (ej. `-12`, `0`)
* **Seguridad en Vivo y Ergonomía:**
  * **Guardado automático de emergencia ante cierres inesperados** con ventana de recuperación (`Recuperar` o `Guardar Como...`).
  * **Deshacer (`Ctrl+Z`)** multinivel (30 pasos) para pads y playlists.
  * Interfaz bilingüe (**Español / English**), pantalla completa (`F11` / `ESC`), MIDI (`Omni` / `Canal 1–16` + `Learn`), Atajos Globales y exportación de **proyectos portables**.

---

## Descargas (Windows · Linux · macOS)

Visita la sección **[Releases](../../releases)** para descargar el paquete de tu sistema:

* **Windows (Instalador):** `SoundPadRS-v0.2.0-Setup-Windows.exe` *(100% autocontenido, CRT estático, sin dependencias externas)*
* **Windows (Portable):** `SoundPadRS-v0.2.0-Portable-Windows.zip` *(sin instalación; guarda configuración y proyectos en su propia carpeta)*
* **Linux (Ubuntu / Debian / Mint):** `SoundPadRS-v0.2.0-linux-amd64.deb`
* **macOS (Apple Silicon & Intel Universal):** `SoundPadRS-v0.2.0-macOS-Universal.dmg`

---

## Compilación desde Código Fuente

### Requisitos
* Rust toolchain (`rustc` / `cargo` 1.75+)
* **Linux (Debian/Ubuntu):** `sudo apt install libasound2-dev libgtk-3-dev libudev-dev libxdo-dev pkg-config`

```bash
cargo test
cargo build --release
```

## Licencia

Distribuido bajo licencia **MIT**. Consulta [LICENSE](LICENSE) para más detalles.
