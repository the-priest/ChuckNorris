//! Words of a reply: a label with what a label can't draw. `code` in a
//! sentence stands on a rounded ground of its own, and a block of code has its
//! colours, which change with the look.

use crate::{code, style};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, pango};
use std::cell::{Cell, OnceCell, RefCell};

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Words {
        pub label: OnceCell<gtk::Label>,
        /// A block of code, in this language.
        pub lang: RefCell<Option<String>>,
        /// The look its colours are for.
        pub dark: Cell<Option<bool>>,
        /// It gets no narrower than its longest word.
        pub whole: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Words {
        const NAME: &'static str = "ChuckWords";
        type Type = super::Words;
        type ParentType = gtk::Widget;

        fn class_init(k: &mut Self::Class) {
            k.set_css_name("words");
        }
    }

    impl ObjectImpl for Words {
        fn dispose(&self) {
            if let Some(l) = self.label.get() {
                l.unparent();
            }
        }
    }

    impl WidgetImpl for Words {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            self.label.get().map_or(gtk::SizeRequestMode::ConstantSize, |l| l.request_mode())
        }

        fn measure(&self, way: gtk::Orientation, other: i32) -> (i32, i32, i32, i32) {
            let Some(l) = self.label.get() else { return (0, 0, -1, -1) };
            // (how wide it would be in some height: as wide as ever. To find out, GTK lays it out in one width after the
            // other, and a word of thousands of letters took it many seconds)
            let (least, best, a, b) = l.measure(way, if way == gtk::Orientation::Horizontal { -1 } else { other });
            // (Pango breaks a line with the room beside code counted, and says how wide it is without)
            let more = if way == gtk::Orientation::Horizontal && l.label().contains(" letter_spacing=") { 6 } else { 0 };
            if way == gtk::Orientation::Horizontal && self.whole.get() {
                let least = least.max(super::longest_word(l));
                return (least, (best + more).max(least), a, b);
            }
            (least, best + more, a, b)
        }

        fn size_allocate(&self, w: i32, h: i32, base: i32) {
            if let Some(l) = self.label.get() {
                l.size_allocate(&gtk::Allocation::new(0, 0, w, h), base);
            }
        }

        fn snapshot(&self, to: &gtk::Snapshot) {
            match (self.label.get(), &*self.lang.borrow()) {
                (Some(l), None) => super::grounds(self.obj().upcast_ref(), l, to),
                // (the look has changed; not while it is being drawn)
                (_, Some(_)) if self.dark.get() != Some(style::is_dark()) => {
                    let w = self.obj().downgrade();
                    crate::next(move || if let Some(w) = w.upgrade() { w.paint() });
                }
                (Some(l), Some(lang)) if lang.starts_with("diff") => super::rows(self.obj().upcast_ref(), l, to),
                _ => {}
            }
            self.parent_snapshot(to);
        }
    }
}

