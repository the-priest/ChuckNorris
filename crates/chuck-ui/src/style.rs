//! Chuck's look, taken from its mark: a white gi and a black belt with a
//! gold line. Ink, cotton and one line of colour — dark or light, as you like.
//!
//! Every colour the window uses is named here once; the stylesheet is written
//! for a palette, and a palette is made from a ground (ink or cotton) and an
//! accent.

use chuck_store::Settings;
use gtk::{gdk, prelude::*};
use std::cell::{Cell, RefCell};

/// The colours a widget can ask for by name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    bg: &'static str,
    side: &'static str,
    surface: &'static str,
    surface2: &'static str,
    surface3: &'static str,
    line: &'static str,
    line2: &'static str,
    term: &'static str,
    ink: &'static str,
    body: &'static str,
    mute: &'static str,
    faint: &'static str,
    good: &'static str,
    bad: &'static str,
    warn: &'static str,
    accent: &'static str,
    accent_hi: &'static str,
    /// What is written on the accent.
    on_accent: &'static str,
}

const INK: Palette = Palette {
    dark: true, bg: "#151413", side: "#0F0E0E", surface: "#1D1B1A", surface2: "#262422", surface3: "#322F2C",
    line: "#2A2826", line2: "#3B3834", term: "#100F0E", ink: "#F5F2ED", body: "#D8D4CD", mute: "#A09A92", faint: "#7A746C",
    good: "#74C79B", bad: "#F0857A", warn: "#EF9A5A", accent: "#E0A43A", accent_hi: "#F0BD5E", on_accent: "#1A1408",
};
const COTTON: Palette = Palette {
    dark: false, bg: "#FCFCFB", side: "#F3F2F0", surface: "#FFFFFF", surface2: "#F0EEEA", surface3: "#E5E2DC",
    line: "#E6E3DD", line2: "#D2CDC4", term: "#F6F5F2", ink: "#1C1A17", body: "#35322D", mute: "#69645C", faint: "#8A857C",
    good: "#19784B", bad: "#BE3A2B", warn: "#A9530D", accent: "#B47B0F", accent_hi: "#8A5B05", on_accent: "#FFFFFF",
};

/// (setting, its name, on ink: the accent and its brighter self and what is
/// written on it, on cotton: the same)
type Accent = (&'static str, &'static str, [&'static str; 3], [&'static str; 3]);
pub const ACCENTS: &[Accent] = &[
    ("gold", "Gold", ["#E0A43A", "#F0BD5E", "#1A1408"], ["#B47B0F", "#8A5B05", "#FFFFFF"]),
    ("violet", "Violet", ["#8B6CF0", "#B5A0FF", "#FFFFFF"], ["#6D4AE0", "#5634C4", "#FFFFFF"]),
    ("blue", "Blue", ["#4F8FEA", "#8AB6F8", "#0B1626"], ["#2A6BC9", "#1C53A3", "#FFFFFF"]),
    ("green", "Green", ["#4FB286", "#7FD3AC", "#08170F"], ["#1F8159", "#136344", "#FFFFFF"]),
    ("red", "Red", ["#E5695B", "#F79A8E", "#210A07"], ["#C0402F", "#9C2E20", "#FFFFFF"]),
];
pub const LOOKS: &[(&str, &str)] = &[("dark", "Dark"), ("light", "Light"), ("system", "Same as the desktop")];

impl Palette {
    pub fn of(dark: bool, accent: &str) -> Palette {
        let a = ACCENTS.iter().find(|a| a.0 == accent).unwrap_or(&ACCENTS[0]);
        let ([accent, accent_hi, on_accent], ground) = if dark { (a.2, INK) } else { (a.3, COTTON) };
        Palette { accent, accent_hi, on_accent, ..ground }
    }

    fn names(&self) -> [(&'static str, &'static str); 17] {
        [("bg", self.bg), ("side", self.side), ("surface", self.surface), ("surface2", self.surface2), ("surface3", self.surface3),
         ("line", self.line), ("line2", self.line2), ("term", self.term), ("ink", self.ink), ("body", self.body),
         ("mute", self.mute), ("faint", self.faint), ("good", self.good), ("bad", self.bad), ("warn", self.warn),
         ("accent", self.accent), ("accent_hi", self.accent_hi)]
    }

    /// The whole stylesheet in these colours.
    pub fn css(&self) -> String {
        let mut s = String::with_capacity(RULES.len() + 3000);
        for (name, c) in self.names() {
            s.push_str(&format!("@define-color {name} {c};\n"));
        }
        s.push_str(&format!("@define-color on_accent {};\n@define-color accent_bg alpha({}, {});\n", self.on_accent, self.accent,
                            if self.dark { "0.14" } else { "0.12" }));
        // what is pressed in, and what stands out of it
        s.push_str(if self.dark { "@define-color sunk rgba(0,0,0,0.26);\n@define-color raised #3A3734;\n" }
                   else { "@define-color sunk rgba(50,40,20,0.075);\n@define-color raised #FFFFFF;\n" });
        s.push_str(&format!("@define-color shade {};\n", if self.dark { "rgba(0,0,0,0.42)" } else { "rgba(60,50,30,0.13)" }));
        // the light that falls on an upper edge
        s.push_str(&format!("@define-color gleam {};\n", if self.dark { "rgba(255,255,255,0.055)" } else { "rgba(255,255,255,0.85)" }));
        for (theirs, ours) in [("window_bg_color", self.bg), ("window_fg_color", self.body), ("view_bg_color", self.surface),
                               ("view_fg_color", self.body), ("headerbar_bg_color", self.bg), ("headerbar_fg_color", self.body),
                               ("headerbar_border_color", self.line), ("headerbar_backdrop_color", self.bg),
                               ("card_bg_color", self.surface), ("card_fg_color", self.body),
                               ("dialog_bg_color", if self.dark { self.surface } else { self.bg }), ("dialog_fg_color", self.body),
                               ("popover_bg_color", self.surface), ("popover_fg_color", self.body),
                               ("sidebar_bg_color", self.side), ("sidebar_fg_color", self.body), ("sidebar_backdrop_color", self.side),
                               ("accent_bg_color", self.accent), ("accent_fg_color", self.on_accent), ("accent_color", self.accent_hi)] {
            s.push_str(&format!("@define-color {theirs} {ours};\n"));
        }
        for a in ACCENTS {
            s.push_str(&format!(".swatch-{} {{ background-color: {}; background-image: none; }}\n", a.0, if self.dark { a.2[0] } else { a.3[0] }));
        }
        s.push_str(RULES);
        s
    }
}

/// `#RRGGBB` as cairo takes it.
fn rgb(hex: &str) -> (f64, f64, f64) {
    let at = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) as f64 / 255.0;
    (at(1), at(3), at(5))
}

thread_local! {
    static PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
    static NOW: Cell<Palette> = const { Cell::new(INK) };
}

pub fn is_dark() -> bool {
    NOW.with(|n| n.get()).dark
}

/// What a word in a block of code is written in, as Pango takes it.
pub fn code_colour(k: crate::code::Kind) -> (u16, u16, u16) {
    use crate::code::Kind::*;
    let dark = is_dark();
    let hex = match (k, dark) {
        (Word, true) => "#C9A6F5", (Word, false) => "#7C3AB8",
        (Text | Came, true) => "#8CCFA3", (Text | Came, false) => "#19784B",
        (Number, true) => "#EFA36B", (Number, false) => "#A9530D",
        (Remark, true) => "#857E75", (Remark, false) => "#827C73",
        (Name, true) => "#8CB8F2", (Name, false) => "#1F58B0",
        (Went, true) => "#F0857A", (Went, false) => "#BE3A2B",
    };
    let at = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) as u16 * 257;
    (at(1), at(3), at(5))
}

/// (the leading edge, the crest, the wake) of the ripple behind the first
/// screen, in the colours in use.
pub fn ripple() -> [(f64, f64, f64); 3] {
    let p = NOW.with(|n| n.get());
    [rgb(p.ink), rgb(p.accent), rgb(p.faint)]
}

/// What stands over the window where nothing can be seen through.
const SOLID: &str = "
popover > contents, popover.menu > contents, popover.suggest-pop > contents { margin: 0; border-radius: 0; box-shadow: none; }
tooltip, tooltip.background { border-radius: 0; box-shadow: none; margin: 0; }
";

