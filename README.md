# SoundPad RS

A **100% native Rust** broadcast audio workstation focused on an instant-trigger (**0 ms**) **SoundPad** cartwall, a **HD Stereo Waveform Editor** with studio-grade pitch shifting, **Dual Simultaneous Playlists**, and bidirectional **Streamer.bot** integration.

Built by **jncam2** for live streams, radio, podcasts, and live events — ultra-light on RAM, zero external runtime dependencies, and cross-platform (**Windows**, **Linux**, and **macOS**).

---

## Key Features (v0.2.0)

* **Low-Latency SoundPad Cartwall:**
  * Adaptive grid (`4×4`, `5×4`, `4×3`), unlimited editable pages, and `Copy / Move / Delete` with smooth 300 ms animations (moving an active pad seamlessly migrates live playback without cutting audio).
  * Centered aspect-fit cover artwork, customizable text size, live stereo L/R VU meters, **Automatic Chaining ("Next Action")** to another Pad or Playlist for non-looping pads, **Wall-Clock Scheduler (Timer)**, `SOLO MODE` / `SOLO SAFE`, and **`LIVE LOCK`** safety switch.
* **Unified Tabbed Editor (`Waveform Editor` + `Sound Properties`):**
  * HD stereo waveform view (`4096+` peak buckets), zoom up to `60×`, draggable `[S]` Start Point, `[P]` Start Position (starts playback at offset without trimming loops), and `[E]` End Point markers, live playback cursor, `Normalize (-0.5 dB)`, `Fade In / Out`, **spectral Pitch Shifting (Signalsmith Stretch)** without altering speed, and independent speed/duration control.
  * Keyboard shortcuts: `Enter` (Accept) and `ESC` (Cancel).
* **Dual Simultaneous Playlists (0-RAM Spotify-Style Engine):**
  * Instant header-only duration probing (`0 MB` audio RAM) with total playlist duration display.
  * On-demand track loading with automatic cleanup of finished tracks to keep RAM reserved for SoundPad.
  * Real **Master Cross-Fade**, non-repeating **Shuffle mode**, **full-folder import with progress bar**, multi-track selection via **`Shift` / `Ctrl`** (batch move & delete), **Clear Playlist** button, and **hardware media key support** (`Previous`, `Play/Pause`, `Stop`, `Next`) when focused.
  * Slide-out Playlist side panel inside the SoundPad view + **Active Playing Pads** monitor in the Playlists bottom dock.
* **Multi-Output Audio Engine & Decibel (`dB`) Metering:**
  * Independent simultaneous buses (**Main / On Air**, **Monitor / Cue**, **Aux 1**, **Aux 2**) plus per-pad and master-playlist output device & channel-pair (`Ch 1–8`) routing.
  * `MAIN` and `CUE` VU meters with live `dB` gain/peak readouts and **double-click reset to `0.0 dB`**.
  * Audio input monitoring (*passthrough*) and direct-to-WAV recording straight into a Pad.
* **Smart RAM Management (`Standard` / `Auto LRU Cleanup` / `Hybrid Streaming`):**
  * In **Hybrid (Streaming)** mode, short clips stay 100% in RAM while long tracks preload only a 4-second head buffer (~0.75 MB) for instant 0 ms triggering, streaming the remainder lock-free in the background (`OnceLock`) and releasing memory on stop (**up to 97% less RAM**).
* **Bidirectional Streamer.bot Integration (Fully Configurable):**
  * **SoundPad RS → Streamer.bot (WebSocket):** Connects to `ws://<host>:<port>/` (with optional SHA-256 authentication), fetches your Actions, and triggers them when any Pad starts or ends (passing `%padName%`, `%page%`, `%slot%`, `%event%`).
  * **Streamer.bot → SoundPad RS (Local HTTP API):** Control pads, playlists, and master volumes using the **Fetch URL** sub-action:
    * `GET /api/pad/{page}/{slot}/trigger` (e.g. `/api/pad/1/1/trigger`)
    * `GET /api/pad/{page}/{slot}/stop`
    * `GET /api/stop/pads` · `/api/stop/playlists` · `/api/stop/all`
    * `GET /api/playlist/{1|2}/play` · `/pause` · `/stop` · `/next`
    * `GET /api/volume/main/{db}` · `/api/volume/cue/{db}` (e.g. `-12`, `0`)
* **Live Safety & Ergonomics:**
  * **Emergency Crash-Recovery Autosave** with startup recovery dialog (`Recover`, `Save As...`, or `Discard`).
  * Multi-level **Undo (`Ctrl+Z`)** (30 steps) across pads and playlists.
  * Bilingual UI (**English / Español** switchable in Settings), fullscreen (`F11` / `ESC`), MIDI (`Omni` / `Channel 1–16` + `Learn`), Global Hotkeys, and **portable project** export.

---

## Downloads (Windows · Linux · macOS)

Head to the **[Releases](../../releases)** page to download the package for your platform:

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows (Installer)** | `SoundPadRS-v0.2.0-Setup-Windows.exe` | 100% self-contained installer (static CRT, no external dependencies). |
| **Windows (Portable)** | `SoundPadRS-v0.2.0-Portable-Windows.zip` | No installation required; stores settings and projects in its own folder. |
| **Linux (Ubuntu / Debian / Mint)** | `SoundPadRS-v0.2.0-linux-amd64.deb` | Install with `sudo apt install ./SoundPadRS-v0.2.0-linux-amd64.deb` |
| **macOS (Apple Silicon & Intel)** | `SoundPadRS-v0.2.0-macOS-Universal.dmg` | Universal binary (`arm64` + `x86_64`). If Gatekeeper warns about an unsigned app: *Right-click → Open* or run `xattr -cr /Applications/SoundPadRS.app`. |

---

## Building from Source

### Prerequisites
* Rust toolchain (`rustc` / `cargo` 1.75+)
* **Linux (Debian/Ubuntu):**
  ```bash
  sudo apt install libasound2-dev libgtk-3-dev libudev-dev libxdo-dev pkg-config
  ```

### Compile & Test
```bash
cargo test
cargo build --release
```

---

## Inspiration & Acknowledgements

**SoundPad RS** was conceptually inspired by **MT32-SP / MT32-SPLite** by **VB-Audio Software** and **Jingle Palette** — two classic broadcast tools that shaped the cartwall and live sound-triggering workflows behind this project.

> **Disclaimer:** SoundPad RS is an independent, open-source project written completely from scratch in Rust. It is not affiliated with, endorsed by, or derived from VB-Audio Software or Jingle Palette. All product names and trademarks belong to their respective owners.

---

## License

Distributed under the **MIT License**. See [LICENSE](LICENSE) for details.
