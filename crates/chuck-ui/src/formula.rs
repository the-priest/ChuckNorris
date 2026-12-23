//! Formulas in a reply: among words as text, alone on its line as it is
//! written by hand, with a bar in a fraction and a roof on a root.

use crate::md::escape;
use chuck_core::tex::{apart, atom, crowded, formulas, plain, read, single, Node};
use gtk::prelude::*;

/// What stands for a formula while the text around it is read.
const AMONG: char = '\u{E004}';
const ALONE: char = '\u{E006}';
const END: char = '\u{E005}';

/// The formulas taken out of a text, each with how it was written.
pub struct Held(Vec<(Node, String)>);

pub fn hold(text: &str) -> (String, Held) {
    let found = formulas(text);
    let mut held = Vec::new();
    if found.is_empty() {
        return (text.replace([AMONG, ALONE, END], ""), Held(held));
    }
    let (mut out, mut at) = (String::new(), 0);
    for f in found {
        out.push_str(&text[at..f.at.start].replace([AMONG, ALONE, END], ""));
        at = f.at.end;
        // (alone: nothing else on its lines but a full stop)
        let before = out.rsplit('\n').next().is_none_or(|l| l.trim().is_empty());
        let after = text[at..].lines().next().unwrap_or("").trim();
        let mark = if f.alone && before && matches!(after, "" | "." | ",") { ALONE } else { AMONG };
        if mark == ALONE && !after.is_empty() {
            at += text[at..].find(['.', ',']).map_or(0, |i| i + 1);
        }
        out.push_str(&format!("{mark}{}{END}", held.len()));
        held.push((read(&f.tex), text[f.at].to_string()));
    }
    out.push_str(&text[at..].replace([AMONG, ALONE, END], ""));
    (out, Held(held))
}

impl Held {
    /// The formula that is all of this line.
    pub fn alone(&self, line: &str) -> Option<&Node> {
        let n = line.trim().strip_prefix(ALONE)?.strip_suffix(END)?;
        self.0.get(n.parse::<usize>().ok()?).map(|h| &h.0)
    }

    /// The formulas back in a piece of Pango markup (`code`: as they were written).
    pub fn put(&self, m: &mut String, code: bool) {
        if self.0.is_empty() || !m.contains(END) {
            return;
        }
        let mut out = String::with_capacity(m.len() + 64);
        let mut rest = m.as_str();
        while let Some(a) = rest.find([AMONG, ALONE]) {
            out.push_str(&rest[..a]);
            rest = &rest[a + AMONG.len_utf8()..];
            let Some(e) = rest.find(END) else { break };
            if let Some((node, was)) = rest[..e].parse::<usize>().ok().and_then(|n| self.0.get(n)) {
                // (inside a tag, an address)
                let tag = out.rfind('<').is_some_and(|o| out.rfind('>').is_none_or(|c| c < o));
                out.push_str(&if code { was.clone() } else if tag { escape(was).replace('"', "&quot;") } else { markup(node, false) });
            }
            rest = &rest[e + END.len_utf8()..];
        }
        out.push_str(rest);
        *m = out;
    }
}

/// As Pango markup, in one line. `tight`: small and close (a power, an index).
pub fn markup(n: &Node, tight: bool) -> String {
    let around = |n: &Node| if single(n) { markup(n, tight) } else { format!("({})", markup(n, tight)) };
    match n {
        Node::Text(t) | Node::Big(t) => escape(t),
        Node::Var(t) => format!("<i>{}</i>", escape(t)),
        Node::Rel(t) => if tight { escape(t) } else { format!(" {} ", escape(t)) },
        Node::Space => "\u{2002}".into(),
        Node::Thin => "\u{2009}".into(),
        Node::Row(r) => {
            let mut out = String::new();
            for (i, x) in r.iter().enumerate() {
                if i > 0 && apart(&r[i - 1], x) {
                    out.push('\u{2009}');
                }
                let m = markup(x, tight);
                out.push_str(&if crowded(r, i) && !m.starts_with("<span font_features") { format!("({m})") } else { m });
            }
            out
        }
        Node::Frac(a, b) => {
            let small = |n: &Node| matches!(n, Node::Text(t) if t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()));
            if small(a) && small(b) && !tight { format!("<span font_features=\"frac=1\">{}/{}</span>", plain(a), plain(b)) } else { format!("{}/{}", around(a), if atom(b) { markup(b, tight) } else { format!("({})", markup(b, tight)) }) }
        }
        Node::Root(d, x) => {
            let d = d.as_ref().map(|d| format!("<sup>{}</sup>", markup(d, true))).unwrap_or_default();
            format!("{d}<span size=\"118%\" rise=\"-0.4pt\">√</span><span overline=\"single\">{}</span>", markup(x, tight))
        }
        Node::Script { base, sub, sup } => {
            let mut out = markup(base, tight);
            for (what, tag) in [(sub, "sub"), (sup, "sup")] {
                if let Some(x) = what {
                    out.push_str(&match plain(x).as_str() { "′" => "′".into(), "′′" => "″".into(), "∘" => "°".into(), _ => format!("<{tag}>{}</{tag}>", markup(x, true)) });
                }
            }
            out
        }
        Node::Over(c, x) => {
            let t = plain(x);
            if t.chars().count() == 1 { format!("{}{c}", markup(x, tight)) } else if *c == '\u{304}' { format!("<span overline=\"single\">{}</span>", markup(x, tight)) } else { markup(x, tight) }
        }
        Node::Grid { .. } => escape(&plain(n)),
    }
}

