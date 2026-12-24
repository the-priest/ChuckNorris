//! A few things side by side of which one is chosen: what marks it glides from one to the other. And a gauge of four
//! bars that says how much.

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A weight on a spring: where it is, how fast it goes there, where it wants to be.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Spring {
    pub at: f64,
    pub to: f64,
    speed: f64,
}

impl Spring {
    /// `dt` seconds later. -> whether it has come to rest.
    pub fn step(&mut self, dt: f64) -> bool {
        const PULL: f64 = 420.0;
        const DRAG: f64 = 33.0;
        // (in small steps: a slow picture must not throw it about)
        let n = (dt / 0.004).ceil().clamp(1.0, 25.0);
        let h = (dt / n).min(0.004);
        for _ in 0..n as usize {
            self.speed += ((self.to - self.at) * PULL - self.speed * DRAG) * h;
            self.at += self.speed * h;
        }
        let rests = (self.to - self.at).abs() < 0.004 && self.speed.abs() < 0.05;
        if rests {
            self.rest();
        }
        rests
    }

    pub fn rest(&mut self) {
        (self.at, self.speed) = (self.to, 0.0);
    }
}

type Told = Rc<dyn Fn(usize)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Pick {
        pub(super) row: RefCell<Option<gtk::Box>>,
        pub(super) all: RefCell<Vec<gtk::ToggleButton>>,
        pub(super) now: Cell<usize>,
        /// The left and the right edge of the mark, in pixels.
        pub(super) mark: Cell<(Spring, Spring)>,
        pub(super) placed: Cell<bool>,
        pub(super) ticks: RefCell<Option<gtk::TickCallbackId>>,
        pub(super) told: RefCell<Option<Told>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Pick {
        const NAME: &'static str = "ChuckPick";
        type Type = super::Pick;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("pick");
            klass.set_accessible_role(gtk::AccessibleRole::RadioGroup);
        }
    }

    impl ObjectImpl for Pick {
        fn dispose(&self) {
            if let Some(r) = self.row.take() {
                r.unparent();
            }
        }
    }

    impl WidgetImpl for Pick {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::ConstantSize
        }

        fn measure(&self, way: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            self.row.borrow().as_ref().map_or((0, 0, -1, -1), |r| r.measure(way, -1))
        }

        fn size_allocate(&self, w: i32, h: i32, _: i32) {
            if let Some(r) = self.row.borrow().as_ref() {
                r.allocate(w, h, -1, None);
            }
            self.obj().aim(!self.placed.replace(true));
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            let (l, r) = self.mark.get();
            let (h, w) = (me.height() as f32, (r.at - l.at) as f32);
            if w > 1.0 {
                let at = gsk::RoundedRect::from_rect(graphene::Rect::new(l.at as f32, 0.0, w, h), 9.0);
                s.append_outset_shadow(&at, &gdk::RGBA::new(0.0, 0.0, 0.0, 0.22), 0.0, 1.0, 0.0, 3.0);
                s.push_rounded_clip(&at);
                s.append_color(&me.color(), at.bounds());
                s.pop();
            }
            self.parent_snapshot(s);
        }

        fn unmap(&self) {
            self.placed.set(false);
            self.parent_unmap();
        }
    }
}

