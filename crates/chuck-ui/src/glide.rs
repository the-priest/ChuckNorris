//! The conversation glides. When something is added at its end, everything
//! above it makes room; done in one step, a page jumps. Where things are is
//! right at once (the view is at the end in every single picture); only what
//! is painted catches up, in a fraction of a second.

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, prelude::*};
use std::cell::{Cell, RefCell};

/// How long it takes to get most of the way, in seconds.
const EASE: f64 = 0.055;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Glide {
        /// How far from its place it is painted.
        pub off: Cell<f64>,
        /// Nothing glides before then: a conversation that was just opened is simply there.
        pub rests: Cell<i64>,
        pub child: RefCell<Option<gtk::Widget>>,
        pub ticks: RefCell<Option<gtk::TickCallbackId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Glide {
        const NAME: &'static str = "ChuckGlide";
        type Type = super::Glide;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<gtk::BinLayout>();
        }
    }

    impl ObjectImpl for Glide {
        /// (for whoever has to see it: a test)
        fn properties() -> &'static [glib::ParamSpec] {
            static ALL: std::sync::OnceLock<Vec<glib::ParamSpec>> = std::sync::OnceLock::new();
            ALL.get_or_init(|| vec![glib::ParamSpecDouble::builder("off").read_only().build()])
        }

        fn property(&self, _: usize, _: &glib::ParamSpec) -> glib::Value {
            self.off.get().to_value()
        }

        fn dispose(&self) {
            if let Some(c) = self.child.take() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Glide {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let Some(c) = self.child.borrow().clone() else { return };
            // (whole pixels: letters between two of them are blurred)
            let by = self.off.get().round() as f32;
            if by == 0.0 {
                return self.obj().snapshot_child(&c, s);
            }
            s.save();
            s.translate(&graphene::Point::new(0.0, by));
            self.obj().snapshot_child(&c, s);
            s.restore();
        }

        fn unmap(&self) {
            self.off.set(0.0);
            self.parent_unmap();
        }
    }
}

glib::wrapper! {
    pub struct Glide(ObjectSubclass<imp::Glide>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Glide {
    pub fn new(child: &impl IsA<gtk::Widget>) -> Glide {
        let g: Glide = glib::Object::new();
        child.as_ref().set_parent(&g);
        g.imp().child.replace(Some(child.as_ref().clone()));
        g.rest();
        g
    }

    /// What is there now is there, and what comes in the next moment, too.
    pub fn rest(&self) {
        self.imp().rests.set(glib::monotonic_time() + 400_000);
        self.imp().off.set(0.0);
    }

    /// Everything has moved up by that much (down, if it is less than nothing) to make room: it goes there now.
    pub fn moved(&self, by: f64, page: f64) {
        let me = self.imp();
        // (it is never further behind than that, however fast more comes in: the end is to be seen)
        let most = page * 0.7;
        // (what is more than that has to be made up for at once)
        let off = (me.off.get() + by).clamp(-most, most);
        if by == 0.0 || !self.is_mapped() || !crate::glyphs::animations_on() || glib::monotonic_time() < me.rests.get() {
            if by != 0.0 {
                me.off.set(0.0);
            }
            return;
        }
        me.off.set(off);
        if me.ticks.borrow().is_some() {
            return;
        }
        let last = Cell::new(None::<i64>);
        let id = self.add_tick_callback(move |g, clock: &gdk::FrameClock| {
            let (me, now) = (g.imp(), clock.frame_time());
            let dt = last.replace(Some(now)).map_or(0.0, |l| (now - l) as f64 / 1e6);
            let off = me.off.get() * (-dt / EASE).exp();
            g.queue_draw();
            if off.abs() >= 0.5 {
                me.off.set(off);
                return glib::ControlFlow::Continue;
            }
            me.off.set(0.0);
            me.ticks.take();
            glib::ControlFlow::Break
        });
        me.ticks.replace(Some(id));
    }
}

/// From how far down things come in, at most (the stylesheet's `arrives`), and a little more.
pub const RISE: f64 = 10.0;

/// On its way in: where it is says nothing about the rest.
pub fn arriving(w: &gtk::Widget) -> bool {
    WAYS.iter().any(|c| w.has_css_class(c))
}

/// Two names for each way in (a style that is there already begins nothing): it appears, or, very tall, it only comes up.
const WAYS: [&str; 4] = ["arrives-a", "arrives-b", "comes-a", "comes-b"];

/// It gets much taller now, and so does all it is in: whatever of that still comes in is there at once. (What is
/// see-through is painted into a picture of its own first, all of it: see `motion::seen`.)
pub fn grows(w: &impl IsA<gtk::Widget>) {
    for w in std::iter::successors(Some(w.as_ref().clone()), |w| w.parent()) {
        WAYS.iter().for_each(|c| w.remove_css_class(c));
    }
}

thread_local!(static TURN: Cell<bool> = const { Cell::new(false) });

/// This was just put there: it appears, where it would be there all at once.
pub fn arrives(w: &impl IsA<gtk::Widget>) {
    let w = w.as_ref();
    let wide = [w.width(), w.parent().map_or(0, |p| p.width())].into_iter().find(|n| *n > 0).unwrap_or(700);
    let least = w.measure(gtk::Orientation::Horizontal, -1).0;
    let room = w.root().map(|r| r.upcast_ref::<gtk::Widget>().height()).filter(|h| *h > 0).unwrap_or(700);
    let tall = w.measure(gtk::Orientation::Vertical, wide.max(least)).1 > 2 * room;
    let name = WAYS[if tall { 2 } else { 0 } + usize::from(TURN.replace(!TURN.get()))];
    WAYS.iter().for_each(|c| w.remove_css_class(c));
    w.add_css_class(name);
    // (and not once more when it was hidden and is shown again)
    let w = w.downgrade();
    glib::timeout_add_local_once(std::time::Duration::from_millis(600), move || {
        if let Some(w) = w.upgrade() {
            w.remove_css_class(name);
        }
    });
}
