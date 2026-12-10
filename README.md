<div align="center">

# CURFEW // MODEL S-01

**A retro Braun & Solari-inspired split-flap PC shutdown timer for Windows — built in Rust + WebView2 inside a ~1 MB standalone `.exe`.**

![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-181614?style=flat-square&logo=windows)
![Rust](https://img.shields.io/badge/Rust-2024%20Edition-ef4d1c?style=flat-square&logo=rust)
![Release](https://img.shields.io/badge/release-v0.1.1-ef4d1c?style=flat-square)
![Binary Size](https://img.shields.io/badge/binary-~1.0%20MB-2a2724?style=flat-square)
![Node Deps](https://img.shields.io/badge/node__modules-0%20KB-22c55e?style=flat-square)
![License](https://img.shields.io/badge/license-MIT-5d564d?style=flat-square)

</div>

---

## Releases & Downloads

Grab the standalone Windows executable alongside full source archives directly from [**GitHub Releases (`v0.1.1`)**](https://github.com/expgg/curfew/releases/latest):

| Artifact | Description | Direct Link |
| :--- | :--- | :--- |
| **`curfew.exe`** | Standalone Windows x64 binary (`~1.0 MB`, WebView2 + zero deps) | [**Download `curfew.exe`**](https://github.com/expgg/curfew/releases/latest/download/curfew.exe) |
| **Source Code (`.zip`)** | Full Rust & frontend UI source archive | [**Download `v0.1.1.zip`**](https://github.com/expgg/curfew/archive/refs/tags/v0.1.1.zip) |
| **Source Code (`.tar.gz`)** | Full Rust & frontend UI tarball | [**Download `v0.1.1.tar.gz`**](https://github.com/expgg/curfew/archive/refs/tags/v0.1.1.tar.gz) |

* **SHA-256 (`curfew.exe` v0.1.1):** `D7A575BA058955C9A02E5B24868010388C888001F50F4F18A85C22DDB6D998D0`
* **All Releases:** [github.com/expgg/curfew/releases](https://github.com/expgg/curfew/releases)

---

## Overview

**CURFEW (Model S-01)** is a focused, single-purpose Windows shutdown timer crafted to look and feel like a physical Braun / Solari Udine desk chronometer rather than a generic utility.

Instead of shipping a 100+ MB Electron bundle or pulling `node_modules` into the workspace, the entire frontend is hand-crafted **vanilla HTML, CSS, and modular ES6+ JavaScript** embedded directly into a native Rust binary via `include_bytes!` and rendered inside a frameless, alpha-transparent **WebView2** shell (`wry` + `tao`).

### Why Rust for a Shutdown Timer?
* **Zero UI throttling when hidden:** Even when minimized or closed to the Windows System Tray while armed, a dedicated Rust background thread tracks the deadline with `std::time::Instant` so the countdown never drifts.
* **Direct Win32 power execution:** Acquires `SE_SHUTDOWN_NAME` privilege and calls `ExitWindowsEx(EWX_POWEROFF | EWX_FORCEIFHUNG, ...)` directly—no flashing `cmd.exe` or `shutdown.exe` console windows.
* **Tiny footprint & zero clutter:** Release builds compile with `opt-level = "s"`, LTO, and symbol stripping into a **~1 MB** standalone `.exe`. At runtime, WebView2's cache is isolated to `%LOCALAPPDATA%\Curfew\WebView2`, so no `*.WebView2` folders are ever dropped on your Desktop.

---

## Features

### Tactile Hardware Interface
* **3D Mechanical Split-Flap Display:** Six individual flip drums (`HRS : MIN : SEC`) driven by the Web Animations API (`Element.animate`) with gravity-curved top-leaf folding, damped bottom-leaf spring bounce (`-6.5° → +2.8° → 0°`), dynamic fold/reveal shading, and staggered mechanical drum rolls on presets and resets.
* **Interactive Vernier Fader Slider:** Drag the knurled hardware fader directly below the display to scrub the duration in 1-minute detents (`1m` to `2H+`). While armed, the fader smoothly drains toward zero at 60fps alongside a live centisecond telemetry readout.
* **Multi-Modal Time Entry:**
  * **Mouse Wheel** over `HRS`, `MIN`, or `SEC` (with accumulated detent filtering for smooth trackpad control)
  * **Vertical Click-and-Drag** directly on any drum unit like a physical thumbwheel
  * **Direct 2-Digit Typing** (focus any drum and type digits, or use `▲`/`▼` micro-steppers)
  * **Symmetrical Trim & Presets:** `-10M` and `+10M` trim keys flanking `05M`, `15M`, `30M`, `01H`, and `02H` LED keycaps
* **3 Curated Hardware Finishes:** Instant switching between **OBS** (Obsidian matte charcoal), **PTY** (1980s Braun Putty cream), and **OLV** (Tactical Olive).
* **Synthesized Mechanical Audio (`SFX`):** Pure Web Audio API acoustic engine (zero external audio files) featuring a 3-layer split-flap clack (pawl snap, acetate slap, and chassis resonance with per-drum pitch variation), rotary scroll detents, keycap thocks, relay latches, and T-10s warning chimes.

### Native Windows Integration
* **Frameless Transparent Shell:** Rounded anodized chassis with desktop drop-shadow compositing and custom titlebar dragging.
* **Native System Tray (`Shell_NotifyIconW`):**
  * Hover tooltip updates live (`CURFEW // HH:MM:SS remaining`).
  * Closing the window (`×`) while armed hides safely to the tray instead of cancelling your timer.
  * Right-click context menu: **Show Curfew**, **Add +10 Minutes**, **Abort Timer**, and **Quit Curfew**.
* **T-10s Auto-Restore Warning:** At 10 seconds remaining, Curfew automatically restores and focuses the window (even from the tray) with one-click **`+5 MIN SNOOZE`** and **`ABORT NOW`**.
* **Single-Instance Guard:** Uses a Win32 named mutex (`Local\CurfewS01SingleInstanceMutex`) so launching the `.exe` again brings the existing window to the foreground.
* **Procedural Multi-Resolution Icon:** `build.rs` synthesizes a 2×2 supersampled `.ico` across `16`, `32`, `48`, `64`, `128`, and `256px` frames with zero external image crates.

---

## Controls & Shortcuts

| Input | Action |
| :--- | :--- |
| **Scroll / Drag** on `HRS`, `MIN`, `SEC` | Adjust hours, minutes, or seconds (`Standby` / `Paused`) |
| **Click Drum + `0–9`** | Type a 2-digit value directly into that unit |
| **Drag Vernier Fader** | Scrub timer duration in 1-minute increments (`Left`/`Right` arrows also step `±1m`) |
| **`-10M` / `+10M`** | Trim or extend remaining time by 10 minutes (works live while armed) |
| **`Space`** | Arm Shutdown / Pause / Resume |
| **`Esc`** | Abort armed countdown and return to Standby |
| **`R`** | Reset timer to configured preset |

---

## Architecture

```text
curfew/
├── Cargo.toml                  # Dependencies & size/LTO release profile
├── build.rs                    # Generates multi-res 256px curfew.ico & embeds Win32 manifest
├── src/
│   ├── main.rs                 # Single-instance guard, frameless tao window, WebView2 shell, event loop
│   ├── assets.rs               # Compile-time UI embedding & custom `app://localhost/` protocol
│   ├── ipc.rs                  # Typed serde JSON IPC commands & UserEvent definitions
│   ├── timer.rs                # Authoritative Instant-based background countdown engine
│   ├── power.rs                # Win32 SE_SHUTDOWN_NAME elevation, ExitWindowsEx, single-instance mutex
│   └── tray.rs                 # Native Win32 Shell_NotifyIconW tray icon & popup menu
└── ui/
    ├── index.html              # Hardware chassis markup & warning overlay
    ├── styles/
    │   ├── tokens.css          # Obsidian / Putty / Olive colorways & typography tokens
    │   ├── chassis.css         # Bezel, speaker grille, telemetry strip, native transparent framing
    │   ├── flip-clock.css      # Split-flap cards, steel axle bar, interactive vernier fader
    │   ├── controls.css        # Finish selector, PBT keycaps, action deck & hazard abort stripe
    │   └── overlay.css         # T-10s imminent shutdown modal
    └── scripts/
        ├── bridge.js           # Native window.ipc.postMessage wrapper
        ├── audio.js            # Web Audio API mechanical & piezo synthesizer
        ├── flip-digit.js       # Web Animations API 3D flip physics & drum-roll cascade
        ├── timer-engine.js     # Client-side state machine & Rust tray synchronization
        ├── input-handler.js    # Wheel detents, drum drag scrubbing, fader, typing, hotkeys
        └── main.js             # Bootstrapping, 60fps vernier loop, theme & drag integration
```

---

## Getting Started

### Option 1 — Download Release Binary
Download [`curfew.exe`](https://github.com/expgg/curfew/releases/latest/download/curfew.exe) from the [**Releases**](https://github.com/expgg/curfew/releases/latest) section above and run it directly. Requires **Windows 10 / 11 (x64)** with Microsoft Edge WebView2 Runtime (pre-installed on modern Windows).

### Option 2 — Build from Source
Requires the Rust MSVC toolchain (`x86_64-pc-windows-msvc`) and Visual Studio C++ Build Tools:

```powershell
git clone https://github.com/expgg/curfew.git
cd curfew
cargo build --release
```

The compiled standalone binary will be output to `target/release/curfew.exe` (or `$CARGO_TARGET_DIR/release/curfew.exe` if `CARGO_TARGET_DIR` is set).

### Safe Testing (`--dry-run`)
To test the entire countdown, system tray, T-10s auto-restore warning, and shutdown dispatch **without powering off your PC**:

```powershell
.\curfew.exe --dry-run
# or via environment variable:
$env:CURFEW_DRY_RUN = "1"; .\curfew.exe
```

You can also preview the frontend UI directly in any modern browser by opening `ui/index.html`.

---

## License

Released under the [MIT License](LICENSE).
