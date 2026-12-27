# litewall

An ultra-lightweight, native **Rust** animated GPU wallpaper engine for **Linux** (Wayland `wlr-layer-shell` + X11) and **Windows** (`WorkerW`), featuring minimal particle effects and a clean **floating text-only** system stats overlay on the left side (`FPS`, `RAM`, `TEMP` — no background panel or card).

## Design Goals

- **Low RAM footprint**: Single native binary with zero Chromium/Electron/WebView overhead, zero per-frame heap allocations, a compact single-channel `512×512` R8 font atlas (CPU copy freed immediately after GPU upload), and `wgpu::MemoryHints::MemoryUsage`.
- **Minimal CPU/GPU usage**: Frame-paced render loop (default **30 FPS**), lightweight 4-octave WGSL shaders, and **1 Hz** direct OS metric polling (`/proc/meminfo` & `/sys/class/{hwmon,thermal}` on Linux, `GlobalMemoryStatusEx` on Windows).
- **Clean left-side floating overlay**: Crisp off-white typography with a subtle drop shadow for legibility on any wallpaper — no boxes, borders, or translucent cards.

## Presets

- `aurora` *(default)* — deep midnight slate with drifting teal/cyan/violet ribbons biased gently right so left-side text breathes comfortably.
- `nebula` — calm deep-space volumetric indigo/magenta/ice wisps.
- `dusk` — twilight horizon gradient with soft drifting cloud strata and layered hill silhouettes.

## Build

### Linux (X11 & Wayland)

```bash
cargo build --release
```

Binary output: `target/release/litewall`

No `-dev` headers are needed for Wayland or X11 (`wayland-backend` uses `dlopen` and `x11rb` uses `dl-libxcb` at runtime).

### Windows (`WorkerW`)

```powershell
cargo build --release
```

Binary output: `target\release\litewall.exe`

On Windows 10/11, `litewall` automatically sends `0x052C` to `Progman` and embeds behind desktop icons in `WorkerW` (handling both classic sibling `WorkerW` and Windows 11 24H2+ child-of-`Progman` `WorkerW`).

## Usage

```bash
# Auto-detect backend (Wayland wlr-layer-shell -> X11 on Linux, WorkerW on Windows)
litewall

# Choose preset, target FPS, and particle count
litewall --preset nebula --fps 30 --particles 48

# Reposition or scale the floating left-side overlay
litewall --overlay-pos top-left --overlay-scale 1.15

# Preview in a normal window (Press Esc or q to close)
litewall --preview --size 1280x720

# Render a single offscreen frame to PNG (great for headless checks & thumbnails)
litewall --preset aurora --snapshot preview.png --size 1280x720
```

## Configuration File

Create `~/.config/litewall/config.toml` (Linux) or `%APPDATA%\litewall\config.toml` (Windows):

```toml
preset = "aurora"          # aurora | nebula | dusk
fps = 30                   # 1..240
particles = 48             # 0..256
speed = 1.0
show_overlay = true
overlay_position = "center-left"   # top-left | center-left | bottom-left
overlay_scale = 1.0
# font = "/path/to/JetBrainsMono-Regular.ttf"
```

CLI flags override values from the config file.

## Platform Notes

- **Wayland**: Uses `zwlr_layer_shell_v1` (`Layer::Background`, `exclusive_zone = -1`), which works on Sway, Hyprland, River, Niri, labwc, and other wlroots-based compositors. If the compositor does not advertise `wlr-layer-shell` (e.g., stock GNOME Mutter), `litewall` falls back automatically to X11/XWayland.
- **X11**: Uses EWMH hints (`_NET_WM_WINDOW_TYPE_DESKTOP`, `_NET_WM_STATE_BELOW`, `_NET_WM_STATE_STICKY`, `_NET_WM_STATE_SKIP_TASKBAR`, `_NET_WM_STATE_SKIP_PAGER`).
- **Windows Temperature Sensor**: Win32 does not expose unprivileged CPU package temperature directly; `TEMP` cleanly displays `--°C` until a sensor provider (such as LibreHardwareMonitor shared memory) is connected.

## License

MIT