glib::wrapper! {
    pub struct Pick(ObjectSubclass<imp::Pick>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Pick {
    /// `all`: what each looks like, and what it's called.
    pub fn new(all: Vec<(gtk::Widget, &str)>, now: usize) -> Pick {
        let p: Pick = glib::Object::new();
        let row = gtk::Box::builder().homogeneous(true).spacing(2).build();
        row.set_parent(&p);
        for (i, (face, name)) in all.into_iter().enumerate() {
            let b = gtk::ToggleButton::builder().child(&face).active(i == now).hexpand(true).build();
            b.set_accessible_role(gtk::AccessibleRole::Radio);
            b.update_property(&[gtk::accessible::Property::Label(name)]);
            b.add_css_class("pick-one");
            if let Some(first) = p.imp().all.borrow().first() {
                b.set_group(Some(first));
            }
            let me = p.downgrade();
            b.connect_toggled(move |b| if let Some(me) = me.upgrade().filter(|_| b.is_active()) {
                me.took(i);
            });
            row.append(&b);
            p.imp().all.borrow_mut().push(b);
        }
        p.imp().row.replace(Some(row));
        p.imp().now.set(now);
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let me = p.downgrade();
        keys.connect_key_pressed(move |_, k, _, m| {
            let Some(me) = me.upgrade().filter(|_| !m.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK)) else { return glib::Propagation::Proceed };
            let (now, n) = (me.imp().now.get(), me.imp().all.borrow().len());
            let to = match k {
                gdk::Key::Left | gdk::Key::KP_Left => now.saturating_sub(1),
                gdk::Key::Right | gdk::Key::KP_Right => (now + 1).min(n.saturating_sub(1)),
                gdk::Key::Home => 0,
                gdk::Key::End => n.saturating_sub(1),
                _ => return glib::Propagation::Proceed,
            };
            let b = me.imp().all.borrow().get(to).cloned();
            if let Some(b) = b {
                b.set_active(true);
                b.grab_focus();
            }
            glib::Propagation::Stop
        });
        p.add_controller(keys);
        p
    }

    pub fn chosen(&self) -> usize {
        self.imp().now.get()
    }

    pub fn choose(&self, i: usize) {
        let b = self.imp().all.borrow().get(i).cloned();
        if let Some(b) = b {
            b.set_active(true);
        }
    }

    /// The keyboard is at what is chosen.
    pub fn focus(&self) {
        let b = self.imp().all.borrow().get(self.chosen()).cloned();
        if let Some(b) = b {
            b.grab_focus();
        }
    }

    /// Run when another one is chosen.
    pub fn connect_chosen(&self, f: impl Fn(usize) + 'static) {
        self.imp().told.replace(Some(Rc::new(f)));
    }

    fn took(&self, i: usize) {
        if self.imp().now.replace(i) == i {
            return;
        }
        self.aim(false);
        let told = self.imp().told.borrow().clone();
        if let Some(f) = told {
            f(i);
        }
    }

    /// The mark goes to what is chosen (`at_once`: it is there).
    fn aim(&self, at_once: bool) {
        let me = self.imp();
        let Some(b) = me.all.borrow().get(me.now.get()).cloned() else { return };
        let Some(r) = b.compute_bounds(self) else { return };
        let (mut l, mut e) = me.mark.get();
        (l.to, e.to) = (r.x() as f64, (r.x() + r.width()) as f64);
        if at_once || !crate::glyphs::animations_on() || !self.is_mapped() {
            l.rest();
            e.rest();
            me.mark.set((l, e));
            return self.queue_draw();
        }
        me.mark.set((l, e));
        if me.ticks.borrow().is_some() || (l.at == l.to && e.at == e.to) {
            return;
        }
        let last = Cell::new(None::<i64>);
        let id = self.add_tick_callback(move |p, clock| {
            let (me, now) = (p.imp(), clock.frame_time());
            let dt = last.replace(Some(now)).map_or(0.0, |l| (now - l) as f64 / 1e6).min(0.1);
            let (mut l, mut e) = me.mark.get();
            // (the edge in front runs ahead: it stretches on its way, and settles)
            let right = l.to > l.at;
            let done = if right { [e.step(dt * 1.25), l.step(dt)] } else { [l.step(dt * 1.25), e.step(dt)] };
            me.mark.set((l, e));
            p.queue_draw();
            if done == [true, true] {
                me.ticks.take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        me.ticks.replace(Some(id));
    }
}

mod bars {
    use super::*;

    #[derive(Default)]
    pub struct Gauge {
        pub(super) level: Cell<Spring>,
        /// All of them a little: it is left to itself.
        pub(super) by_itself: Cell<Spring>,
        pub(super) ticks: RefCell<Option<gtk::TickCallbackId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Gauge {
        const NAME: &'static str = "ChuckGauge";
        type Type = super::Gauge;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("gauge");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for Gauge {}

    impl WidgetImpl for Gauge {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (16, 16, -1, -1)
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            let (w, h) = (me.width() as f32, me.height() as f32);
            let k = w.min(h) / 16.0;
            let (x0, y1) = ((w - 14.0 * k) / 2.0, (h + 13.0 * k) / 2.0);
            let ink = me.color();
            let (level, own) = (self.level.get().at, self.by_itself.get().at.clamp(0.0, 1.0));
            for i in 0..4 {
                let lit = (level - i as f64).clamp(0.0, 1.0).max(own * 0.62) as f32;
                // (one that lights up grows a little)
                let tall = (4.0 + 3.0 * i as f32) * k;
                let r = graphene::Rect::new(x0 + i as f32 * 3.8 * k, y1 - tall, 2.6 * k, tall);
                s.push_rounded_clip(&gsk::RoundedRect::from_rect(r, 1.3 * k));
                s.append_color(&gdk::RGBA::new(ink.red(), ink.green(), ink.blue(), ink.alpha() * (0.26 + 0.74 * lit)), &r);
                s.pop();
            }
        }
    }
}

glib::wrapper! {
    pub struct Gauge(ObjectSubclass<bars::Gauge>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Gauge {
    /// `level`: 0 to 4 bars; None: left to itself.
    pub fn new(level: Option<u8>) -> Gauge {
        let g: Gauge = glib::Object::new();
        g.set_valign(gtk::Align::Center);
        g.set_halign(gtk::Align::Center);
        g.set(level);
        g
    }

    pub fn set(&self, level: Option<u8>) {
        let me = self.imp();
        let (mut a, mut b) = (me.level.get(), me.by_itself.get());
        (a.to, b.to) = (level.unwrap_or(0) as f64, if level.is_none() { 1.0 } else { 0.0 });
        let still = !self.is_mapped() || !crate::glyphs::animations_on();
        if still {
            a.rest();
            b.rest();
        }
        me.level.set(a);
        me.by_itself.set(b);
        self.queue_draw();
        if still || me.ticks.borrow().is_some() || (a.at == a.to && b.at == b.to) {
            return;
        }
        let last = Cell::new(None::<i64>);
        let id = self.add_tick_callback(move |g, clock| {
            let (me, now) = (g.imp(), clock.frame_time());
            let dt = last.replace(Some(now)).map_or(0.0, |l| (now - l) as f64 / 1e6).min(0.1);
            let (mut a, mut b) = (me.level.get(), me.by_itself.get());
            let done = [a.step(dt), b.step(dt)];
            me.level.set(a);
            me.by_itself.set(b);
            g.queue_draw();
            if done == [true, true] {
                me.ticks.take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        me.ticks.replace(Some(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_gets_there_whatever_the_pictures_come_at() {
        for dt in [0.004, 1.0 / 144.0, 1.0 / 60.0, 1.0 / 20.0, 0.1] {
            let mut s = Spring { at: 0.0, to: 100.0, speed: 0.0 };
            let (mut t, mut most) = (0.0, 0.0f64);
            while !s.step(dt) {
                t += dt;
                most = most.max(s.at);
                assert!(t < 1.5, "at {dt} s a picture it never rests: {s:?}");
            }
            assert!(s.at == 100.0 && most < 106.0, "{dt}: went as far as {most}");
        }
    }
}