/// It takes more than one line's height.
fn tall(n: &Node) -> bool {
    match n {
        Node::Frac(..) | Node::Root(..) | Node::Grid { .. } | Node::Big(_) => true,
        Node::Row(r) => r.iter().any(tall),
        Node::Script { base, .. } => tall(base),
        Node::Over(_, x) => tall(x),
        _ => false,
    }
}

fn text(m: &str, small: bool) -> gtk::Label {
    let l = gtk::Label::new(None);
    l.set_markup(&crate::shown(m));
    l.add_css_class("formula");
    if small {
        l.add_css_class("formula-small");
    }
    l
}

/// A sign that is as high as what stands beside it.
fn stretched(c: char, small: bool) -> gtk::Widget {
    let a = gtk::DrawingArea::builder().content_width(match c { '{' | '}' => 11, '|' | '‖' => 7, _ => 9 }).vexpand(true).valign(gtk::Align::Fill).build();
    a.add_css_class("formula");
    a.set_draw_func(move |a, cr, w, h| {
        let (w, h) = (w as f64, h as f64);
        let ink = a.color();
        cr.set_source_rgba(ink.red() as f64, ink.green() as f64, ink.blue() as f64, ink.alpha() as f64);
        cr.set_line_width(if small { 1.1 } else { 1.4 });
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        // (the closing one is the opening one seen from behind)
        if matches!(c, ')' | ']' | '}' | '⟩' | '⌋' | '⌉') {
            cr.translate(w, 0.0);
            cr.scale(-1.0, 1.0);
        }
        let (l, r, t, b) = (2.0, w - 2.0, 1.5, h - 1.5);
        match c {
            '(' | ')' => { cr.move_to(r, t); cr.curve_to(l - 1.0, h * 0.22, l - 1.0, h * 0.78, r, b) }
            '{' | '}' => {
                let (m, q) = (w / 2.0, (h * 0.12).min(8.0));
                cr.move_to(r, t);
                cr.curve_to(m, t, m, t, m, t + q);
                cr.line_to(m, h / 2.0 - q);
                cr.curve_to(m, h / 2.0, m, h / 2.0, l, h / 2.0);
                cr.curve_to(m, h / 2.0, m, h / 2.0, m, h / 2.0 + q);
                cr.line_to(m, b - q);
                cr.curve_to(m, b, m, b, r, b);
            }
            '⟨' | '⟩' => { cr.move_to(r, t); cr.line_to(l, h / 2.0); cr.line_to(r, b) }
            '|' => { cr.move_to(w / 2.0, t); cr.line_to(w / 2.0, b) }
            '‖' => { for x in [w / 2.0 - 1.8, w / 2.0 + 1.8] { cr.move_to(x, t); cr.line_to(x, b) } }
            c => {
                if c != '⌊' && c != '⌋' { cr.move_to(r, t); cr.line_to(l, t) } else { cr.move_to(l, t) }
                cr.line_to(l, b);
                if c != '⌈' && c != '⌉' { cr.line_to(r, b) }
            }
        }
        let _ = cr.stroke();
    });
    a.upcast()
}

fn across(spacing: i32) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, spacing);
    b.set_valign(gtk::Align::Center);
    b.set_halign(gtk::Align::Center);
    b
}

