use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};
use zellij_tile::prelude::*;

// Gruvbox Dark Medium palette
const BG_BAR: (u8, u8, u8) = (0x3c, 0x38, 0x36);  // #3c3836
const BG_PILL: (u8, u8, u8) = (0x50, 0x49, 0x45); // #504945
const FG_MAIN: (u8, u8, u8) = (0xeb, 0xdb, 0xb2); // #ebdbb2
const FG_DIM: (u8, u8, u8) = (0xa8, 0x99, 0x84);  // #a89984
const FG_DARK: (u8, u8, u8) = (0x28, 0x28, 0x28); // #282828
const YELLOW: (u8, u8, u8) = (0xfa, 0xbd, 0x2f);  // #fabd2f

const MODE_LOCKED_BG: (u8, u8, u8) = (0x92, 0x83, 0x74);  // #928374
const MODE_NORMAL_BG: (u8, u8, u8) = (0xb8, 0xbb, 0x26);  // #b8bb26
const MODE_PANE_BG: (u8, u8, u8) = (0x83, 0xa5, 0x98);    // #83a598
const MODE_TAB_BG: (u8, u8, u8) = (0xd3, 0x86, 0x9b);     // #d3869b
const MODE_SCROLL_BG: (u8, u8, u8) = (0x8e, 0xc0, 0x7c);  // #8ec07c
const MODE_SESSION_BG: (u8, u8, u8) = (0xfb, 0x49, 0x34); // #fb4934

#[derive(Default)]
struct State {
    mode: InputMode,
    session_name: String,
    tabs: Vec<TabInfo>,
    tab_hitboxes: Vec<(usize, usize, u32)>, // (start_col, end_col_excl, 1-based tab index)
    tz_offset_minutes: i64,
    battery_cmd: Option<String>,
    battery_text: String,
    battery_color: (u8, u8, u8),
    permissions_granted: bool,
    timer_ticks: u64,
}

