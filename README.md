# ubloxide

![ubloxide: a cat with Ferris the Rust crab on its head, who holds a GNSS antenna up to three satellites](docs/design/banner.png)

A GNSS viewer and UBX recorder for u-blox ZED-F9P and ZED-F9K receivers. It
shows live signal, PVT, and jamming and spoofing state, with one tab per
receiver. It is written in Rust with
[GPUI](https://github.com/zed-industries/gpui) and
[gpui-component](https://longbridge.github.io/gpui-component/), and runs on
macOS, Linux, and Windows.

## Why "ubloxide"

One word, two jokes:

- **u-blox + oxide.** Rust is iron oxide, and Rust people like to "oxidize"
  old tools. This is the u-blox workbench, oxidized.
- **u-blox IDE.** u-center is the place where you talk to a u-blox receiver.
  ubloxide wants to be that place too, but light, fast, and on every OS.

Say it */juːˈblɒksaɪd/*, *you-BLOCK-side*. And yes, blocking things is on topic.
The app is here to see who tries to block (jam) or fake (spoof) your signal.

The mascot is our cat. Ferris, the Rust crab, sits on its head and holds a
GNSS antenna up to the satellites. The cat does the sitting, the crab does
the Rust, and the antenna does the listening. The artwork is in
[`docs/design`](docs/design): the README banner, the 1024 px app icon, and
the mascot on a transparent background.

## Why we build it

Our team researches how to protect GNSS signals and data. For F9 receivers,
the only u-blox tool is classic u-center. It runs only on Windows and needs one
window per receiver. u-center 2 does not support F9. ubloxide records and
monitors 3 to 4 receivers in one window, on any desktop OS.

## Status

This is the base project. It opens one window and has no receiver features yet.
The MVP plan:

- **Record everything.** Connect over USB or UART, turn on all UBX and NMEA
  messages with one click, and write plain `.ubx` files that u-center and
  PyGPSClient can open. One Record button records all receivers.
- **Live views that also play files.** Message monitor, PVT panel, sky plot,
  C/N0 per signal, signal security (SEC-SIG, SEC-SIGLOG, MON-RF), spectrum
  (MON-SPAN), time charts, and a replay timeline.
- **One tab per receiver,** with a bar that shows the fix, RTK, jamming,
  spoofing, and recording state of every receiver.

## Layout

| Path | What it holds |
|---|---|
| `crates/ubloxide` | The app. GPUI code lives only here. |
| `crates/gnss-core` | UBX framing, NAV-PVT and NAV-SAT decoding, receiver state, and splitting a `.ubx` file into epochs. No UI code, so `cargo test` runs without a window. |
| `testdata/run1` | Three 5-minute ZED-F9P recordings (1 Hz, GPS L1) from `betty2310/aoa-direction`, used by the gnss-core tests. |

## GPUI version

`gpui-kit = "=0.13.0"` pins everything: GPUI (`gpui-pre 0.3.16`, a snapshot of
Zed commit `344bcda`) and the matching gpui-component. Code imports GPUI as
`gpui_kit::*` and components as `gpui_kit::component::*`. To upgrade, change
the one `gpui-kit` version and fix any API breaks. GPUI is pre-1.0.

## Build and run

`rust-toolchain.toml` pins the Rust version, and rustup installs it on the
first `cargo` command.

```sh
cargo run -p ubloxide
cargo test --workspace
```

Platform needs:

- **macOS:** Xcode command line tools. Shaders compile at startup, so the Metal toolchain is not needed.
- **Linux:** a Vulkan driver and these dev packages (Debian/Ubuntu names):
  `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb-xkb-dev libvulkan-dev libfontconfig-dev pkg-config clang`.
  Set `WAYLAND_DISPLAY=` to force X11.
- **Windows:** the MSVC Rust toolchain (`x86_64-pc-windows-msvc`) and Visual Studio Build Tools with the "Desktop development with C++" workload.

## License

[Apache-2.0](LICENSE), the same license as GPUI and gpui-component.

u-blox, ZED-F9P, ZED-F9K, and u-center are trademarks of u-blox AG. This
project is not made or supported by u-blox.