/// Put the look the settings ask for on the window; follows the desktop when
/// asked to. Call again when a setting changed.
pub fn apply() {
    crate::motion::look_changes();
    let s = Settings::load();
    let m = adw::StyleManager::default();
    m.set_color_scheme(match s.str("look").unwrap_or("dark") {
        "light" => adw::ColorScheme::ForceLight,
        "system" => adw::ColorScheme::Default,
        _ => adw::ColorScheme::ForceDark,
    });
    let first = PROVIDER.with(|p| p.borrow().is_none());
    if first {
        let provider = gtk::CssProvider::new();
        if let Some(d) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(&d, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
            d.connect_composited_notify(|_| paint());
        }
        PROVIDER.with(|p| *p.borrow_mut() = Some(provider));
        m.connect_dark_notify(|_| paint());
        if let Some(s) = gtk::Settings::default() {
            // (Tab goes through the texts of a conversation, and left each one marked)
            s.set_gtk_label_select_on_focus(false);
            s.connect_gtk_xft_dpi_notify(|_| paint());
        }
    }
    paint();
}

fn paint() {
    let s = Settings::load();
    let p = Palette::of(adw::StyleManager::default().is_dark(), s.str("accent").unwrap_or("gold"));
    NOW.with(|n| n.set(p));
    // the desktop's own text size counts too: 96 dots an inch is the usual one
    let dots = gtk::Settings::default().map_or(-1, |s| s.gtk_xft_dpi());
    let desktop = if dots > 0 { (dots as f64 / (96.0 * 1024.0)).clamp(0.75, 3.0) } else { 1.0 };
    let mut css = sized(&p.css(), text_size(&s) as f64 / 100.0 * desktop);
    PROVIDER.with(|x| {
        if let Some(x) = x.borrow().as_ref() {
            // (on a desktop that can't show anything see-through, a shadow and round corners are black)
            if gdk::Display::default().is_some_and(|d| !d.is_composited()) {
                css.push_str(SOLID);
            }
            x.load_from_string(&css);
        }
    });
}

pub const SIZES: (i64, i64) = (80, 160);

/// How big text is, in hundredths of its usual size.
pub fn text_size(s: &Settings) -> i64 {
    (s.num("text_size", 100.0, SIZES.0 as f64, SIZES.1 as f64)) as i64
}

/// Bigger or smaller text, by so much; back to the usual size with nothing.
pub fn resize_text(by: Option<i64>) -> i64 {
    let mut s = Settings::load();
    let to = by.map_or(100, |by| (text_size(&s) + by).clamp(SIZES.0, SIZES.1));
    s.set("text_size", to.into());
    let _ = s.save();
    paint();
    to
}

/// The stylesheet with every size of text times `by`; the icons beside it grow too, by half as much, and what is a button by
/// itself (an icon on its squircle) a little.
fn sized(css: &str, by: f64) -> String {
    if (by - 1.0).abs() < 0.001 {
        return css.into();
    }
    let icons = |n: f64| (n * (1.0 + (by - 1.0) * if n > 24.0 { 0.15 } else { 0.5 })).round();
    let css = times(css, "font-size: ", |n| (n * by * 100.0).round() / 100.0);
    let mut css = times(&css, "-gtk-icon-size: ", icons);
    // (those no rule names are 16; the window's own buttons stay as the desktop has them)
    css.push_str(&format!("window, .main-window, popover {{ -gtk-icon-size: {}px; }}\nwindowcontrols {{ -gtk-icon-size: 16px; }}\n", icons(16.0)));
    css
}

/// Every `name`'s number of pixels, changed.
fn times(css: &str, name: &str, to: impl Fn(f64) -> f64) -> String {
    let mut out = String::with_capacity(css.len() + 400);
    let mut parts = css.split(name);
    out.push_str(parts.next().unwrap_or_default());
    for p in parts {
        out.push_str(name);
        match p.split_once("px").and_then(|(n, rest)| Some((n.parse::<f64>().ok()?, rest))) {
            Some((n, rest)) => out.push_str(&format!("{}px{rest}", to(n))),
            None => out.push_str(p),
        }
    }
    out
}

/// A little window in a look, to choose it by: dark, light, or half of each.
pub fn sample(look: &'static str) -> gtk::DrawingArea {
    use gtk::prelude::*;
    // (132 wide where there is room; in a narrow window all of it gets smaller)
    let a = gtk::DrawingArea::builder().content_width(76).content_height(84).hexpand(true).build();
    a.set_draw_func(move |a, cr, room, _| {
        let (w, h) = (132.0, 84.0);
        let by = (room as f64 / w).min(1.0);
        cr.translate((room as f64 - w * by) / 2.0, h * (1.0 - by) / 2.0);
        cr.scale(by, by);
        let accent = Settings::load().str("accent").unwrap_or("gold").to_string();
        let round = |x: f64, y: f64, w: f64, h: f64, r: f64| {
            let q = std::f64::consts::FRAC_PI_2;
            cr.new_sub_path();
            cr.arc(x + w - r, y + r, r, -q, 0.0);
            cr.arc(x + w - r, y + h - r, r, 0.0, q);
            cr.arc(x + r, y + h - r, r, q, 2.0 * q);
            cr.arc(x + r, y + r, r, 2.0 * q, 3.0 * q);
            cr.close_path();
        };
        let halves: &[(bool, f64, f64)] = match look { "dark" => &[(true, 0.0, 1.0)], "light" => &[(false, 0.0, 1.0)], _ => &[(false, 0.0, 0.5), (true, 0.5, 1.0)] };
        for (dark, from, to) in halves {
            let p = Palette::of(*dark, &accent);
            let set = |hex: &str| { let (r, g, b) = rgb(hex); cr.set_source_rgb(r, g, b) };
            let _ = cr.save();
            cr.rectangle(w * from, 0.0, w * (to - from), h);
            cr.clip();
            round(0.0, 0.0, w, h, 8.0);
            cr.clip();
            for (hex, x, y, bw, bh, r) in [(p.bg, 0.0, 0.0, w, h, 0.0), (p.side, 0.0, 0.0, 32.0, h, 0.0),
                (p.surface3, 6.0, 9.0, 20.0, 5.0, 2.5), (p.surface3, 6.0, 20.0, 14.0, 4.0, 2.0), (p.surface3, 6.0, 29.0, 18.0, 4.0, 2.0),
                (p.surface3, w - 52.0, 10.0, 42.0, 11.0, 5.0), (p.mute, 42.0, 30.0, 58.0, 4.0, 2.0), (p.mute, 42.0, 39.0, 72.0, 4.0, 2.0), (p.mute, 42.0, 48.0, 36.0, 4.0, 2.0),
                (p.surface2, 42.0, h - 21.0, w - 52.0, 13.0, 5.0), (p.accent, w - 20.0, h - 18.0, 7.0, 7.0, 3.5)] {
                set(hex);
                if r > 0.0 { round(x, y, bw, bh, r) } else { cr.rectangle(x, y, bw, bh) }
                let _ = cr.fill();
            }
            let _ = cr.restore();
        }
        // an edge, so that it is seen on its own ground
        let c = a.color();
        cr.set_source_rgba(c.red() as f64, c.green() as f64, c.blue() as f64, 0.16);
        cr.set_line_width(1.0);
        round(0.5, 0.5, w - 1.0, h - 1.0, 8.0);
        let _ = cr.stroke();
    });
    a
}

