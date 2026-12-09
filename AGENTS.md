# ubloxide

A GNSS viewer and UBX recorder for u-blox ZED-F9P and ZED-F9K receivers, in
Rust with GPUI. The team uses it to research how to protect GNSS signals and
data. See README.md for the build needs of each platform.

## Commands

- Run the app: `cargo run -p ubloxide`
- Test: `cargo test --workspace`
- Before a commit: `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`
- Linux needs the GPUI system packages that README.md lists.

## Rules

- GPUI code goes only in `crates/ubloxide`. `crates/gnss-core` has no UI code
  and no GPUI dependency, so its tests run without a window.
- `gpui-kit` pins GPUI and gpui-component together. Do not add `gpui`,
  `gpui-pre`, or `gpui-component` as separate dependencies. To upgrade, change
  the one `gpui-kit` version.
- Do not depend on Zed's app crates (`ui`, `theme`, `editor`, `workspace`).
  They are GPL-3.0, and this project is Apache-2.0.
- The recorder writes the raw bytes to disk before it parses them. A decoder
  bug or a slow UI must never lose data.
- Decode SEC-SIG and SEC-SIGLOG by their version byte. The layout changes with
  the firmware. For an unknown version, show the raw bytes and a warning.
- Do not redraw the UI for each message. Drain the queued messages, update the
  state, then call `cx.notify()` once.
- `testdata/` holds real receiver recordings for tests. Do not commit other
  `.ubx` files.
