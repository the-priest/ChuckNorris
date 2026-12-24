//! Things side by side, as many to a line as there is room for. Each has the least size it asks for (a picture would
//! like to be as large as it is).

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};
use std::cell::Cell;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Wrap {
        /// The lines stand at the right side.
        pub(super) right: Cell<bool>,
        pub(super) gap: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Wrap {
        const NAME: &'static str = "ChuckWrap";
        type Type = super::Wrap;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Wrap {
        fn dispose(&self) {
            while let Some(c) = self.obj().first_child() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Wrap {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, way: gtk::Orientation, size: i32) -> (i32, i32, i32, i32) {
            let me = self.obj();
            let gap = self.gap.get();
            if way == gtk::Orientation::Horizontal {
                let all: Vec<i32> = me.all().map(|c| c.measure(way, -1).0).collect();
                let least = all.iter().copied().max().unwrap_or(0);
                let most = all.iter().map(|m| m + gap).sum::<i32>() - gap;
                return (least, most.max(least), -1, -1);
            }
            let tall = me.lines(if size < 0 { i32::MAX } else { size }).iter().map(|l| l.1 + gap).sum::<i32>();
            let tall = (tall - gap).max(0);
            (tall, tall, -1, -1)
        }

        fn size_allocate(&self, w: i32, _: i32, _: i32) {
            let (me, gap) = (self.obj(), self.gap.get());
            let mut y = 0;
            for (line, tall) in me.lines(w) {
                let wide = line.iter().map(|c| c.1 + gap).sum::<i32>() - gap;
                let mut x = if self.right.get() { (w - wide).max(0) } else { 0 };
                for (c, cw) in line {
                    c.allocate(cw, tall, -1, Some(gsk::Transform::new().translate(&graphene::Point::new(x as f32, y as f32))));
                    x += cw + gap;
                }
                y += tall + gap;
            }
        }
    }
}

glib::wrapper! {
    pub struct Wrap(ObjectSubclass<imp::Wrap>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

type Line = (Vec<(gtk::Widget, i32)>, i32);

impl Wrap {
    pub fn new(gap: i32, right: bool) -> Wrap {
        let w: Wrap = glib::Object::new();
        w.imp().gap.set(gap);
        w.imp().right.set(right);
        w
    }

    pub fn append(&self, c: &impl IsA<gtk::Widget>) {
        c.as_ref().set_parent(self);
    }

    pub fn remove(&self, c: &impl IsA<gtk::Widget>) {
        c.as_ref().unparent();
    }

    fn all(&self) -> impl Iterator<Item = gtk::Widget> {
        std::iter::successors(self.first_child(), |c| c.next_sibling()).filter(|c| c.should_layout())
    }

    /// What stands on each line, how wide each is, and how tall the line.
    fn lines(&self, w: i32) -> Vec<Line> {
        let gap = self.imp().gap.get() as i64;
        let mut out: Vec<Line> = Vec::new();
        let mut used = 0i64;
        for c in self.all() {
            let cw = c.measure(gtk::Orientation::Horizontal, -1).0;
            let tall = c.measure(gtk::Orientation::Vertical, cw).0;
            match out.last_mut().filter(|_| used + gap + cw as i64 <= w as i64) {
                Some(l) => {
                    l.0.push((c, cw));
                    l.1 = l.1.max(tall);
                    used += gap + cw as i64;
                }
                None => {
                    out.push((vec![(c, cw)], tall));
                    used = cw as i64;
                }
            }
        }
        out
    }
}

mod whole {
    use super::*;

    #[derive(Default)]
    pub struct AsWide;

    #[glib::object_subclass]
    impl ObjectSubclass for AsWide {
        const NAME: &'static str = "ChuckAsWide";
        type Type = super::AsWide;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for AsWide {
        fn dispose(&self) {
            if let Some(c) = self.obj().first_child() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for AsWide {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            self.obj().first_child().map_or(gtk::SizeRequestMode::ConstantSize, |c| c.request_mode())
        }

        fn measure(&self, way: gtk::Orientation, size: i32) -> (i32, i32, i32, i32) {
            let Some(c) = self.obj().first_child() else { return (0, 0, -1, -1) };
            // (never asked how tall it is when it's narrower than it can be)
            // (nor how wide at some height: see `Words`)
            let size = if way == gtk::Orientation::Vertical && size >= 0 { size.max(c.measure(gtk::Orientation::Horizontal, -1).0) } else { -1 };
            let m = c.measure(way, size);
            (m.0, m.1, -1, -1)
        }

        fn size_allocate(&self, w: i32, h: i32, _: i32) {
            if let Some(c) = self.obj().first_child() {
                c.allocate(w.max(c.measure(gtk::Orientation::Horizontal, -1).0), h, -1, None);
            }
        }
    }

    #[derive(Default)]
    pub struct Gives;

    #[glib::object_subclass]
    impl ObjectSubclass for Gives {
        const NAME: &'static str = "ChuckGives";
        type Type = super::Gives;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Gives {
        fn dispose(&self) {
            if let Some(c) = self.obj().first_child() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Gives {
        fn measure(&self, way: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            let Some(c) = self.obj().first_child() else { return (0, 0, -1, -1) };
            let m = c.measure(way, -1);
            (if way == gtk::Orientation::Horizontal { m.0.min(super::LEAST) } else { m.0 }, m.1, -1, -1)
        }

        fn size_allocate(&self, w: i32, h: i32, _: i32) {
            if let Some(c) = self.obj().first_child() {
                c.allocate(w.max(c.measure(gtk::Orientation::Horizontal, -1).0), h, -1, None);
            }
        }
    }

    #[derive(Default)]
    pub struct AsTall;

    #[glib::object_subclass]
    impl ObjectSubclass for AsTall {
        const NAME: &'static str = "ChuckAsTall";
        type Type = super::AsTall;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for AsTall {
        fn dispose(&self) {
            if let Some(c) = self.obj().first_child() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for AsTall {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, way: gtk::Orientation, size: i32) -> (i32, i32, i32, i32) {
            let Some(c) = self.obj().first_child() else { return (0, 0, -1, -1) };
            let m = c.measure(way, if way == gtk::Orientation::Vertical { size } else { -1 });
            if way == gtk::Orientation::Vertical { (m.1, m.1, -1, -1) } else { (m.0, m.1, -1, -1) }
        }

        fn size_allocate(&self, w: i32, h: i32, _: i32) {
            if let Some(c) = self.obj().first_child() {
                c.allocate(w, h, -1, None);
            }
        }
    }
}

glib::wrapper! {
    /// Something that scrolls, inside of something that scrolls: as tall as it would like to be. (The outer one
    /// gives it the least it can do with, a few lines, as soon as there isn't room for everything.)
    pub struct AsTall(ObjectSubclass<whole::AsTall>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

glib::wrapper! {
    /// A side of the window that is never narrower than it can be, whatever it is given: what doesn't fit is cut off. (When
    /// the window gets narrow in one go, unmaximized or put beside another, libadwaita lays it out once the way it was before
    /// it lets the sides float: they get what the middle leaves over, a few pixels.)
    pub struct AsWide(ObjectSubclass<whole::AsWide>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// What a row that gives way asks for at least: the narrowest window has that much.
const LEAST: i32 = 340;

glib::wrapper! {
    /// A row whose words are taken out by themselves when it gets too narrow for them: it doesn't hold the window apart
    /// for the words it had a moment ago. (They go before anything is painted.)
    pub struct Gives(ObjectSubclass<whole::Gives>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Gives {
    pub fn new(c: &impl IsA<gtk::Widget>) -> Gives {
        let t: Gives = glib::Object::builder().property("overflow", gtk::Overflow::Hidden).build();
        c.as_ref().set_parent(&t);
        t
    }
}

impl AsWide {
    pub fn new(c: &impl IsA<gtk::Widget>) -> AsWide {
        let t: AsWide = glib::Object::builder().property("overflow", gtk::Overflow::Hidden).build();
        c.as_ref().set_parent(&t);
        t
    }
}

impl AsTall {
    pub fn new(c: &impl IsA<gtk::Widget>) -> AsTall {
        let t: AsTall = glib::Object::new();
        c.as_ref().set_parent(&t);
        t
    }
}