const RULES: &str = r#"
window, .main-window { background-color: @bg; color: @body; }
/* (a newer GTK gives what pops up the desktop's own typeface again) */
window, .main-window, popover, tooltip { font-family: "Inter Variable", "Inter", "Adwaita Sans", "Cantarell", "Noto Sans", system-ui, sans-serif; }
window, .main-window, popover { font-size: 14.5px; }
/* (libadwaita has these in points, which would stay as they are when text gets bigger) */
.heading, .body { font-size: 14.5px; }
.caption, .caption-heading { font-size: 12px; }
.title-1 { font-size: 26px; }
.title-2, .title-3 { font-size: 20px; }
.title-4 { font-size: 17px; }
headerbar { background: transparent; border: none; box-shadow: none; min-height: 48px; padding: 0 8px; }
.top-bar, toolbarview > .top-bar { background: transparent; box-shadow: none; }
scrollbar { background: transparent; border: none; }
scrollbar slider { background-color: alpha(@ink, 0.18); min-width: 6px; min-height: 6px; }
scrollbar slider:hover { background-color: alpha(@ink, 0.34); }
button:focus-visible, .chip-btn > button:focus-visible, entry:focus-within { outline: 2px solid alpha(@accent, 0.75); outline-offset: 1px; }
list.boxed-list > row:focus-visible { border-radius: 12px; outline-offset: -3px; }
entry:focus-within, .chat-open:focus-visible, .side-row:focus-visible, .vitals:focus-visible, .fresh:focus-visible, .menu-row:focus-visible { outline-offset: -2px; }
/* what can be pressed changes softly, and gives under the finger: what is on it does, its edge stays where the pointer found it */
button { transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease, box-shadow 140ms ease, opacity 140ms ease; }
button > * { transition: transform 170ms cubic-bezier(0.2, 0.9, 0.3, 1.2); }
button.pill-sm:active > *, button.card-btn:active > *, button.suggested-action:active > *, button.destructive-action:active > *, button.talkbtn:active > *, button.jump-btn:active > *, button.code-copy:active > * { transform: scale(0.95); transition-duration: 60ms; }
button.tile:active > *, .viewer-btn:active > * { transform: scale(0.9); transition-duration: 60ms; }
button.side-row:active > *, button.menu-row:active > *, button.chat-open:active > *, button.ask-option:active > *, button.vitals:active > *, button.fresh:active > *, .chip-btn > button:active > * { transform: scale(0.985); transition-duration: 60ms; }
button.suggested-action { background-color: @accent; color: @on_accent; background-image: linear-gradient(to bottom, rgba(255,255,255,0.13), rgba(255,255,255,0)); box-shadow: inset 0 1px 0 rgba(255,255,255,0.16), 0 1px 2px @shade; }
button.suggested-action:hover { background-color: @accent_hi; background-image: linear-gradient(to bottom, rgba(255,255,255,0.13), rgba(255,255,255,0)); }
button.suggested-action:disabled { background-color: @surface3; background-image: none; box-shadow: none; color: @mute; opacity: 1; }
button.destructive-action { background-color: @bad; color: @bg; background-image: linear-gradient(to bottom, rgba(255,255,255,0.13), rgba(255,255,255,0)); box-shadow: inset 0 1px 0 rgba(255,255,255,0.16), 0 1px 2px @shade; }
/* The small windows that ask something: buttons like everywhere else, also where the system still draws a bar of two halves.
   (libadwaita calls the one that is meant .suggested up to 1.5, and .suggested-action after that) */
dialog.alert sheet { border-radius: 18px; }
dialog.alert .message-area { padding: 28px 24px 14px 24px; }
dialog.alert .message-area > .heading-bin, dialog.alert .message-area > .body, dialog.alert .message-area > .child { padding-left: 0; padding-right: 0; }
dialog.alert .message-area.has-heading.has-body { border-spacing: 12px; }
dialog.alert entry { min-height: 40px; padding: 0 12px; border-radius: 11px; background-color: alpha(@ink, 0.045); border: none; box-shadow: none; }
dialog.alert list.boxed-list { background-color: alpha(@ink, 0.045); box-shadow: none; }
dialog.alert .response-area { padding: 6px 20px 20px 20px; border-spacing: 10px; }
dialog.alert .response-area.compact > button { margin: 0; }
dialog.alert box > separator, dialog.alert .response-area > separator { background: none; min-width: 10px; min-height: 10px; }
dialog.alert box > separator { min-height: 0; margin: 0; }
dialog.alert .response-area > button { margin: 0; padding: 9px 16px; min-height: 22px; border-radius: 11px; background-color: @surface2; color: @ink; font-weight: 600; }
dialog.alert .response-area > button:hover { background-color: @surface3; }
dialog.alert .response-area > button.suggested, dialog.alert .response-area > button.suggested-action { background-color: @accent; color: @on_accent; background-image: linear-gradient(to bottom, rgba(255,255,255,0.13), rgba(255,255,255,0)); box-shadow: inset 0 1px 0 rgba(255,255,255,0.16), 0 1px 2px @shade; }
dialog.alert .response-area > button.suggested:hover, dialog.alert .response-area > button.suggested-action:hover { background-color: @accent_hi; }
dialog.alert .response-area > button.destructive, dialog.alert .response-area > button.destructive-action { background-color: @bad; color: @bg; background-image: linear-gradient(to bottom, rgba(255,255,255,0.13), rgba(255,255,255,0)); box-shadow: inset 0 1px 0 rgba(255,255,255,0.16), 0 1px 2px @shade; }
dialog.alert .response-area > button:disabled { background-color: @surface2; background-image: none; box-shadow: none; color: @mute; opacity: 0.75; }
dialog.alert .response-area > button:active > * { transform: scale(0.95); transition-duration: 60ms; }
/* the mark behind what is chosen (motion.rs draws it, in this colour) */
marked { color: alpha(@ink, 0.085); }
.has-mark > row:selected, .has-mark > row:selected:hover { background-color: transparent; }
/* the light that passes over what is at work */
lit { color: @accent_hi; }
.melts { background-color: @bg; }

.app-name { font-weight: 700; color: @ink; font-size: 15px; }
.sub      { color: @mute; font-size: 12.5px; }
/* an icon on its squircle, which it draws itself, in the colour called "success" here */
button.tile, button.tile:hover, button.tile:active, button.tile:checked { background: none; box-shadow: none; border: none; padding: 0; min-width: 0; min-height: 0; border-radius: 12px; }
/* (its colour comes from the button, which changes softly by itself: twice over, it would lag behind) */
.tile image, image.tile { transition: -gtk-icon-palette 140ms ease, transform 170ms cubic-bezier(0.2, 0.9, 0.3, 1.2); }
.headerbtn { color: @mute; }
.headerbtn image { -gtk-icon-size: 34px; -gtk-icon-palette: success alpha(@ink, 0); }
.headerbtn:hover, .headerbtn:checked { color: @ink; }
.headerbtn:hover image, .headerbtn:checked image { -gtk-icon-palette: success alpha(@ink, 0.08); }
.headerbtn:active image { -gtk-icon-palette: success alpha(@ink, 0.14); }
/* (a side that is open says so by its own icon) */
.headerbtn:checked:not(:hover) image { -gtk-icon-palette: success alpha(@ink, 0); }
.speaking-on:checked { color: @accent_hi; }
/* (there when they are wanted: three filled squares in the corner draw the eye all day) */
windowcontrols > button > image { border-radius: 9px; background-color: transparent; color: @mute; transition: background-color 140ms ease, color 140ms ease; }
windowcontrols > button:hover > image { background-color: alpha(@ink, 0.08); color: @ink; }
windowcontrols > button:active > image { background-color: alpha(@ink, 0.14); }
windowcontrols > button.close:hover > image { background-color: @bad; color: @bg; }
.meter { color: @mute; font-size: 12.5px; padding: 0 8px; font-feature-settings: "tnum"; }

/* the left side */
.chats, .chats > * { background-color: @side; }
.sidebar-pane { background-color: @side; border: none; }
.side-row { border-radius: 10px; padding: 8px 10px; min-height: 20px; font-weight: 500; font-size: 13.5px; color: @body;
            background: transparent; box-shadow: none; border: none; }
.side-row:hover { background-color: alpha(@ink, 0.06); color: @ink; }
.side-row:disabled, .headerbtn:disabled, .chip-btn > button:disabled { filter: none; opacity: 0.5; }
.chip-btn:disabled { filter: none; opacity: 1; }
.side-row image { color: @mute; }
.side-key { color: @faint; font-size: 11.5px; font-weight: 400; }

/* settings: the pages down the side */
.set-side { background-color: @side; border-right: 1px solid @line; }
.set-side toolbarview, .set-page toolbarview, .set-side toolbarview > .top-bar, .set-page toolbarview > .top-bar { background: transparent; box-shadow: none; }
.set-pages { padding: 4px 8px; background: transparent; }
.set-pages > row { border-radius: 10px; min-height: 0; padding: 9px 10px; margin: 1px 0; font-weight: 500; font-size: 13.5px; color: @body; }
.set-pages > row image { color: @mute; -gtk-icon-size: 16px; }
.set-pages > row:hover { background-color: alpha(@ink, 0.05); }
.set-pages > row:selected { color: @ink; }
.set-pages > row:selected image { color: @accent_hi; }

