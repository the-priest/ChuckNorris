//! A line that opens: what is under it slides out of it and back in, and its arrow turns.

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, prelude::*};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How long that takes, in seconds.
const TAKES: f64 = 0.19;

type Told = Rc<dyn Fn(&Unfold)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Unfold {
        pub(super) head: RefCell<Option<gtk::Button>>,
        pub(super) child: RefCell<Option<gtk::Widget>>,
        pub(super) words: RefCell<Option<gtk::Label>>,
        pub(super) expanded: Cell<bool>,
        /// How far it is open, 0 to 1.
        pub(super) open: Cell<f64>,
        pub(super) ticks: RefCell<Option<gtk::TickCallbackId>>,
        pub(super) shut: RefCell<Option<Told>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Unfold {
        const NAME: &'static str = "ChuckUnfold";
        type Type = super::Unfold;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("unfold");
            klass.set_accessible_role(gtk::AccessibleRole::Group);
        }
    }

    impl ObjectImpl for Unfold {
        fn properties() -> &'static [glib::ParamSpec] {
            static ALL: std::sync::OnceLock<Vec<glib::ParamSpec>> = std::sync::OnceLock::new();
            ALL.get_or_init(|| vec![glib::ParamSpecBoolean::builder("expanded").explicit_notify().build()])
        }

        fn property(&self, _: usize, _: &glib::ParamSpec) -> glib::Value {
            self.expanded.get().to_value()
        }

        fn set_property(&self, _: usize, v: &glib::Value, _: &glib::ParamSpec) {
            self.obj().set_expanded(v.get().unwrap_or(false));
        }

        fn dispose(&self) {
            if let Some(h) = self.head.take() {
                h.unparent();
            }
            if let Some(c) = self.child.take() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Unfold {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, way: gtk::Orientation, size: i32) -> (i32, i32, i32, i32) {
            // (as wide at every height: to find out, a label would be laid out in one width after the other)
            let size = if way == gtk::Orientation::Horizontal { -1 } else { size };
            let head = self.head.borrow().as_ref().map_or((0, 0), |h| { let m = h.measure(way, size); (m.0, m.1) });
            let open = self.open.get();
            let child = self.child.borrow().as_ref().filter(|_| open > 0.0).map_or((0, 0), |c| { let m = c.measure(way, size); (m.0, m.1) });
            if way == gtk::Orientation::Horizontal {
                return (head.0.max(child.0), head.1.max(child.1), -1, -1);
            }
            let of = |n: i32| (n as f64 * eased(open)).round() as i32;
            (head.0 + of(child.0), head.1 + of(child.1), -1, -1)
        }

        fn size_allocate(&self, w: i32, _: i32, _: i32) {
            let Some(head) = self.head.borrow().clone() else { return };
            let h = head.measure(gtk::Orientation::Vertical, w).1;
            head.allocate(w, h, -1, None);
            if let Some(c) = self.child.borrow().as_ref() {
                c.set_child_visible(self.open.get() > 0.0);
                if self.open.get() > 0.0 {
                    let tall = c.measure(gtk::Orientation::Vertical, w).1;
                    c.allocate(w, tall, -1, Some(gtk::gsk::Transform::new().translate(&graphene::Point::new(0.0, h as f32))));
                }
            }
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            let (Some(head), open) = (self.head.borrow().clone(), self.open.get()) else { return };
            me.snapshot_child(&head, s);
            let Some(child) = self.child.borrow().clone().filter(|_| open > 0.0) else { return };
            if open >= 1.0 {
                return me.snapshot_child(&child, s);
            }
            let top = head.height() as f32;
            let under = graphene::Rect::new(0.0, top, me.width() as f32, (me.height() as f32 - top).max(0.0));
            let Some(seen) = crate::motion::seen(&*me).and_then(|s| s.intersection(&under)) else { return };
            s.push_opacity(eased(open));
            s.push_clip(&seen);
            me.snapshot_child(&child, s);
            s.pop();
            s.pop();
        }

        fn unmap(&self) {
            // (what isn't seen has got there)
            if let Some(t) = self.ticks.take() {
                t.remove();
                self.open.set(if self.expanded.get() { 1.0 } else { 0.0 });
            }
            self.parent_unmap();
        }
    }
}