fn upright() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    b.set_valign(gtk::Align::Center);
    b
}

/// Three things on top of each other, the second in the middle: what is above
/// and below it has as much room as the higher of the two. (`wide`: the one in
/// the middle is as wide as all of it.)
fn stacked(over: &gtk::Widget, middle: &gtk::Widget, under: &gtk::Widget, wide: bool) -> gtk::Box {
    let col = upright();
    for w in [over, middle, under] {
        col.append(w);
    }
    let way: Stack = gtk::glib::Object::new();
    gtk::subclass::prelude::ObjectSubclassIsExt::imp(&way).0.set(wide);
    col.set_layout_manager(Some(way));
    col
}

mod imp {
    use gtk::subclass::prelude::*;
    use gtk::{glib, prelude::*, Orientation};

    #[derive(Default)]
    pub struct Stack(pub std::cell::Cell<bool>);

    #[glib::object_subclass]
    impl ObjectSubclass for Stack {
        const NAME: &'static str = "ChuckStack";
        type Type = super::Stack;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for Stack {}

    fn three(w: &gtk::Widget) -> Option<[gtk::Widget; 3]> {
        let a = w.first_child()?;
        let b = a.next_sibling()?;
        let c = b.next_sibling()?;
        Some([a, b, c])
    }

    fn needs(w: &gtk::Widget, way: Orientation) -> i32 {
        w.measure(way, -1).1
    }

    impl LayoutManagerImpl for Stack {
        fn request_mode(&self, _: &gtk::Widget) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::ConstantSize
        }

        fn measure(&self, w: &gtk::Widget, way: Orientation, _: i32) -> (i32, i32, i32, i32) {
            let n = three(w).map_or(0, |x| {
                let [a, b, c] = x.map(|x| needs(&x, way));
                if way == Orientation::Horizontal { a.max(b).max(c) } else { a.max(c) * 2 + b }
            });
            (n, n, -1, -1)
        }

        fn allocate(&self, w: &gtk::Widget, width: i32, height: i32, _: i32) {
            let Some([over, middle, under]) = three(w) else { return };
            let mid = needs(&middle, Orientation::Vertical);
            let side = (height - mid).max(0) / 2;
            let put = |x: &gtk::Widget, y: i32, all: bool| {
                let wide = if all { width } else { needs(x, Orientation::Horizontal) };
                x.size_allocate(&gtk::Allocation::new((width - wide) / 2, y, wide, needs(x, Orientation::Vertical)), -1);
            };
            put(&over, side - needs(&over, Orientation::Vertical), false);
            put(&middle, side, self.0.get());
            put(&under, side + mid, false);
        }
    }
}

gtk::glib::wrapper! {
    pub struct Stack(ObjectSubclass<imp::Stack>) @extends gtk::LayoutManager;
}