/* (a heading without words under it stands as high as one with them) */
.set-page preferencesgroup > box > .header.single-line { min-height: 0; margin-bottom: 9px; }
.set-page row .edit-icon { min-width: 16px; min-height: 16px; padding: 9px; }
.set-page row > box.header > .suffixes { margin-left: 12px; }

/* a dialog stands in one soft shadow, as a menu does */
sheet { box-shadow: 0 14px 44px @shade, 0 0 0 1px @line2; }
.drawn-by-hand sheet { box-shadow: 0 2px 8px 1px @shade, 0 0 0 1px @line2; }

/* every command, found by typing */
.palette-entry { background: transparent; border: none; box-shadow: none; border-radius: 0; border-bottom: 1px solid @line; min-height: 56px; padding: 0 20px; font-size: 16px; color: @ink; }
.palette-entry:focus-within { outline: none; }
.palette-entry > image { color: @mute; margin-right: 6px; }
.palette-list { background: transparent; padding: 8px; }
.palette-list > row { border-radius: 10px; padding: 0; min-height: 0; background: transparent; }
.suggest-pop > contents { padding: 6px; border-radius: 14px; border: 1px solid @line2; background-color: @surface; box-shadow: 0 14px 40px @shade; }
.suggest, .suggest > row { background: none; }
.suggest > row { padding: 0; border-radius: 9px; }
.suggest > row:hover { background-color: alpha(@ink, 0.04); }
.suggest-row { padding: 6px 10px 6px 6px; }
.suggest-what { color: @mute; font-size: 13px; }
.suggest-icon { color: @mute; }
.suggest > row:selected .suggest-icon { color: @accent; }
.suggest-file { color: @ink; }
.suggest > row:selected .suggest-what { color: @body; }
.skill-sheet { padding: 6px 28px 32px; }
.skill-about { color: @ink; font-size: 15px; }
.skill-from { color: @mute; font-size: 12.5px; }
.risk-grave { color: @bad; }
.runs { color: @good; }
.link-on { color: @good; -gtk-icon-size: 18px; }
.link-off { color: @warn; -gtk-icon-size: 18px; }
.palette-row { padding: 9px 12px; border-radius: 10px; }
.palette-row image { color: @mute; -gtk-icon-size: 16px; }
.palette-list > row:hover .palette-row { background-color: alpha(@ink, 0.04); }
.palette-list > row:selected { outline: none; }
.palette-list > row:selected .palette-row, .palette-list > row:selected:hover .palette-row { background-color: transparent; }
.palette-list > row:selected .palette-row image { color: @accent_hi; }
.palette-title { color: @ink; font-size: 14.5px; }
.palette-group { color: @faint; font-size: 12.5px; }
.palette-head { color: @faint; font-size: 12px; font-weight: 600; padding: 12px 12px 5px 12px; }
.palette-list > row:first-child .palette-head { padding-top: 4px; }
.cmd { font-family: "JetBrains Mono", "Adwaita Mono", "Fira Code", "DejaVu Sans Mono", monospace; font-size: 12.5px; color: @body; background-color: alpha(@ink, 0.07); border-radius: 6px; padding: 3px 8px; }
.key { color: @mute; font-size: 11.5px; font-weight: 500; background-color: alpha(@ink, 0.07); border-radius: 6px; padding: 2px 7px; }
.find-skill, .menu-find, .chats entry { background-color: alpha(@ink, 0.05); border-radius: 10px; border: none; box-shadow: none; min-height: 34px; font-size: 13px; }
.side-head { color: @faint; font-size: 12px; font-weight: 600; margin: 14px 10px 4px 10px; }
.chat-row { border-radius: 10px; transition: background-color 120ms ease; }
.chat-row:hover { background-color: alpha(@ink, 0.05); }
.chat-current:hover { background-color: alpha(@ink, 0.03); }
.chat-open { padding: 7px 10px; border-radius: 10px; font-weight: 400; background: transparent; box-shadow: none; }
.chat-title { color: @body; font-size: 13.5px; }
.chat-current .chat-title { color: @ink; font-weight: 600; }
.chat-dot { min-width: 8px; min-height: 8px; border-radius: 4px; margin-right: 3px; transition: opacity 120ms ease; }
.spend-bars { color: @accent; }
.dot-works { background-color: @accent_color; animation: breathe 1.6s ease-in-out infinite alternate; }
.dot-new { background-color: @good; }
@keyframes arrives-a { from { opacity: 0; transform: translateY(9px); } to { opacity: 1; transform: none; } }
@keyframes arrives-b { from { opacity: 0; transform: translateY(9px); } to { opacity: 1; transform: none; } }
.arrives-a { animation: arrives-a 300ms cubic-bezier(0.2, 0.8, 0.2, 1); }
.arrives-b { animation: arrives-b 300ms cubic-bezier(0.2, 0.8, 0.2, 1); }
/* (the same for what is very tall: that isn't to be see-through, see `glide::grows`) */
@keyframes comes-a { from { transform: translateY(9px); } to { transform: none; } }
@keyframes comes-b { from { transform: translateY(9px); } to { transform: none; } }
.comes-a { animation: comes-a 300ms cubic-bezier(0.2, 0.8, 0.2, 1); }
.comes-b { animation: comes-b 300ms cubic-bezier(0.2, 0.8, 0.2, 1); }
/* (a card is there, and then what kind it is) */
.card.arrives-a > .card-head > .card-icon, .card.arrives-b > .card-head > .card-icon { animation: pops 420ms cubic-bezier(0.2, 0.9, 0.3, 1.25) 130ms both; }
@keyframes pops { from { transform: scale(0.4); opacity: 0; } 55% { transform: scale(1.14); opacity: 1; } to { transform: none; opacity: 1; } }
/* (the first screen: one after the other) */
@keyframes rise { from { opacity: 0; transform: translateY(14px); } to { opacity: 1; transform: none; } }
.rise-1 { animation: rise 520ms cubic-bezier(0.2, 0.8, 0.2, 1) 30ms both; }
.rise-2 { animation: rise 520ms cubic-bezier(0.2, 0.8, 0.2, 1) 90ms both; }
.rise-3 { animation: rise 520ms cubic-bezier(0.2, 0.8, 0.2, 1) 150ms both; }
.rise-4 { animation: rise 520ms cubic-bezier(0.2, 0.8, 0.2, 1) 210ms both; }
@keyframes breathe { from { opacity: 0.35; } to { opacity: 1; } }
.chat-asks { color: @warn; font-size: 11px; font-weight: 600; }
.chat-paused { color: @faint; font-size: 11px; }
.chat-row:hover .chat-asks, .chat-row:hover .chat-paused, .chat-row:hover .chat-dot { opacity: 0; animation: none; }
.wants-you { color: @warn; }
.chat-del { opacity: 0; min-width: 26px; min-height: 26px; padding: 2px; margin-right: 4px; color: @mute; }
.chat-row:hover .chat-del, .chat-del:focus-visible { opacity: 1; background-color: @surface3; }
.chat-del:hover { opacity: 1; color: @bad; }
.fresh { border-radius: 12px; padding: 10px 12px; background-color: @accent_bg; box-shadow: none; border: none; font-weight: 400; }
.fresh:hover { background-color: alpha(@accent, 0.24); }
.fresh-icon, .fresh spinner { color: @accent_hi; }
.fresh-name { color: @ink; font-size: 13.5px; font-weight: 600; }
.fresh-sub { color: @mute; font-size: 12px; }
toast button { border-radius: 9px; }
.over-talk > toast { margin-bottom: 142px; }
toast { background-color: @surface3; color: @ink; border-radius: 13px; border: 1px solid @line2; box-shadow: 0 10px 30px @shade; }
.vitals { border-radius: 12px; padding: 10px 12px; background-color: alpha(@ink, 0.045); box-shadow: none; border: none; font-weight: 400; }
.vitals:hover { background-color: alpha(@ink, 0.08); }
.vitals-name { color: @ink; font-size: 13px; font-weight: 600; }
.vitals-said { color: @mute; font-size: 12px; }
.vitals-said.said-bad { color: @bad; }
.vitals-said.said-warn { color: @warn; }
.vital-name, .vital-value { color: @mute; font-size: 12px; font-feature-settings: "tnum"; }
.belt, .belt trough { min-width: 40px; }
.belt trough { min-height: 4px; border-radius: 99px; background-color: alpha(@ink, 0.12); border: none; }
.belt progress { min-height: 4px; border-radius: 99px; background-color: alpha(@ink, 0.62); border: none; }
.belt.full progress { background-color: @warn; }
.belt.gold progress { background-color: @accent; }

