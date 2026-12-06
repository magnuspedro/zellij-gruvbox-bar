# zellij-gruvbox-bar

A minimal, single-line **Gruvbox Dark** status bar plugin for [Zellij](https://zellij.dev/) that keeps the mode icon and session name pinned on the left, shows clickable numbered tabs in the center while locked, and **replaces the tabs with centered shortcut hints** whenever you enter an unlocked mode (`normal`, `pane`, `tab`, `scroll`, `session`, `resize`).

```text
[LOCK] [ Zuul ]                                [ 1 ] [ 2 ]                                [ 00:19 ]
[OPEN] [ Zuul ]   [ p  pane  t  tab  s  scroll  o  session  HJKL  resize  Ctrl q  quit  Esc  back ]   [ 00:19 ]
```

## Features

- **Pinned left block:** Colored Nerd Font mode badge + `#504945` session badge that never shifts when switching modes.
- **Dynamic center:**
  - **Locked mode:** Clickable 1-indexed tabs (active tab in Gruvbox yellow `#fabd2f`, plus a Nerd Font fullscreen indicator).
  - **Unlocked modes:** Centered `#504945` shortcut hint pill that replaces the tabs cleanly without adding a second status row.
- **Right block:** `HH:MM` clock with configurable UTC offset + optional battery command widget.
- **Responsive:** Gracefully clips the center block on narrow terminals without wrapping.
- **Lightweight:** Single ~1 MB WebAssembly binary built against `zellij-tile` `0.46.1`.

## Requirements

- **Zellij** `0.46+`
- A **Nerd Font** (e.g., `Hack Nerd Font Mono`) for the mode and fullscreen glyphs.

## Quick Start

### Option 1: Load directly from GitHub Releases

Add the plugin to your Zellij layout (`~/.config/zellij/layouts/default.kdl`):

```kdl
layout {
    default_tab_template {
        pane size=1 borderless=true {
            plugin location="https://github.com/magnuspedro/zellij-gruvbox-bar/releases/latest/download/gruvbox-bar.wasm" {
                tz_offset_minutes "-180"
            }
        }
        children
    }
}
```

### Option 2: Download locally (recommended for offline / instant startup)

```bash
mkdir -p ~/.config/zellij/plugins
curl -fsSL https://github.com/magnuspedro/zellij-gruvbox-bar/releases/latest/download/gruvbox-bar.wasm \
  -o ~/.config/zellij/plugins/gruvbox-bar.wasm
```

Then reference the local file in `~/.config/zellij/layouts/default.kdl`:

```kdl
layout {
    default_tab_template {
        pane size=1 borderless=true {
            plugin location="file:/home/<user>/.config/zellij/plugins/gruvbox-bar.wasm" {
                tz_offset_minutes "-180"
                // Optional: script outputting plain text or `#[fg=#rrggbb]text`
                // battery_command "/path/to/battery.sh"
            }
        }
        children
    }
}
```

Make sure `~/.config/zellij/config.kdl` sets:

```kdl
default_mode "locked"
default_layout "default"
```

On first launch, Zellij will ask to grant plugin permissions (`y` to allow):
- `ReadApplicationState` — read active mode, session name, and tab state
- `ChangeApplicationState` — switch tabs on mouse click
- `RunCommands` — only requested if `battery_command` is configured

Because the bar is only 1 row tall, you can also pre-authorize it in `~/.cache/zellij/permissions.kdl`:

```kdl
"/home/<user>/.config/zellij/plugins/gruvbox-bar.wasm" {
    ReadApplicationState
    ChangeApplicationState
    RunCommands
}
```

## Configuration Options

| Option | Default | Description |
|---|---|---|
| `tz_offset_minutes` | `"0"` | UTC offset in minutes for the clock (e.g. `"-180"` for UTC-3 / `America/Sao_Paulo`, `"-300"` for EST, `"60"` for CET). |
| `battery_command` | *(unset)* | Path to an executable polled every 30s. Plain stdout is rendered directly; tmux-style `#[fg=#rrggbb]text` prefix sets the foreground color. Empty output (e.g. on desktops) hides the battery segment. |

## Modes & Colors

| Mode | Badge Color | Nerd Font Glyph | Center Content |
|---|---|---|---|
| `Locked` | `#928374` | `nf-fa-lock` (`U+F023`) | Clickable numbered tabs |
| `Normal` | `#b8bb26` | `nf-fa-unlock` (`U+F09C`) | `p pane  t tab  s scroll  o session  HJKL resize  Ctrl q quit  Esc back` |
| `Pane` | `#83a598` | `nf-fa-columns` (`U+F0DB`) | `hjkl focus  n new  d down  r right  x close  f fullscreen  HJKL resize  Tab next` |
| `Tab` | `#d3869b` | `nf-fa-window_restore` (`U+F2D2`) | `hjkl switch  1-9 go to  n new  x close  r rename  Tab toggle` |
| `Scroll` | `#8ec07c` | `nf-fa-arrows_v` (`U+F07D`) | `j/k line  d/u half page  f search  e nvim  Esc back` |
| `Search` | `#8ec07c` | `nf-fa-arrows_v` (`U+F07D`) | `n/N next/prev  f new search  Esc back` |
| `Session` | `#fb4934` | `nf-fa-unlock` (`U+F09C`) | `d detach  w sessions` |
| `Resize` | `#b8bb26` | `nf-fa-unlock` (`U+F09C`) | `hjkl resize  +/- grow/shrink` |

## Build from Source

```bash
rustup target add wasm32-wasip1
cargo build --release --target wasm32-wasip1
```

The compiled plugin will be at `target/wasm32-wasip1/release/gruvbox-bar.wasm`.

## License

[GPL-3.0-or-later](LICENSE)