fn build(n: &Node, small: bool) -> gtk::Widget {
    if !tall(n) {
        return text(&markup(n, false), small).upcast();
    }
    match n {
        Node::Row(r) => row(r, small),
        Node::Frac(a, b) => {
            let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            bar.add_css_class("formula-bar");
            let col = stacked(&build(a, small), bar.upcast_ref(), &build(b, small), true);
            col.set_margin_start(3);
            col.set_margin_end(3);
            col.upcast()
        }
        Node::Root(d, x) => {
            let inner = build(x, small);
            inner.set_margin_top(4);
            inner.set_margin_start(4);
            inner.set_margin_end(3);
            // (the hook as wide as it has to be for what it holds)
            let hook = gtk::DrawingArea::builder().content_width(if tall(x) { 14 } else { 12 }).build();
            hook.add_css_class("formula");
            hook.set_draw_func(|a, cr, w, h| {
                let (w, h) = (w as f64, h as f64);
                let ink = a.color();
                cr.set_source_rgba(ink.red() as f64, ink.green() as f64, ink.blue() as f64, ink.alpha() as f64);
                cr.set_line_width(1.4);
                cr.set_line_join(gtk::cairo::LineJoin::Round);
                cr.move_to(1.0, h * 0.62);
                cr.line_to(w * 0.28, h * 0.56);
                cr.line_to(w * 0.55, h - 2.0);
                cr.line_to(w - 0.6, 0.8);
                cr.line_to(w + 1.0, 0.8);
                let _ = cr.stroke();
            });
            let under = across(0);
            under.set_valign(gtk::Align::Fill);
            under.add_css_class("formula-roof");
            under.append(&inner);
            let b = across(0);
            if let Some(d) = d {
                let d = text(&markup(d, true), true);
                d.set_valign(gtk::Align::Start);
                d.set_margin_end(-5);
                b.append(&d);
            }
            hook.set_valign(gtk::Align::Fill);
            hook.set_vexpand(true);
            b.append(&hook);
            b.append(&under);
            b.upcast()
        }
        Node::Big(b) => sign(b, small).upcast(),
        Node::Script { base, sub, sup } => {
            let bit = |x: &Option<Box<Node>>| { let l = text(&x.as_ref().map(|x| markup(x, true)).unwrap_or_default(), true); l.set_halign(gtk::Align::Center); l };
            let (low, high) = (bit(sub), bit(sup));
            if let Node::Big(b) = &**base {
                let s = sign(b, small);
                // (what is under and over a sum; an integral has them at its side)
                if b.starts_with(['∫', '∬', '∭', '∮']) {
                    let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
                    high.set_halign(gtk::Align::Start);
                    low.set_halign(gtk::Align::Start);
                    high.set_vexpand(true);
                    high.set_valign(gtk::Align::Start);
                    side.append(&high);
                    side.append(&low);
                    let b = across(1);
                    b.append(&s);
                    b.append(&side);
                    return b.upcast();
                }
                let col = stacked(high.upcast_ref(), s.upcast_ref(), low.upcast_ref(), false);
                col.set_margin_start(2);
                col.set_margin_end(2);
                return col.upcast();
            }
            let b = across(1);
            b.append(&build(base, small));
            let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
            high.set_vexpand(true);
            high.set_valign(gtk::Align::Start);
            side.append(&high);
            if sub.is_some() { side.append(&low) }
            b.append(&side);
            b.upcast()
        }
        Node::Over(_, x) => build(x, small),
        Node::Grid { left, rows, right } => {
            let g = gtk::Grid::builder().row_spacing(if left.is_empty() { 8 } else { 5 }).column_spacing(if left.is_empty() { 0 } else { 16 }).valign(gtk::Align::Center).build();
            for (y, r) in rows.iter().enumerate() {
                for (x, c) in r.iter().enumerate() {
                    let w = build(c, small);
                    // (`a &= b`: the signs stand under each other; cases and matrices are columns)
                    w.set_halign(if left.is_empty() { if x % 2 == 0 && r.len() > 1 { gtk::Align::End } else { gtk::Align::Start } }
                                 else if right.is_empty() { gtk::Align::Start } else { gtk::Align::Center });
                    g.attach(&w, x as i32, y as i32, 1, 1);
                }
            }
            let b = across(3);
            left.chars().for_each(|c| b.append(&stretched(c, small)));
            b.append(&g);
            right.chars().for_each(|c| b.append(&stretched(c, small)));
            b.upcast()
        }
        n => text(&markup(n, false), small).upcast(),
    }
}

/// `∑`, `∫`: large; `lim` as it is.
fn sign(b: &str, small: bool) -> gtk::Label {
    let l = text(&escape(b), small);
    if !b.starts_with(|c: char| c.is_ascii_alphabetic()) {
        l.add_css_class("formula-sign");
    }
    l
}