register_plugin!(State);

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        self.mode = InputMode::Locked;
        self.tz_offset_minutes = configuration
            .get("tz_offset_minutes")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0);
        self.battery_cmd = configuration
            .get("battery_command")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self.battery_color = FG_MAIN;

        set_selectable(false);

        let mut perms = vec![
            PermissionType::ReadApplicationState,
            PermissionType::ChangeApplicationState,
        ];
        if self.battery_cmd.is_some() {
            perms.push(PermissionType::RunCommands);
        }
        request_permission(&perms);

        subscribe(&[
            EventType::ModeUpdate,
            EventType::TabUpdate,
            EventType::Mouse,
            EventType::Timer,
            EventType::RunCommandResult,
            EventType::PermissionRequestResult,
        ]);

        set_timeout(15.0);
    }

    fn update(&mut self, event: Event) -> bool {
        match event {
            Event::ModeUpdate(mode_info) => {
                self.mode = mode_info.mode;
                if let Some(name) = mode_info.session_name {
                    self.session_name = name;
                }
                true
            }
            Event::TabUpdate(tabs) => {
                self.tabs = tabs;
                true
            }
            Event::Mouse(Mouse::LeftClick(_row, col)) => {
                if self.mode == InputMode::Locked {
                    for &(start, end, tab_idx) in &self.tab_hitboxes {
                        if col >= start && col < end {
                            switch_tab_to(tab_idx);
                            break;
                        }
                    }
                }
                false
            }
            Event::PermissionRequestResult(PermissionStatus::Granted) => {
                self.permissions_granted = true;
                self.poll_battery();
                true
            }
            Event::Timer(_) => {
                self.timer_ticks += 1;
                if self.permissions_granted && self.timer_ticks % 2 == 0 {
                    self.poll_battery();
                }
                set_timeout(15.0);
                true
            }
            Event::RunCommandResult(Some(0), stdout, _stderr, ctx) => {
                if ctx.get("kind").map(|s| s.as_str()) == Some("battery") {
                    let raw = String::from_utf8_lossy(&stdout);
                    let (color, text) = parse_battery_output(raw.trim());
                    self.battery_color = color;
                    self.battery_text = text;
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn render(&mut self, _rows: usize, cols: usize) {
        if cols == 0 {
            return;
        }

        let (mode_bg, mode_icon) = mode_badge(self.mode);
        let session = if self.session_name.is_empty() {
            "zellij"
        } else {
            self.session_name.as_str()
        };

        let left_segments = vec![
            Seg::new(format!(" {} ", mode_icon), mode_bg, FG_DARK, true),
            Seg::new(format!(" {} ", session), BG_PILL, YELLOW, true),
        ];
        let left_w = segments_width(&left_segments);

        let time_str = current_hhmm(self.tz_offset_minutes);
        let mut right_segments = Vec::new();
        if self.battery_text.is_empty() {
            right_segments.push(Seg::new(format!(" {} ", time_str), BG_PILL, FG_MAIN, false));
        } else {
            right_segments.push(Seg::new(format!(" {} ", time_str), BG_PILL, FG_MAIN, false));
            right_segments.push(Seg::new(
                format!("{} ", self.battery_text),
                BG_PILL,
                self.battery_color,
                false,
            ));
        }
        let right_w = segments_width(&right_segments);

        self.tab_hitboxes.clear();
        let (center_segments, raw_tab_spans) = if self.mode == InputMode::Locked {
            build_tabs(&self.tabs)
        } else {
            (build_hints(self.mode), Vec::new())
        };
        let center_w = segments_width(&center_segments);

        let mut out = String::with_capacity(cols * 4);

        if left_w + right_w >= cols {
            render_clipped(&mut out, &left_segments, cols);
        } else {
            let avail_center = cols.saturating_sub(left_w + right_w + 2);
            if center_w == 0 || avail_center == 0 {
                render_segments(&mut out, &left_segments);
                push_bg_spaces(&mut out, cols - left_w - right_w);
                render_segments(&mut out, &right_segments);
            } else if center_w <= avail_center {
                let ideal_start = (cols.saturating_sub(center_w)) / 2;
                let min_start = left_w + 1;
                let max_start = cols - right_w - 1 - center_w;
                let center_start = ideal_start.max(min_start).min(max_start);

                for (rel_start, rel_end, tab_idx) in raw_tab_spans {
                    self.tab_hitboxes
                        .push((center_start + rel_start, center_start + rel_end, tab_idx));
                }

                render_segments(&mut out, &left_segments);
                push_bg_spaces(&mut out, center_start - left_w);
                render_segments(&mut out, &center_segments);
                push_bg_spaces(&mut out, cols - right_w - (center_start + center_w));
                render_segments(&mut out, &right_segments);
            } else {
                let center_start = left_w + 1;
                for (rel_start, rel_end, tab_idx) in raw_tab_spans {
                    if rel_start < avail_center {
                        let clipped_end = rel_end.min(avail_center);
                        self.tab_hitboxes
                            .push((center_start + rel_start, center_start + clipped_end, tab_idx));
                    }
                }

                render_segments(&mut out, &left_segments);
                push_bg_spaces(&mut out, 1);
                let written = render_clipped(&mut out, &center_segments, avail_center);
                push_bg_spaces(&mut out, cols - right_w - (center_start + written));
                render_segments(&mut out, &right_segments);
            }
        }

        out.push_str("\x1b[0m");
        print!("{}", out);
    }
}

impl State {
    fn poll_battery(&self) {
        if let Some(cmd) = &self.battery_cmd {
            let mut ctx = BTreeMap::new();
            ctx.insert("kind".to_string(), "battery".to_string());
            run_command(&[cmd.as_str()], ctx);
        }
    }
}

struct Seg {
    text: String,
    bg: (u8, u8, u8),
    fg: (u8, u8, u8),
    bold: bool,
}

impl Seg {
    fn new(text: String, bg: (u8, u8, u8), fg: (u8, u8, u8), bold: bool) -> Self {
        Self { text, bg, fg, bold }
    }

    fn width(&self) -> usize {
        self.text.chars().count()
    }
}

fn segments_width(segs: &[Seg]) -> usize {
    segs.iter().map(|s| s.width()).sum()
}

fn render_segments(out: &mut String, segs: &[Seg]) {
    for s in segs {
        write_style(out, s.bg, s.fg, s.bold);
        out.push_str(&s.text);
    }
}

fn render_clipped(out: &mut String, segs: &[Seg], max_cols: usize) -> usize {
    let mut used = 0;
    for s in segs {
        if used >= max_cols {
            break;
        }
        let rem = max_cols - used;
        let w = s.width();
        write_style(out, s.bg, s.fg, s.bold);
        if w <= rem {
            out.push_str(&s.text);
            used += w;
        } else {
            for ch in s.text.chars().take(rem) {
                out.push(ch);
            }
            used += rem;
            break;
        }
    }
    used
}

fn write_style(out: &mut String, bg: (u8, u8, u8), fg: (u8, u8, u8), bold: bool) {
    use std::fmt::Write;
    let weight = if bold { "1" } else { "22" };
    let _ = write!(
        out,
        "\x1b[{};38;2;{};{};{};48;2;{};{};{}m",
        weight, fg.0, fg.1, fg.2, bg.0, bg.1, bg.2
    );
}

fn push_bg_spaces(out: &mut String, count: usize) {
    if count == 0 {
        return;
    }
    write_style(out, BG_BAR, FG_MAIN, false);
    for _ in 0..count {
        out.push(' ');
    }
}

fn mode_badge(mode: InputMode) -> ((u8, u8, u8), &'static str) {
    match mode {
        InputMode::Locked => (MODE_LOCKED_BG, "\u{f023}"),
        InputMode::Pane | InputMode::RenamePane => (MODE_PANE_BG, "\u{f0db}"),
        InputMode::Tab | InputMode::RenameTab => (MODE_TAB_BG, "\u{f2d2}"),
        InputMode::Scroll | InputMode::Search | InputMode::EnterSearch => {
            (MODE_SCROLL_BG, "\u{f07d}")
        }
        InputMode::Session => (MODE_SESSION_BG, "\u{f09c}"),
        _ => (MODE_NORMAL_BG, "\u{f09c}"),
    }
}

fn build_tabs(tabs: &[TabInfo]) -> (Vec<Seg>, Vec<(usize, usize, u32)>) {
    let mut segs = Vec::new();
    let mut spans = Vec::new();
    let mut offset = 0;

    for (i, tab) in tabs.iter().enumerate() {
        if i > 0 {
            segs.push(Seg::new(" ".to_string(), BG_BAR, FG_MAIN, false));
            offset += 1;
        }
        let num = tab.position + 1;
        let label = if tab.is_fullscreen_active {
            format!(" {} \u{f0293} ", num)
        } else {
            format!(" {} ", num)
        };
        let w = label.chars().count();
        spans.push((offset, offset + w, num as u32));
        offset += w;

        if tab.active {
            segs.push(Seg::new(label, YELLOW, FG_DARK, true));
        } else {
            segs.push(Seg::new(label, BG_PILL, FG_MAIN, false));
        }
    }

    (segs, spans)
}

fn build_hints(mode: InputMode) -> Vec<Seg> {
    let pairs: &[(&str, &str)] = match mode {
        InputMode::Normal => &[
            ("p", "pane"),
            ("t", "tab"),
            ("s", "scroll"),
            ("o", "session"),
            ("HJKL", "resize"),
            ("Ctrl q", "quit"),
            ("Esc", "back"),
        ],
        InputMode::Pane => &[
            ("hjkl", "focus"),
            ("n", "new"),
            ("d", "down"),
            ("r", "right"),
            ("x", "close"),
            ("f", "fullscreen"),
            ("HJKL", "resize"),
            ("Tab", "next"),
        ],
        InputMode::Tab => &[
            ("hjkl", "switch"),
            ("1-9", "go to"),
            ("n", "new"),
            ("x", "close"),
            ("r", "rename"),
            ("Tab", "toggle"),
        ],
        InputMode::Scroll => &[
            ("j/k", "line"),
            ("d/u", "half page"),
            ("f", "search"),
            ("e", "nvim"),
            ("Esc", "back"),
        ],
        InputMode::Search => &[
            ("n/N", "next/prev"),
            ("f", "new search"),
            ("Esc", "back"),
        ],
        InputMode::EnterSearch => &[("Enter", "search"), ("Esc", "back")],
        InputMode::RenameTab => &[("Enter", "confirm"), ("Esc", "cancel")],
        InputMode::Session => &[("d", "detach"), ("w", "sessions")],
        InputMode::Resize => &[("hjkl", "resize"), ("+/-", "grow/shrink")],
        _ => &[("Esc", "back")],
    };

    let mut segs = Vec::with_capacity(pairs.len() * 2);
    for &(key, desc) in pairs {
        segs.push(Seg::new(format!(" {} ", key), BG_PILL, YELLOW, true));
        segs.push(Seg::new(format!(" {} ", desc), BG_PILL, FG_DIM, false));
    }
    segs
}

fn current_hhmm(tz_offset_minutes: i64) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let local = (secs + tz_offset_minutes * 60).rem_euclid(86400);
    let h = local / 3600;
    let m = (local % 3600) / 60;
    format!("{:02}:{:02}", h, m)
}

fn parse_battery_output(raw: &str) -> ((u8, u8, u8), String) {
    if raw.is_empty() {
        return (FG_MAIN, String::new());
    }
    // Supports tmux-style `#[fg=#rrggbb]text` or plain text
    if let Some(rest) = raw.strip_prefix("#[fg=#") {
        if rest.len() >= 7 && rest.as_bytes()[6] == b']' {
            if let Some(rgb) = parse_hex_rgb(&rest[..6]) {
                return (rgb, rest[7..].to_string());
            }
        }
    }
    (FG_MAIN, raw.to_string())
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}