/// Fast at first, slow at the end.
fn eased(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

glib::wrapper! {
    pub struct Unfold(ObjectSubclass<imp::Unfold>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Unfold {
    /// With these words on it, the arrow before them.
    pub fn new(words: &str) -> Unfold {
        let l = gtk::Label::builder().label(words).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
        let u = Unfold::with(l.upcast_ref(), false);
        u.imp().words.replace(Some(l));
        u
    }

    /// `head` is what is always seen. The arrow stands before it, or `at_end`.
    pub fn with(head: &gtk::Widget, at_end: bool) -> Unfold {
        let u: Unfold = glib::Object::new();
        // (a grid: a newer GTK makes a horizontal box with a goal's words in it as tall as they are with one letter to a line)
        let line = gtk::Grid::builder().column_spacing(8).build();
        let arrow = crate::icons::image("right");
        arrow.add_css_class("unfold-arrow");
        arrow.set_valign(gtk::Align::Center);
        head.set_hexpand(true);
        line.attach(head, 1, 0, 1, 1);
        line.attach(&arrow, if at_end { 2 } else { 0 }, 0, 1, 1);
        let b = gtk::Button::builder().child(&line).build();
        b.add_css_class("unfold-head");
        b.set_parent(&u);
        let me = u.downgrade();
        b.connect_clicked(move |_| if let Some(me) = me.upgrade() {
            me.set_expanded(!me.is_expanded());
        });
        b.update_state(&[gtk::accessible::State::Expanded(Some(false))]);
        u.imp().head.replace(Some(b));
        u
    }

    pub fn label(&self) -> Option<glib::GString> {
        self.imp().words.borrow().as_ref().map(|l| l.label())
    }

    pub fn set_label(&self, words: &str) {
        if let Some(l) = self.imp().words.borrow().as_ref() {
            l.set_label(words);
        }
    }

    pub fn child(&self) -> Option<gtk::Widget> {
        self.imp().child.borrow().clone()
    }

    pub fn set_child(&self, child: &impl IsA<gtk::Widget>) {
        let child = child.upcast_ref::<gtk::Widget>();
        if let Some(old) = self.imp().child.take() {
            old.unparent();
        }
        child.set_parent(self);
        child.set_child_visible(self.imp().open.get() > 0.0);
        self.imp().child.replace(Some(child.clone()));
        self.queue_resize();
    }

    pub fn is_expanded(&self) -> bool {
        self.imp().expanded.get()
    }

    pub fn connect_expanded_notify(&self, f: impl Fn(&Unfold) + 'static) {
        self.connect_notify_local(Some("expanded"), move |u, _| f(u));
    }

    /// Run when it is all the way in again: what was under it may go.
    pub fn connect_shut(&self, f: impl Fn(&Unfold) + 'static) {
        self.imp().shut.replace(Some(Rc::new(f)));
    }

    pub fn set_expanded(&self, to: bool) {
        let me = self.imp();
        if me.expanded.replace(to) == to {
            return;
        }
        if to { self.add_css_class("open") } else { self.remove_css_class("open") }
        if to { crate::glide::grows(self) }
        if let Some(b) = me.head.borrow().as_ref() {
            b.update_state(&[gtk::accessible::State::Expanded(Some(to))]);
        }
        self.notify("expanded");
        if !self.is_mapped() || !crate::glyphs::animations_on() {
            me.open.set(if to { 1.0 } else { 0.0 });
            return self.arrived();
        }
        // (there from the first moment on: whoever wants to go to what is in it can)
        if to && me.open.get() == 0.0 {
            me.open.set(0.001);
            if let Some(c) = me.child.borrow().as_ref() {
                c.set_child_visible(true);
            }
        }
        self.queue_resize();
        if me.ticks.borrow().is_some() {
            return;
        }
        let last = Cell::new(None::<i64>);
        let id = self.add_tick_callback(move |u, clock| {
            let (me, now) = (u.imp(), clock.frame_time());
            let dt = last.replace(Some(now)).map_or(0.0, |l| (now - l) as f64 / 1e6);
            let to = me.expanded.get();
            let open = me.open.get() + if to { dt / TAKES } else { -dt / TAKES };
            if (to && open >= 1.0) || (!to && open <= 0.0) {
                me.open.set(if to { 1.0 } else { 0.0 });
                me.ticks.take();
                u.arrived();
                return glib::ControlFlow::Break;
            }
            me.open.set(open.max(0.001));
            u.queue_resize();
            glib::ControlFlow::Continue
        });
        me.ticks.replace(Some(id));
    }

    /// Open or shut without anything moving: it was so before.
    pub fn be(&self, open: bool) {
        self.set_expanded(open);
        if let Some(t) = self.imp().ticks.take() {
            t.remove();
        }
        self.imp().open.set(if open { 1.0 } else { 0.0 });
        self.arrived();
    }

    fn arrived(&self) {
        let me = self.imp();
        let open = me.open.get() > 0.0;
        if let Some(c) = me.child.borrow().as_ref() {
            c.set_child_visible(open);
        }
        self.queue_resize();
        let told = me.shut.borrow().clone();
        if let Some(f) = told.filter(|_| !open) {
            f(self);
        }
    }
}
