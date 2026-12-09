# GNSS Viewer

A desktop viewer for u-blox ZED-F9P and ZED-F9K receivers, in Rust with
[GPUI](https://github.com/zed-industries/gpui) and
[gpui-component](https://longbridge.github.io/gpui-component/).

This is the base project. It opens one window and has no receiver features yet.

## Layout

| Path | What it holds |
|---|---|
| `crates/gnss-viewer` | The app. GPUI code lives only here. |
| `crates/gnss-core` | UBX framing, NAV-PVT and NAV-SAT decoding, receiver state, and splitting a `.ubx` file into epochs. No UI code, so `cargo test` runs without a window. |
| `testdata/run1` | Three 5-minute ZED-F9P recordings (1 Hz, GPS L1) from `betty2310/aoa-direction`, used by the gnss-core tests. |

## GPUI version

`gpui-kit = "=0.13.0"` pins everything: GPUI (`gpui-pre 0.3.16`, a snapshot of
Zed commit `344bcda`) and the matching gpui-component. Code imports GPUI as
`gpui_kit::*` and components as `gpui_kit::component::*`. To upgrade, change
the one `gpui-kit` version and fix any API breaks. GPUI is pre-1.0.

## Build and run

GPUI needs the latest stable Rust: `rustup update stable`.

```sh
cargo run -p gnss-viewer
cargo test -p gnss-core
```

Platform needs:

- **macOS:** Xcode command line tools. Shaders compile at startup, so the Metal toolchain is not needed.
- **Linux:** a Vulkan driver and these dev packages (Debian/Ubuntu names):
  `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb-xkb-dev libvulkan-dev libfontconfig-dev pkg-config clang`.
  Set `WAYLAND_DISPLAY=` to force X11.
- **Windows:** the MSVC Rust toolchain (`x86_64-pc-windows-msvc`) and Visual Studio Build Tools with the "Desktop development with C++" workload.
