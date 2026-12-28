<p align="center">
  <img src="assets/banner.png" alt="LumeRust — Live Wallpaper Engine for Linux" width="100%" />
</p>

# LumeRust

> Lightweight, modular live wallpaper engine for Linux written in Rust.

**LumeRust** brings the low-resource live wallpaper experience of engines like `frame-rust` and Wallpaper Engine natively to Linux — with a separated background daemon (`lumerustd`), fast CLI (`lumerust`), and pure-Rust Frosted Liquid Glass Studio (`lumerust-ui`).

## Features

- **Low Idle Footprint:** Separated daemon (`lumerustd`) and GUI (`lumerust-ui`). Close the GUI and it exits cleanly, leaving only the lean Rust renderer running.
- **Unified `wgpu` Renderer:**
  - **Videos:** MP4, WebM, MKV via hardware-accelerated **GStreamer (VA-API / NVDEC)** with automatic **FFmpeg** fallback.
  - **Images & Animated GIFs:** PNG, JPG, WebP, GIF with per-frame timing.
  - **GPU Shaders (WGSL):** Comes with 3 built-in starter shaders (*Aurora Flow*, *Deep Nebula*, *Cyber Grid*) plus custom `.wgsl` shader support.
- **Multi-Backend Linux Support (`DisplayBackend` trait):**
  - **GNOME Wayland (Ubuntu / Fedora):** Rust surface renderer + lightweight companion GNOME Shell extension (`lumerust-bridge@putrarawr.github.io`) supporting GNOME Shell 45–50.
  - **Wayland (`wlr-layer-shell`):** Hyprland, Sway, Niri, River, KDE Plasma 6.
  - **X11:** XFCE, Cinnamon, i3, bspwm (`_NET_WM_WINDOW_TYPE_DESKTOP`).
- **Smart Auto-Pause:** Automatically pauses GPU/video decoding (dropping idle usage near 0%) when:
  - A fullscreen or maximized window is active
  - Running on laptop battery (`UPower` D-Bus) or `power-saver` profile
  - The screen is locked (`ScreenSaver` / `logind`)
- **Performance & Quality of Life:**
  - Configurable FPS cap (5–144 FPS), scaling modes (`fill`, `fit`, `stretch`, `center`), smooth fade transitions
  - Multi-monitor support (per-monitor wallpaper or span)
  - Optional video audio (muted by default, volume slider, auto-mute when other apps play audio)
  - Playlist auto-rotation (sequential or shuffle)

## Workspace Architecture

```text
LumeRust/
├── crates/
│   ├── lumerust-core/     # Config (TOML), Unix socket IPC, playlist engine, built-in WGSL shaders
│   ├── lumerustd/         # Background daemon, unified wgpu renderer, GStreamer/FFmpeg decoder, D-Bus smart pause
│   ├── lumerust-cli/      # Fast CLI controller (`lumerust`)
│   └── lumerust-ui/       # Native pure-Rust Iced GUI + StatusNotifierItem System Tray (`lumerust-ui`)
├── gnome-extension/       # Thin GNOME Shell 45-50 bridge extension
├── packaging/             # systemd user service (`lumerustd.service`)
└── install.sh             # One-command build & installer
```

## Download

Prebuilt packages for Linux are available on the [GitHub Releases](https://github.com/putrarawr/LumeRust/releases/latest) page:

| Distro | Format | Command |
|---|---|---|
| Ubuntu / Debian / Mint / Pop!_OS | `.deb` | `sudo apt install ./lumerust_*_amd64.deb` |
| Fedora / openSUSE / Nobara | `.rpm` | `sudo dnf install ./lumerust-*.x86_64.rpm` |
| Any distro (portable, no install) | `.AppImage` | `chmod +x LumeRust-*.AppImage && ./LumeRust-*.AppImage` |
| Arch / CachyOS / Manual | `.tar.gz` | Extract and run `./install.sh` |

## Quick Start (Build from Source)

### Prerequisites (Ubuntu / Debian)
```bash
sudo apt install gstreamer1.0-tools gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-vaapi ffmpeg
```

### Build & Install
```bash
git clone https://github.com/putrarawr/LumeRust.git
cd LumeRust
chmod +x install.sh
./install.sh
```

### Usage

Start the daemon (or enable the systemd user service):
```bash
systemctl --user enable --now lumerustd.service
```

Launch the GUI & System Tray:
```bash
lumerust-ui
```

Or control everything from the CLI:
```bash
# List and apply built-in WGSL shaders
lumerust shader list
lumerust shader aurora-flow
lumerust shader deep-nebula
lumerust shader cyber-grid

# Set a video, GIF, image, or custom WGSL shader
lumerust set ~/Videos/cyberpunk-loop.mp4
lumerust set ~/Pictures/loop.gif --monitor eDP-1

# Playback, performance, audio & playlist
lumerust pause
lumerust resume
lumerust fps 30
lumerust scale fill
lumerust volume 40 --unmute
lumerust playlist add ~/Videos/loop1.mp4
lumerust playlist enable
lumerust status
```

## Configuration

Configuration is automatically stored at `~/.config/lumerust/config.toml`.

## License

MIT License — see [LICENSE](LICENSE).
