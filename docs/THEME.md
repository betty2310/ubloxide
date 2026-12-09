# How a panel uses the theme

ubloxide uses Zed's One Dark and One Light colors and JetBrains Mono for all
text. The user picks light, dark, or "same as the system", and JetBrains Mono
or the system font, in the gear menu at the right of the title bar. The
choice is saved in `settings.json` in the config folder of the system.

A panel follows the theme when it takes every color, font, and size from the
theme. Then it looks right in light and dark mode and with either font, and
it changes at once when the user changes the theme.

## The window

The window is laid out as in Zed:

- **Title bar** (`app/workspace.rs`): the app icon and name, the receiver
  picker, Open file, Record, and the gear menu. The receiver on screen is the
  one of the selected tab. The picker names it with its color and a Live or
  Replay chip, lists the receivers with `overview::badges`, and has the ways
  to add one. While a receiver records, a red strip shows its file, the time,
  and the size. Record is off when no receiver is live.
- **Sidebar** (`app/sidebar.rs`): one section for each open receiver, as a
  project in a multi-root workspace. The header has the receiver's color, its
  name, a Live or Replay chip, a red dot while it records, and a menu with
  Identify, Turn on all messages or Restore messages, and Close. An open
  section lists everything the receiver can show, in the groups Views,
  Charts, Messages, and Tools. The messages group has one row for each message
  type that arrived, with its rate. A click opens the item in a tab. Only the
  newest receiver starts open.
- **Tabs and main view** (`app/tab.rs`): one tab bar for all receivers. Each
  tab shows the receiver's color, the panel title, and the receiver name. Below
  is the panel of the selected tab. For a replay, the replay bar of its
  receiver floats over the bottom of the panel, as a debugger's toolbar does.
  Leave some room at the bottom of a panel, or let it scroll, so that the bar
  does not hide its last line.
- **Status bar** (`app/status_bar.rs`): the name, the link when it is not
  open, the fix, the satellites used, hAcc, and UTC of the receiver on screen,
  and the receivers off screen that have a problem.
- **Empty state** (`app/empty_state.rs`): a pixel scene of satellites, orbits,
  a receiver, and Earth, drawn in the theme colors behind a note and its
  actions. Use `empty_state::render` when a whole view has nothing to show.

A panel is one view in its own file in `panels/`. To put it in the sidebar,
add a `PanelId` and its `group()` in `panels/mod.rs`.

## Colors

Read the colors of gpui-component's theme with `cx.theme()`. Read the colors
that only ubloxide needs with `theme::palette(cx)`.

| For | Use |
|---|---|
| Text | `theme.foreground` |
| Names, units, labels, notes | `theme.muted_foreground` |
| Lines between rows | `theme.table_row_border` |
| Other lines and outlines | `theme.border` |
| The panel background | nothing: the panel is on `theme.background` |
| A raised surface, such as a side list | `theme.muted` or `theme.sidebar` |
| The selection, a link, the main button | `theme.primary` |
| Good: a fix, a strong signal, Live | `theme.success` |
| Needs attention: a weak signal, Indicated | `theme.warning` |
| Bad: no data, a failure, Critical, REC | `theme.danger` |
| A GNSS constellation | `palette(cx).gnss(gnss)` |
| The lines of a chart, in order | `palette(cx).series` |
| The brand orange | `palette(cx).brand`, only for the name and the art |

Rules:

- Use a state color (`success`, `warning`, `danger`) only for a state, and
  always next to a word or a number. Color alone does not say enough.
- Do not write a color value such as `rgb(0x74ade8)` in a panel. Add a field
  to `Palette` in `theme/mod.rs` when the theme has no color for it.
- Orange is the brand, not a warning. Warnings are `theme.warning`.
- Copy colors out of `cx.theme()` before you move them into a `canvas`
  closure, as `widgets/sky_plot.rs` does.

## Text

| For | Use |
|---|---|
| Body text | the default size, or `.text_sm()` |
| A heading over a group of values | `layout::heading` |
| Numbers that must line up, hex bytes, message names | `layout::mono`, or `.font_family(theme.mono_font_family.clone())` |
| A small mark, such as "3D" | `layout::chip(text, color)` |
| One big number a panel is about | `layout::stat(name, value, unit)` |

Use `font_weight(FontWeight::SEMIBOLD)` only for headings. Write units after
the value with a space: `2.533 m`, `47 dB-Hz`, `1 Hz`.

## Layout

- Start the panel with `layout::panel_body()`. It gives the usual padding
  and gap.
- Show a name and its value with `layout::field_table`.
- Before the first message arrives, show `layout::placeholder("No NAV-SAT
  message yet.", cx)`.
- Leave space instead of boxes. Use a line (`border_b_1()` with
  `table_row_border`) between rows, and a box only for a thing that is one
  object.

## Shared widgets

| Widget | What it draws |
|---|---|
| `widgets::sky_plot::sky_plot(satellites, cx)` | The sky plot: rings at 0°, 30°, and 60°, N, E, S, and W, a dot for each satellite in the color of its constellation with its name, filled when used and a ring when only tracked. It fills its parent. Pass a `Vec<SkySat>`, without the satellites that have no elevation. |
| `widgets::sky_plot::sky_legend(&satellites, cx)` | The constellations on the plot, and what a filled and a ring dot mean. |
| `widgets::chart::time_chart(chart, cx)` | Lines over time that scroll, newest at `now` at the right, `span_s` seconds wide, with a grid at `ticks` and the time before now below. Each `ChartLine` reads its samples from a `Series` and can mark its newest value with a dot. A `Band` shades a time span, such as an alert. `Scale::Log10` is for values over many factors of ten, such as hAcc. `linear_scale` makes a linear scale with round ticks, and `unit_label` writes their labels. A value outside the scale is a gap. Give the chart a height. |
| `widgets::paint` | `Label`, `line`, and `circle`, for your own `canvas`. |

Before you draw a new kind of picture, look here. When a second panel needs
the same picture, move it into `widgets/` and add it to this table.