glib::wrapper! {
    pub struct Words(ObjectSubclass<imp::Words>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Words {
    pub fn new(label: gtk::Label) -> Words {
        let w: Words = glib::Object::new();
        label.set_parent(&w);
        let _ = w.imp().label.set(label);
        w
    }

    pub fn code(label: gtk::Label, lang: &str) -> Words {
        let w = Words::new(label);
        *w.imp().lang.borrow_mut() = Some(lang.to_string());
        w.paint();
        w
    }

    /// No word of it is ever broken in the middle, but an endless one.
    pub fn keep_whole(&self) {
        self.imp().whole.set(true);
    }

    pub fn label(&self) -> &gtk::Label {
        self.imp().label.get().expect("it was made with one")
    }

    /// Other code than before.
    pub fn say(&self, text: &str) {
        self.label().set_label(&crate::shown(text));
        self.imp().dark.set(None);
        self.paint();
    }

    fn paint(&self) {
        let lang = self.imp().lang.borrow();
        let (Some(lang), Some(l)) = (&*lang, self.imp().label.get()) else { return };
        let dark = style::is_dark();
        if self.imp().dark.replace(Some(dark)) == Some(dark) {
            return;
        }
        let text = l.text();
        let list = crate::plain_look(&text);
        for (r, kind) in code::parts(lang, &text) {
            let c = style::code_colour(kind);
            let mut a = pango::AttrColor::new_foreground(c.0, c.1, c.2);
            a.set_start_index(r.start as u32);
            a.set_end_index(r.end as u32);
            list.insert(a);
            if kind == code::Kind::Remark {
                let mut a = pango::AttrInt::new_style(pango::Style::Italic);
                a.set_start_index(r.start as u32);
                a.set_end_index(r.end as u32);
                list.insert(a);
            }
        }
        l.set_attributes(Some(&list));
    }
}

/// How wide the longest word in it is, with the room beside it.
fn longest_word(l: &gtk::Label) -> i32 {
    let one = l.layout().copy();
    one.set_wrap(pango::WrapMode::Word);
    one.set_width(0);
    let em = one.context().font_description().map_or(15.0, |f| f.size() as f32 / pango::SCALE as f32);
    // (.md-cell: 4 px on either side)
    one.pixel_size().0.min((em * 11.0) as i32) + 8
}

/// Green behind the lines that came, red behind those that went, from edge to edge.
fn rows(w: &gtk::Widget, l: &gtk::Label, to: &gtk::Snapshot) {
    let px = |n: i32| n as f32 / pango::SCALE as f32;
    let (dx, dy) = l.layout_offsets();
    let Some(at) = l.compute_point(w, &graphene::Point::new(dx as f32, dy as f32)) else { return };
    let (layout, text) = (l.layout(), l.text());
    let tint = |k| {
        let c = style::code_colour(k);
        let of = |n: u16| n as f32 / 65535.0;
        gdk::RGBA::new(of(c.0), of(c.1), of(c.2), 0.13)
    };
    let (came, went) = (tint(code::Kind::Came), tint(code::Kind::Went));
    let mut lines = layout.iter();
    let mut now = None;
    loop {
        if let Some(line) = lines.line_readonly() {
            // (a long line goes on in the next)
            if line.is_paragraph_start() {
                now = match text.as_bytes().get(line.start_index() as usize) { Some(b'+') => Some(came), Some(b'-') => Some(went), _ => None };
            }
        }
        if let Some(c) = &now {
            let (y0, y1) = lines.line_yrange();
            to.append_color(c, &graphene::Rect::new(0.0, at.y() + px(y0), w.width() as f32, px(y1 - y0)));
        }
        if !lines.next_line() {
            return;
        }
    }
}

/// The rounded grounds behind the code in a sentence, line by line.
fn grounds(w: &gtk::Widget, l: &gtk::Label, to: &gtk::Snapshot) {
    let layout = l.layout();
    let codes: Vec<(i32, i32)> = layout.attributes().map(|a| a.attributes()).unwrap_or_default().into_iter()
        .filter(|a| a.type_() == pango::AttrType::Family).map(|a| (a.start_index() as i32, a.end_index() as i32)).collect();
    if codes.is_empty() {
        return;
    }
    let px = |n: i32| n as f32 / pango::SCALE as f32;
    let (dx, dy) = l.layout_offsets();
    let Some(at) = l.compute_point(w, &graphene::Point::new(dx as f32, dy as f32)) else { return };
    let em = layout.context().font_description().map_or(15.0, |f| px(f.size()));
    let mut lines = layout.iter();
    loop {
        if let Some(line) = lines.line_readonly() {
            let (from, to_) = (line.start_index(), line.start_index() + line.length());
            let base = px(lines.baseline());
            let left = px(lines.line_extents().1.x());
            for (a, b) in &codes {
                let (a, b) = ((*a).max(from), (*b).min(to_));
                if a >= b {
                    continue;
                }
                for x in line.x_ranges(a, b).as_chunks::<2>().0 {
                    let (x0, x1) = (left + px(x[0].min(x[1])), left + px(x[0].max(x[1])));
                    let r = graphene::Rect::new(at.x() + x0 - 3.0, (at.y() + base - em * 1.02).round(), x1 - x0 + 6.0, (em * 1.36).round());
                    let r = gsk::RoundedRect::from_rect(r, em * 0.34);
                    to.push_rounded_clip(&r);
                    to.append_color(&w.color(), r.bounds());
                    to.pop();
                }
            }
        }
        if !lines.next_line() {
            return;
        }
    }
}

const MONO: &str = "JetBrains Mono,Adwaita Mono,Fira Code,DejaVu Sans Mono,monospace";

/// `code` as it stands in a sentence: a little smaller than the words, and
/// with room for its ground beside it. (The room is given to the letters
/// before and after: nothing is there that would be copied along.)
pub fn spaced(m: &str) -> std::borrow::Cow<'_, str> {
    if !m.contains("<tt>") {
        return m.into();
    }
    // a tag, a character (`&amp;` is one)
    let mut bits: Vec<&str> = vec![];
    let mut rest = m;
    while let Some(c) = rest.chars().next() {
        let end = match c { '<' => rest.find('>'), '&' => rest.find(';'), _ => None };
        let n = end.map_or(c.len_utf8(), |e| e + 1);
        bits.push(&rest[..n]);
        rest = &rest[n..];
    }
    let tag = |b: &str| b.len() > 1 && b.starts_with('<');
    let mut wide = vec![false; bits.len()];
    for i in 0..bits.len() {
        let beside = match bits[i] {
            "<tt>" => (0..i).rev().find(|n| !tag(bits[*n])),
            "</tt>" => (i + 1..bits.len()).find(|n| !tag(bits[*n])),
            _ => None,
        };
        if let Some(n) = beside.filter(|n| bits[*n] != "\n") {
            wide[n] = true;
        }
    }
    // (a line never ends inside `-q` or `a/b`: only between the words of code, or in one too long for it. As one word, and not
    // as "no breaks here": of that Pango 1.52 ends the whole program as soon as there is a `|` between two letters)
    let whole = |at: usize| {
        let word = bits[at..].iter().take_while(|b| !tag(b) && !matches!(**b, " " | "\n")).count();
        (word > 0 && word <= 28 && bits[at..at + word].iter().any(|b| !b.starts_with(char::is_alphanumeric))).then_some(at + word)
    };
    let (mut code, mut until) = (false, None);
    let mut out = String::with_capacity(m.len() + 200);
    for (at, (b, wide)) in bits.iter().zip(wide).enumerate() {
        if until == Some(at) {
            out.push_str("</span>");
            until = None;
        }
        if code && (bits[at - 1] == "<tt>" || bits[at - 1] == " ") {
            until = whole(at);
            if until.is_some() { out.push_str("<span segment=\"word\">") }
        }
        code = *b == "<tt>" || code && *b != "</tt>";
        match *b {
            "<tt>" => out.push_str(&format!("<span font_family=\"{MONO}\" size=\"88%\" font_features=\"calt=0,liga=0\">")),
            "</tt>" => out.push_str("</span>"),
            b if wide => out.push_str(&format!("<span letter_spacing=\"{}\">{b}</span>", if b == " " { 4500 } else { 5000 })),
            b => out.push_str(b),
        }
    }
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_beside_code() {
        assert_eq!(spaced("no code &amp; none"), "no code &amp; none");
        let s = |t: &str| spaced(t).replace(&format!(" font_family=\"{MONO}\" size=\"88%\" font_features=\"calt=0,liga=0\""), "").replace(" letter_spacing=\"4500\"", "+").replace(" letter_spacing=\"5000\"", "+");
        assert_eq!(s("a <tt>b c</tt>, d"), "a<span+> </span><span>b c</span><span+>,</span> d");
        let one = "<span segment=\"word\">";
        assert_eq!(s("<tt>grep -q b&lt;c x</tt>"), format!("<span>grep {one}-q</span> {one}b&lt;c</span> x</span>"));
        assert_eq!(s(&format!("<tt>{}/b</tt>", "a".repeat(40))), format!("<span>{}/b</span>", "a".repeat(40)));
        assert_eq!(s("<b><tt>b</tt></b>&amp;d"), "<b><span>b</span></b><span+>&amp;</span>d");
        assert_eq!(s("a\n<tt>b</tt>\nc"), "a\n<span>b</span>\nc");
    }
}