/// What follows each other. Brackets around something high are as high as it.
fn row(r: &[Node], small: bool) -> gtk::Widget {
    // the brackets of its words, each a piece of its own
    let mut bits: Vec<Node> = Vec::new();
    for n in r {
        let (t, script) = match n { Node::Text(t) => (t.as_str(), None), Node::Script { base, sub, sup } => match &**base { Node::Text(t) => (t.as_str(), Some((sub, sup))), _ => ("", None) }, _ => ("", None) };
        if !t.contains(BRACKETS) {
            bits.push(n.clone());
            continue;
        }
        let mut word = String::new();
        let last = t.chars().count() - 1;
        for (i, c) in t.chars().enumerate() {
            if BRACKETS.contains(&c) {
                if !word.is_empty() { bits.push(Node::Text(std::mem::take(&mut word))) }
                bits.push(Node::Text(c.into()));
            } else {
                word.push(c);
            }
            if let (true, Some((sub, sup))) = (i == last, script) {
                let base = if word.is_empty() { bits.pop() } else { Some(Node::Text(std::mem::take(&mut word))) };
                bits.push(Node::Script { base: Box::new(base.unwrap_or(Node::Row(vec![]))), sub: sub.clone(), sup: sup.clone() });
            }
        }
        if !word.is_empty() { bits.push(Node::Text(word)) }
    }
    let of = |n: &Node| match n { Node::Text(t) => t.chars().next().filter(|c| t.chars().count() == 1 && BRACKETS.contains(c)),
                                  Node::Script { base, .. } => match &**base { Node::Text(t) => t.chars().next().filter(|c| t.chars().count() == 1 && BRACKETS.contains(c)), _ => None }, _ => None };
    let mut high = vec![false; bits.len()];
    let mut open: Vec<usize> = Vec::new();
    for i in 0..bits.len() {
        let Some(c) = of(&bits[i]) else { continue };
        let closes = matches!(c, ')' | ']' | '}' | '⟩' | '⌋' | '⌉') || matches!(c, '|' | '‖') && open.last().is_some_and(|o| of(&bits[*o]) == Some(c));
        if !closes {
            open.push(i);
        } else if let Some(o) = open.pop() {
            if bits[o + 1..i].iter().any(tall) {
                (high[o], high[i]) = (true, true);
            }
        }
    }
    let b = across(0);
    let mut flat: Vec<Node> = Vec::new();
    let write = |flat: &mut Vec<Node>| if !flat.is_empty() {
        b.append(&text(&markup(&Node::Row(std::mem::take(flat)), false), small));
    };
    for (i, n) in bits.iter().enumerate() {
        let c = of(n).filter(|_| high[i]);
        if c.is_none() && !tall(n) {
            flat.push(n.clone());
            continue;
        }
        write(&mut flat);
        let Some(c) = c else {
            let w = build(n, small);
            if i > 0 && apart(&bits[i - 1], n) { w.set_margin_start(w.margin_start() + 4) }
            if bits.get(i + 1).is_some_and(|x| apart(n, x)) { w.set_margin_end(w.margin_end() + 4) }
            b.append(&w);
            continue;
        };
        let sign = stretched(c, small);
        // (`lim (…)`)
        if i > 0 && matches!(&bits[i - 1], Node::Big(_) | Node::Script { .. }) && tall(&bits[i - 1]) { sign.set_margin_start(4) }
        b.append(&sign);
        if let Node::Script { sub, sup, .. } = n {
            let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let high = text(&sup.as_ref().map(|x| markup(x, true)).unwrap_or_default(), true);
            high.set_vexpand(true);
            high.set_valign(gtk::Align::Start);
            side.append(&high);
            if let Some(x) = sub { side.append(&text(&markup(x, true), true)) }
            b.append(&side);
        }
    }
    write(&mut flat);
    b.upcast()
}

const BRACKETS: [char; 14] = ['(', ')', '[', ']', '{', '}', '|', '‖', '⟨', '⟩', '⌊', '⌋', '⌈', '⌉'];

/// A formula alone on its line. A wide one moves sideways.
pub fn draw(n: &Node) -> gtk::Widget {
    let w = build(n, false);
    w.set_halign(gtk::Align::Start);
    w.set_valign(gtk::Align::Center);
    let all = gtk::Viewport::builder().hscroll_policy(gtk::ScrollablePolicy::Natural).child(&w).build();
    let s = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Automatic).vscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_width(true).propagate_natural_height(true).child(&all).build();
    s.add_css_class("formula-alone");
    // (its brackets reach as high as they can: that ends here)
    s.set_vexpand(false);
    s.update_property(&[gtk::accessible::Property::Label(&plain(n))]);
    s.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formula_among_words() {
        for (t, want) in [
            ("x^2", "<i>x</i><sup>2</sup>"), ("a = b", "<i>a</i> = <i>b</i>"), (r"\frac{1}{2}", "<span font_features=\"frac=1\">1/2</span>"),
            (r"\frac{a+b}{c}", "(<i>a</i> + <i>b</i>)/<i>c</i>"), (r"\sqrt{x}", "<span size=\"118%\" rise=\"-0.4pt\">√</span><span overline=\"single\"><i>x</i></span>"), ("a < b", "<i>a</i> &lt; <i>b</i>"),
            ("x_{i+1}", "<i>x</i><sub><i>i</i>+1</sub>"), (r"90^\circ", "90°"),
        ] {
            assert_eq!(markup(&read(t), false), want, "{t}");
        }
    }
}