/* the conversation */
.chat-scroll, .chat-scroll > viewport { background-color: @bg; }
/* (what goes on up there or down there fades out: it isn't cut) */
.chat-scroll > undershoot.top, .fades > undershoot.top { background: linear-gradient(to bottom, @bg, alpha(@bg, 0) 26px); }
.chat-scroll > undershoot.bottom, .fades > undershoot.bottom { background: linear-gradient(to top, @bg, alpha(@bg, 0) 26px); }
.fades-side > undershoot.top { background: linear-gradient(to bottom, @side, alpha(@side, 0) 22px); }
.fades-side > undershoot.bottom { background: linear-gradient(to top, @side, alpha(@side, 0) 22px); }
.fades-dialog > undershoot.top, preferencespage > scrolledwindow > undershoot.top { background: linear-gradient(to bottom, @dialog_bg_color, alpha(@dialog_bg_color, 0) 22px); }
.fades-dialog > undershoot.bottom, preferencespage > scrolledwindow > undershoot.bottom { background: linear-gradient(to top, @dialog_bg_color, alpha(@dialog_bg_color, 0) 22px); }
.user-row { margin-top: 26px; }
.bot-row  { margin-top: 16px; }
.user-bubble { background-color: @surface2; border-radius: 18px 18px 6px 18px; padding: 11px 16px; }
.user-bubble .prose { color: @ink; line-height: 1.12; }
.yours-more { min-height: 24px; padding: 0 8px; margin: 6px 0 -3px -8px; color: @mute; font-size: 13px; font-weight: 500; border-radius: 8px; }
.yours-more:hover { color: @ink; }
.prose  { color: @body; font-size: 15px; line-height: 1.27; }
.prose link, .menu-sub link, .research-head link { color: @accent_hi; text-decoration-color: mix(@bg, @accent_hi, 0.42); }
.prose link:hover, .menu-sub link:hover, .research-head link:hover { text-decoration-color: @accent_hi; }
words   { color: alpha(@ink, 0.085); }
.md-h   { color: @ink; }
.md-done { color: @good; -gtk-icon-size: 17px; margin-top: 2px; }
.md-open { color: @faint; -gtk-icon-size: 17px; margin-top: 2px; }
.quote  { border-left: 3px solid @line2; padding: 2px 0 2px 14px; }
.quote label { color: @mute; }
.md-rule { background-color: @line; min-height: 1px; }
.row-tools button { min-height: 26px; min-width: 26px; padding: 0; opacity: 0; color: @mute; background: transparent; box-shadow: none; }
.card .row-tools button { opacity: 0.55; }
.under-answer button { opacity: 0.7; }
.card:hover .row-tools button, .user-row:hover .row-tools button, .row-tools button:focus-visible { opacity: 0.85; }
.row-tools button:hover, .row-tools button.reading { opacity: 1; color: @ink; }
.row-tools button.reading { color: @accent_hi; }

.under-answer { margin: 6px 0 0 -6px; }
.foot-took { color: @faint; font-size: 12.5px; margin-left: 6px; font-feature-settings: "tnum"; }

.lane     { margin-top: 10px; }
.work-in  { margin: 4px 0 4px 5px; padding: 2px 0 6px 16px; border-left: 2px solid @line; }
.work-said { margin: 10px 0 6px 0; }
.work-said .prose { color: @mute; font-size: 14px; }
.did      { border-radius: 8px; padding: 3px 8px; margin-left: -8px; }
button.did { background: transparent; box-shadow: none; border: none; font-weight: 400; min-height: 0; }
button.did:hover { background-color: alpha(@ink, 0.05); }
.did image { color: @faint; -gtk-icon-size: 15px; }
.did-verb { color: @body; font-size: 13.5px; }
.did-what { color: @mute; font-size: 13.5px; }
.did-code { font-family: "JetBrains Mono", "Adwaita Mono", "DejaVu Sans Mono", monospace; font-size: 13px; }
.did-result { color: @faint; font-size: 12.5px; font-feature-settings: "tnum"; }
.did-failed .did-result, .did-failed image { color: @bad; }
.did-reached .did-what { color: @body; }
.did-reached .did > image:first-child, .did-reached .did > box > image:first-child { color: @good; }
.did-asked { color: @mute; }
.did-list { color: @mute; font-size: 13.5px; line-height: 1.3; margin: 2px 0 6px 25px; }
.did-note { color: @mute; font-size: 13.5px; }
.did-warn image, .did-warn .did-note { color: @warn; }
.did-step image { color: @accent_hi; }
.did-live image { color: @accent_hi; }
.did-live image.unfold-arrow { color: @faint; }
.did-live .did-verb { color: @ink; }
.did-tail { margin: 2px 0 4px 26px; }
.thought-tail { margin: 1px 0 6px 26px; color: @mute; font-size: 13.5px; }
.thought { color: @mute; font-size: 13.5px; padding: 0 4px; }
.did-diff { background-color: @term; border: 1px solid @line; border-radius: 10px; margin: 2px 0 8px 24px; }
.did-diff .code-body { padding: 10px 14px; }
.did-out { background-color: @term; border-radius: 10px; padding: 10px 12px; margin: 2px 0 6px 24px; }
.unfold-head { background: none; box-shadow: none; border: none; padding: 0; min-height: 0; border-radius: 8px; font-weight: 400; color: inherit; }
.unfold-arrow { -gtk-icon-size: 12px; color: @faint; transition: -gtk-icon-transform 190ms cubic-bezier(0.2, 0.7, 0.3, 1), color 120ms; }
.open > .unfold-head .unfold-arrow, .did.open .unfold-arrow { -gtk-icon-transform: rotate(90deg); }
.unfold-head:hover .unfold-arrow, .did:hover .unfold-arrow { color: @ink; }
.lane-older > .unfold-head { color: @mute; font-size: 13.5px; padding: 3px 0 3px 1px; transition: color 120ms; }
.lane-older > .unfold-head:hover { color: @ink; }

.code-block { background-color: @term; border: 1px solid @line; border-radius: 12px; }
.code-lang  { color: @mute; font-size: 12px; font-weight: 500; margin: 9px 0 0 15px; }
.code-headed > scrolledwindow { margin-top: 30px; }
.code-copy  { min-height: 26px; padding: 0 9px; border-radius: 8px; font-size: 12px; font-weight: 500; color: @mute; background-image: none; background-color: @term; box-shadow: none; }
.code-copy:hover { background-color: @surface2; color: @ink; }
/* (what is typed, as it is typed: no `->` drawn as an arrow) */
.code-body, .did-code, .cmd-text, .panel-mono, .cmd-line { font-feature-settings: "calt" 0, "liga" 0; }
.code-body  { font-family: "JetBrains Mono", "Adwaita Mono", "Fira Code", "DejaVu Sans Mono", monospace; font-size: 13px; line-height: 1.12;
              color: @ink; padding: 10px 14px 12px 14px; }
.live-write { border-color: alpha(@accent, 0.4); }
.live-head  { color: @accent_hi; font-size: 13px; font-weight: 600; }
.live-code  { color: @mute; }
.md-table-frame { border: 1px solid @line; border-radius: 12px; padding: 2px 14px; }
.md-cell { padding: 8px 4px; font-size: 14px; line-height: 1.1; }
/* (more of it lies that way) */
.md-table-frame undershoot, .code-block undershoot { padding: 0; }
/* (GTK leaves half a pixel beside the fade: nothing is drawn there; sideways.rs knows of it) */
.md-table-frame scrolledwindow > viewport, .code-block scrolledwindow > viewport { margin-right: 1px; }
.md-table-frame undershoot.right { background: linear-gradient(to left, @bg 0px, @bg 2px, alpha(@bg, 0) 32px); }
.md-table-frame undershoot.left { background: linear-gradient(to right, @bg 0px, @bg 2px, alpha(@bg, 0) 32px); }
.code-block undershoot.right { background: linear-gradient(to left, @term 0px, @term 13px, alpha(@term, 0) 40px); border-radius: 0 11px 11px 0; }
.code-block undershoot.left { background: linear-gradient(to right, @term 0px, @term 2px, alpha(@term, 0) 32px); border-radius: 11px 0 0 11px; }
.md-head-rule { margin: 0 0 2px 0; }
.md-row-rule { background-color: alpha(@line, 0.75); min-height: 1px; }
.page-shot { border: 1px solid @line; border-radius: 10px; }

.card      { background-color: @surface; border: 1px solid @line; border-radius: 16px; margin-top: 14px; box-shadow: 0 1px 3px @shade, inset 0 1px 0 @gleam; }
.card-head { padding: 14px 18px 0 18px; }
.card-icon { color: @mute; -gtk-icon-size: 26px; -gtk-icon-palette: success @surface2; }
.card-kind { color: @ink; font-size: 14.5px; font-weight: 700; }
.card-meta { color: @faint; font-size: 12.5px; font-feature-settings: "tnum"; }
.card-body { padding: 8px 18px 16px 18px; }
.card-foot { padding: 0 18px; }
.card-foot > * { margin-bottom: 16px; }
.plan-card { border-color: alpha(@accent, 0.42); }
.plan-card.settled { border-color: @line; }
.plan-card .card-icon { color: @on_accent; -gtk-icon-palette: success @accent; }
.finished { margin-top: 16px; }
.finished-head { margin-bottom: 7px; }
.finished-mark { color: @good; -gtk-icon-size: 17px; }
.finished-foot { margin-top: 14px; }
.finished.arrives-a .finished-mark, .finished.arrives-b .finished-mark { animation: just-now 420ms cubic-bezier(0.2, 0.9, 0.3, 1) 130ms both; }
.done-card .card-icon { color: @bg; -gtk-icon-palette: success @good; }
.ask-card { border-color: alpha(@accent, 0.42); }
.ask-card .card-icon { color: @on_accent; -gtk-icon-palette: success @accent; }
.info-card .card-icon { color: @accent_hi; -gtk-icon-palette: success @accent_bg; }
.crit-card { border-color: alpha(@bad, 0.5); }
.crit-card .card-icon { color: @bg; -gtk-icon-palette: success @bad; }
.gap-card .card-icon { color: @warn; -gtk-icon-palette: success alpha(@warn, 0.16); }
.card-btn { border-radius: 10px; padding: 6px 16px; min-height: 22px; font-size: 13.5px; font-weight: 600; box-shadow: none; }
.card-btn:not(.suggested-action):not(.destructive-action) { background-color: @surface2; color: @ink; }
.card-btn:not(.suggested-action):not(.destructive-action):hover { background-color: @surface3; }
/* a field on a card: as round as the button beside it, and drawn like the box you type in */
.card entry { background-color: @bg; border: 1px solid @line2; border-radius: 10px; box-shadow: none; min-height: 32px; padding: 0 12px; color: @ink;
    transition: border-color 160ms ease; }
.card entry:focus-within { outline: none; border-color: alpha(@accent, 0.65); }
.card-why { color: @mute; font-size: 14px; }
.cmd-text { font-family: "JetBrains Mono", "Adwaita Mono", "Fira Code", "DejaVu Sans Mono", monospace; color: @ink; font-size: 13px; }
.cmd-block { background-color: @term; border: 1px solid @line; border-radius: 10px; padding: 10px 12px; }
.answered { color: @mute; font-size: 13.5px; }
.foot-note { color: @faint; font-size: 12.5px; margin-left: 4px; }
.err-text { color: @bad; }
.verdict { color: @ink; font-size: 17px; font-weight: 700; }
.finding { padding: 10px 0; border-top: 1px solid @line; }
.finding-mark { border-radius: 99px; min-width: 9px; min-height: 9px; margin-top: 6px; background-color: @faint; }
.mark-bad { background-color: @bad; }
.mark-warn { background-color: @warn; }
.mark-good { background-color: @good; }
.finding-title { color: @ink; font-size: 14px; font-weight: 600; }
.finding-detail { color: @mute; font-size: 13.5px; }
.finding-fix { color: @accent_hi; font-size: 13.5px; }
.gal-pic   { border-radius: 10px; }
.gal-cap   { color: @mute; font-size: 12.5px; }
.thumb-btn { padding: 0; border-radius: 10px; }
.opens-picture, .opens-picture:hover, .opens-picture:active { background: none; box-shadow: none; }
.opens-picture picture { transition: filter 180ms ease, box-shadow 180ms ease; }
.opens-picture:hover picture { filter: brightness(1.07); box-shadow: 0 6px 20px @shade; }
.opens-picture:active picture { filter: brightness(0.96); }

/* a picture as large as the screen: always on black, as in a dark room */
.viewer { outline: none; }
.viewer-bar { background-color: rgba(22,22,25,0.78); color: #f4f3f1; border-radius: 13px; padding: 4px; margin: 16px; box-shadow: 0 0 0 1px rgba(255,255,255,0.09), 0 10px 30px rgba(0,0,0,0.45); }
.viewer-title { color: #f4f3f1; font-size: 13.5px; font-weight: 600; margin: 9px 0 9px 12px; }
.viewer-count { color: rgba(244,243,241,0.66); font-size: 13px; font-variant-numeric: tabular-nums; margin: 9px 12px; }
.viewer-title + .viewer-count { margin-left: 0; }
button.viewer-btn { min-width: 36px; min-height: 36px; padding: 0; border-radius: 9px; background: none; box-shadow: none; border: none; color: rgba(244,243,241,0.82); transition: background-color 140ms ease, color 140ms ease; }
button.viewer-btn:hover { background-color: rgba(255,255,255,0.12); color: #ffffff; }
button.viewer-btn:active { background-color: rgba(255,255,255,0.2); }
button.viewer-btn:focus-visible { outline: 2px solid rgba(255,255,255,0.6); outline-offset: -2px; }
button.viewer-turn { min-width: 44px; min-height: 44px; margin: 16px; border-radius: 22px; background-color: rgba(22,22,25,0.78); box-shadow: 0 0 0 1px rgba(255,255,255,0.09), 0 8px 24px rgba(0,0,0,0.4); }
button.viewer-turn:hover { background-color: rgba(58,58,63,0.92); }
.video-row { padding: 8px 0; border-bottom: 1px solid @line; }
.video-row:last-child { border-bottom: none; padding-bottom: 0; }
.video-title { color: @ink; font-weight: 600; }
.chip { background-color: @surface2; border-radius: 7px; padding: 2px 8px; color: @mute; font-size: 12px; }
.chip-ok  { color: @good; background-color: alpha(@good, 0.13); }
.chip-bad { color: @bad; background-color: alpha(@bad, 0.13); }
.how-text { padding: 12px 16px; font-size: 13.5px; color: @body; }
.ask-option { padding: 11px 14px; border-radius: 12px; font-weight: 400; background-color: @surface2; box-shadow: none; border: 1px solid transparent; }
.ask-option:hover { background-color: @surface3; }
.ask-option .prose { font-weight: 600; color: @ink; }
.ask-option .sub { color: @mute; font-size: 13.5px; }
.ask-pick { border-color: alpha(@accent, 0.6); background-color: @accent_bg; }
.ask-pick:hover { background-color: alpha(@accent, 0.22); }
.pick-tag { color: @accent_hi; font-size: 12.5px; font-weight: 600; }
.jump-btn { background-color: @surface; border: 1px solid @line2; border-radius: 999px; color: @ink;
            padding: 6px 14px; font-size: 13px; font-weight: 500; box-shadow: 0 6px 20px @shade; }
.jump-btn:hover { background-color: @surface2; }
.jump-btn.asks { background-color: @accent; border-color: transparent; color: @on_accent; }
.jump-btn.asks:hover { background-color: @accent_hi; }
.steer-note { color: @faint; font-size: 12px; }
.steer-bubble { background-color: transparent; border: 1px solid @line2; }
.pill-sm { background-color: @surface2; border: none; border-radius: 9px; padding: 5px 12px;
           min-height: 0; color: @ink; font-size: 13px; font-weight: 500; box-shadow: none; }
.pill-sm:hover { background-color: @surface3; }
.pill-sm:disabled { opacity: 0.55; }
.pill-sm.suggested-action { background-color: @accent; color: @on_accent; }
.pill-sm.suggested-action:hover { background-color: @accent_hi; }
.pill-sm.destructive-action, .pill-sm.destructive-action:hover { background-color: @bad; color: @bg; }

/* what you type */
.composer { background-color: @surface; border: 1px solid @line2; border-radius: 18px; padding: 10px 10px 9px 14px;
            box-shadow: 0 8px 28px @shade, 0 0 0 0 alpha(@accent, 0), inset 0 1px 0 @gleam; transition: border-color 200ms ease, box-shadow 240ms ease; }
/* (it has the keyboard nearly all the time: a calm edge, not a lamp) */
.composer:focus-within { border-color: alpha(@accent, 0.38); box-shadow: 0 8px 28px @shade, 0 0 0 3px alpha(@accent, 0.05), inset 0 1px 0 @gleam; }
.composer textview, .composer text { background: transparent; color: @ink; font-size: 15.5px; caret-color: @accent_hi; }
.composer text selection { background-color: alpha(@accent, 0.35); }
.composer-hint { color: @faint; font-size: 15.5px; }
.sendbtn { margin-left: 4px; color: @on_accent; }
.sendbtn image { -gtk-icon-size: 36px; -gtk-icon-palette: success @accent; }
.sendbtn:hover image { -gtk-icon-palette: success @accent_hi; }
.sendbtn:active image { -gtk-icon-palette: success shade(@accent, 0.88); }
.sendbtn:disabled { color: @mute; opacity: 1; filter: none; }
.sendbtn:disabled image { -gtk-icon-palette: success @surface3; }
/* (nothing to send yet: it lights up with the first letter) */
.sendbtn.idle, .sendbtn.idle:hover { color: @mute; }
.sendbtn.idle image { -gtk-icon-palette: success alpha(@ink, 0.08); }
.sendbtn.idle:hover image { -gtk-icon-palette: success alpha(@ink, 0.13); }
.stopbtn { color: @bg; margin-right: 4px; }
.stopbtn image { -gtk-icon-palette: success @ink; }
.stopbtn:hover image, .stopbtn:active image { -gtk-icon-palette: success @bad; }
.statusbar { color: @mute; font-size: 13px; font-feature-settings: "tnum"; }
.at-work { min-height: 2px; border-radius: 99px; background-color: alpha(@accent, 0.18);
           background-image: linear-gradient(90deg, transparent, @accent, transparent); background-size: 34% 100%; background-repeat: no-repeat;
           animation: belt 1.7s ease-in-out infinite alternate; }
@keyframes belt { from { background-position: 0% 0; } to { background-position: 100% 0; } }
/* a talk: the bar in the place of the box you type in */
.talk { padding: 14px 12px 10px 16px; }
.talk-words { font-size: 16px; color: @ink; }
.talk-words.talk-hint { color: @mute; }
.talk-face { color: @mute; }
.talk-face image { -gtk-icon-size: 40px; -gtk-icon-palette: success @surface2; }
.talk-face:hover image { -gtk-icon-palette: success @surface3; }
.talk-state { font-size: 13.5px; font-weight: 600; color: @mute; }
.talk-wave { color: alpha(@ink, 0.3); }
.talk.talk-yours { border-color: alpha(@accent, 0.65); }
.talk.talk-yours .talk-face { color: @on_accent; }
.talk.talk-yours .talk-face image { -gtk-icon-palette: success @accent; }
.talk.talk-yours .talk-state, .talk.talk-speaks .talk-state { color: @accent_hi; }
.talk.talk-yours .talk-wave, .talk.talk-speaks .talk-wave { color: @accent; }
.talk.talk-speaks .talk-face { color: @accent_hi; }
.talk.talk-speaks .talk-face image { -gtk-icon-palette: success @accent_bg; }
.micbtn.mic-on { color: @accent_hi; }
.micbtn.mic-on image { -gtk-icon-palette: success @accent_bg; }
.micbtn.mic-speech { color: @ink; }
.micbtn.mic-speech image { -gtk-icon-palette: success alpha(@accent, 0.45); }
.chip-btn > button { background: transparent; border-radius: 9px; padding: 4px 9px; min-height: 26px; color: @mute; box-shadow: none;
            border: none; font-weight: 500; }
.chip-btn > button:hover, .chip-btn > button:checked { background-color: alpha(@ink, 0.07); color: @ink; }
.chip-btn arrow { min-width: 10px; min-height: 10px; -gtk-icon-size: 11px; opacity: 0.6; -gtk-icon-source: -gtk-icontheme("chuck-down-symbolic"); }
dropdown > button arrow { min-width: 16px; min-height: 16px; -gtk-icon-size: 16px; -gtk-icon-source: -gtk-icontheme("chuck-down-symbolic"); }
.chip-btn arrow.up { -gtk-icon-transform: rotate(180deg); }
.chip-text { font-size: 13px; }
.talkbtn { background-color: alpha(@ink, 0.06); border-radius: 11px; padding: 0 12px 0 10px; margin: 0 4px 0 2px; min-height: 34px; color: @body; font-weight: 500; box-shadow: none; border: none; }
.talkbtn:hover { background-color: @accent_bg; color: @accent_hi; }
.scope-chip .chip-text { font-size: 14px; }
.scope-chip > button { color: @body; }
.chip-full > button { color: @warn; }
/* (what hangs in the left side gets its colour from the theme, and stood in a block of it) */
popover, popover.background { background: none; }
/* (dimmed by its colour, not as a whole: a link in it keeps its own) */
row label.subtitle, preferencesgroup > box > .header .dim-label, preferencesgroup > box > .header .dimmed { opacity: 1; color: @mute; }
popover listview { font-size: 14px; } popover listview > row { min-height: 20px; padding-top: 7px; padding-bottom: 7px; }
popover.menu > contents { padding: 6px; border-radius: 14px; border: 1px solid @line2; box-shadow: 0 14px 40px @shade, inset 0 1px 0 @gleam; }
popover.background > contents, tooltip.background > contents { animation: opens 150ms cubic-bezier(0.2, 0.8, 0.2, 1); }
@keyframes opens { from { opacity: 0; transform: scale(0.965); } to { opacity: 1; transform: none; } }
popover.menu > arrow { background: none; border: none; }
.menu-find { margin: 4px 4px 2px 4px; }
.menu-foot { color: @faint; font-size: 12.5px; margin: 0 12px 8px 12px; }
/* a few things side by side, one of them chosen: what marks it (drawn in the colour given here) glides */
pick { color: @raised; background-color: @sunk; border-radius: 12px; padding: 3px; }
.pick-one { background: none; box-shadow: none; border: none; border-radius: 9px; padding: 8px 2px 6px 2px; min-width: 0; min-height: 0;
            color: @mute; font-weight: 500; transition: color 160ms; }
.pick-one:hover { color: @body; }
.pick-one:checked { color: @ink; }
.pick-one:checked gauge { color: @accent_hi; }
.pick-name { font-size: 12.5px; }
.effort-row { padding: 12px; }
gauge { transition: color 160ms; }
.planbtn { background: transparent; border-radius: 9px; padding: 4px 9px; min-height: 26px; min-width: 16px; color: @mute; box-shadow: none; border: none; font-weight: 500; }
.planbtn:hover { background-color: alpha(@ink, 0.07); color: @ink; }
.planbtn:checked { background-color: @accent_bg; color: @accent_hi; }
.chip-set > button gauge { color: @accent_hi; }
.chip-set > button { color: @body; }
.menu-row { padding: 8px 12px 8px 9px; border-radius: 9px; font-weight: 400; background: transparent; box-shadow: none; }
.menu-row:hover { background-color: alpha(@ink, 0.07); }
.menu-tick { color: @accent_hi; }
.menu-plain { color: @ink; font-size: 13.5px; }
.menu-row image { color: @mute; }
.menu-row .menu-tick, listview .menu-tick { color: @accent_hi; }
.menu-bad:hover, .menu-bad:hover label, .menu-bad:hover image { color: @bad; }
.menu-title { color: @ink; font-size: 14px; font-weight: 600; }
.menu-sub { color: @mute; font-size: 13px; }
.menu-head { color: @faint; font-size: 12px; font-weight: 600; margin: 10px 12px 4px 12px; }
.attach-row { padding: 2px 4px 6px 4px; }
.attach-shot, .pasted-shot { border-radius: 10px; border: 1px solid @line2; }
.attach-x { margin: 3px; color: white; }
.attach-x image { -gtk-icon-size: 20px; -gtk-icon-palette: success rgba(0,0,0,0.65); }
.attach-x:hover image { -gtk-icon-palette: success @bad; }
.pasted-btn { padding: 0; border-radius: 10px; }
.pasted-shot { background-color: @surface2; }
.pasted-shot.came { animation: came 260ms ease-out; }
@keyframes came { from { opacity: 0.2; } to { opacity: 1; } }
/* something comes to where you type: it grows into its place */
.just-in { animation: just-in 260ms cubic-bezier(0.2, 0.9, 0.3, 1.15); }
@keyframes just-in { from { transform: scale(0.72); opacity: 0; } to { transform: none; opacity: 1; } }

/* the right side */
.side-pane { background-color: @bg; border-left: 1px solid alpha(@line, 0.8); }
.side { padding: 0 8px 20px 8px; }
.sec { margin-top: 4px; }
.sec-head { padding: 9px 10px; border-radius: 10px; min-height: 0; background: transparent; box-shadow: none; }
.sec-head:hover { background-color: alpha(@ink, 0.05); }
.sec-chevron { color: @faint; -gtk-icon-size: 12px; transition: -gtk-icon-transform 190ms cubic-bezier(0.2, 0.7, 0.3, 1), color 120ms; }
.sec.open > .sec-head .sec-chevron { -gtk-icon-transform: rotate(90deg); }
.sec-head:hover .sec-chevron { color: @ink; }
.sec-title { color: @ink; font-size: 13.5px; font-weight: 600; }
.sec-summary { color: @mute; font-size: 12.5px; font-weight: 400; font-feature-settings: "tnum"; }
.sec-body { padding: 2px 10px 12px 12px; }
.step-icon { -gtk-icon-size: 14px; padding: 2px; margin-top: 1px; color: @faint; }
.step-icon.ok { color: @good; }
.step-icon.now { color: @accent_hi; }
.step-icon.no { color: @warn; }
.step-icon.again { color: alpha(@good, 0.5); }
.goal-left { color: @mute; font-size: 13px; }
.just-now { animation: just-now 420ms cubic-bezier(0.2, 0.9, 0.3, 1); }
@keyframes just-now { 0% { -gtk-icon-transform: scale(0.3); opacity: 0.2; } 55% { -gtk-icon-transform: scale(1.35); opacity: 1; } 100% { -gtk-icon-transform: none; } }
.step-text { font-size: 13.5px; color: @body; }
.step-text.step-done { color: @faint; }
.step-text.step-now { color: @ink; font-weight: 600; }
.panel-row { padding: 5px 0; }
.panel-row > .unfold-head { padding: 4px 6px; margin: 0 -6px; transition: background-color 120ms; }
.panel-row > .unfold-head:hover { background-color: alpha(@ink, 0.045); }
.panel-detail { padding: 6px 0 8px 20px; }
.panel-dim, .panel-dim-in, .panel-meta { color: @mute; font-size: 12.5px; }
.panel-text { color: @body; font-size: 13.5px; }
.panel-warn { color: @warn; font-size: 13px; }
.panel-sub  { color: @faint; font-size: 12px; font-weight: 600; margin: 8px 0 2px 0; }
.panel-mono { color: @mute; font-size: 12px; font-family: "JetBrains Mono", "Adwaita Mono", "DejaVu Sans Mono", monospace; }
.agent-name { color: @ink; font-size: 13.5px; font-weight: 600; }
.cmd-line { color: @body; font-size: 13px; font-family: "JetBrains Mono", "Adwaita Mono", "DejaVu Sans Mono", monospace; }
.dot { min-width: 9px; min-height: 9px; border-radius: 99px; background-color: @line2; }
.dot-done { background-color: @good; }
.dot-warn { background-color: @warn; }
.dot-fail { background-color: @bad; }
.report { padding: 2px 0 8px 0; }
.report .prose { font-size: 13.5px; }
.inbox-new { color: @ink; font-weight: 600; font-size: 13.5px; }
.has-news { color: @accent_hi; background-color: @accent_bg; }
.badge-new { color: @accent_hi; font-weight: 600; }
.research-ok { color: @mute; -gtk-icon-size: 14px; }
.research-fail { color: @warn; -gtk-icon-size: 14px; }
.research-head { font-size: 13.5px; color: @body; }

/* the first screen */
.clear-scroll, .clear-scroll > viewport { background: transparent; }
.hero    { font-weight: 700; color: @ink; font-size: 32px; letter-spacing: -0.6px; }
.lede    { color: @mute; font-size: 15px; }
flowboxchild { padding: 0; background: transparent; }
.idea-title { color: @ink; font-size: 15px; font-weight: 700; }
.connect { background-color: @surface; border: 1px solid alpha(@accent, 0.5); border-radius: 16px; padding: 18px 20px; }
.formula { color: @ink; font-size: 17px; }
.formula-small { font-size: 12px; }
.formula-sign { font-size: 27px; margin: -5px 0; }
.formula-bar { background-color: currentColor; min-height: 1.4px; margin: 1px 0; color: @ink; }
.formula-roof { border-top: 1.4px solid @ink; }
.formula-alone { padding: 2px 0 2px 22px; }
.about-name { font-size: 22px; font-weight: 700; color: @ink; }
.about-line { font-size: 13.5px; color: @mute; }
.packed { background-color: alpha(@ink, 0.05); border-radius: 12px; padding: 12px 14px; }
.quiet-link { padding: 2px 8px; margin-left: -8px; min-height: 26px; font-size: 13px; font-weight: 500; color: @mute; }
.quiet-link:hover { color: @ink; }
.looks { padding: 18px 12px 14px 12px; }
.look-pick, .look-pick:hover, .look-pick:checked { background: transparent; box-shadow: none; padding: 5px; border-radius: 13px; color: @mute; outline: 2px solid transparent; outline-offset: 0; }
.look-pick:checked { outline-color: @accent; color: @ink; }
.look-pick:focus-visible { outline-color: alpha(@accent, 0.55); }
.look-name { font-size: 13px; font-weight: 500; }
.look-swatch { min-width: 26px; min-height: 26px; border-radius: 99px; padding: 0; box-shadow: none; border: none; outline: 2px solid transparent; outline-offset: 2px; }
.look-swatch:checked { outline-color: @ink; }
.look-swatch:focus-visible { outline-color: @mute; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn light(hex: &str) -> f64 {
        let f = |c: f64| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        let (r, g, b) = rgb(hex);
        0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn bigger_text_takes_its_icons_along() {
        let css = "a { font-size: 14.5px; -gtk-icon-size: 16px; min-height: 16px; }\nb { -gtk-icon-size: 36px; font-size: 12px; }\n";
        assert_eq!(sized(css, 1.0), css);
        let big = sized(css, 1.5);
        assert!(big.starts_with("a { font-size: 21.75px; -gtk-icon-size: 20px; min-height: 16px; }\nb { -gtk-icon-size: 39px; font-size: 18px; }\n"), "{big}");
        assert!(big.contains("popover { -gtk-icon-size: 20px; }"), "{big}");
        assert!(sized(css, 0.8).contains("-gtk-icon-size: 14px"));
    }

    #[test]
    fn everything_written_can_be_read_in_every_look() {
        for dark in [true, false] {
            for a in ACCENTS {
                let p = Palette::of(dark, a.0);
                for ground in [p.bg, p.side, p.surface] {
                    for (what, c, least) in [("ink", p.ink, 12.0), ("body", p.body, 8.0), ("mute", p.mute, 4.5), ("faint", p.faint, 3.2),
                                             ("good", p.good, 4.5), ("bad", p.bad, 4.5), ("warn", p.warn, 4.5), ("accent_hi", p.accent_hi, 4.5)] {
                        let c = contrast(c, ground);
                        assert!(c >= least, "{} dark={dark}: {what} on {ground} is {c:.2}", a.0);
                    }
                }
                let c = contrast(p.on_accent, p.accent);
                assert!(c >= 3.5, "{} dark={dark}: on the accent {c:.2}", a.0);
            }
        }
    }

    #[test]
    fn every_colour_the_rules_name_is_defined() {
        let css = Palette::of(true, "gold").css();
        let rx = regex::Regex::new(r"@([a-z_0-9]+)\b").unwrap();
        for m in rx.captures_iter(RULES) {
            let n = &m[1];
            assert!(n == "keyframes" || css.contains(&format!("@define-color {n} ")), "@{n}");
        }
        assert_eq!(RULES.matches('{').count(), RULES.matches('}').count());
        assert_eq!(Palette::of(false, "nosuch"), Palette::of(false, "gold"));
    }
}
