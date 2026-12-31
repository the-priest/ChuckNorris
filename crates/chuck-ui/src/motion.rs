//! How things get from one state to the next: what changes its place goes there, a new look melts out of the old
//! one, the mark of what is chosen glides to the next one, and what is at work has light passing over it. All of it
//! is only painted: where things are is right at once, for whoever clicks or types meanwhile.

use crate::pick::Spring;
use adw::prelude::AnimationExt;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How long the way to another place takes, and an old look to be gone, in seconds.
const WAY: f64 = 0.46;
const MELT: f64 = 0.26;

/// Fast at first, and softly to its end.
fn settling(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

/// What of `w` is to be seen in its window, and as much again above and below it (it may be scrolled before it is painted
/// anew). What is see-through is painted into a picture of its own first: of a very long text that would be one of hundreds
/// of megabytes, and where a graphics card has no room for it, GTK ends the program.
pub fn seen(w: &impl IsA<gtk::Widget>) -> Option<graphene::Rect> {
    let w = w.upcast_ref::<gtk::Widget>();
    let all = w.root()?.upcast_ref::<gtk::Widget>().compute_bounds(w)?;
    let mine = graphene::Rect::new(0.0, 0.0, w.width() as f32, w.height() as f32);
    mine.intersection(&all.inset_r(0.0, -all.height()))
}

/// How long since the last picture, in seconds.
fn since(last: &Cell<Option<i64>>, clock: &gdk::FrameClock) -> f64 {
    let now = clock.frame_time();
    last.replace(Some(now)).map_or(0.0, |l| (now - l) as f64 / 1e6)
}

mod soft {
    use super::*;

    #[derive(Default)]
    pub struct Soft {
        pub(super) child: RefCell<Option<gtk::Widget>>,
        /// How far from its place it is painted: at the start of the way, and now.
        pub(super) from: Cell<f64>,
        pub(super) off: Cell<f64>,
        pub(super) gone: Cell<f64>,
        /// What it looked like, how much of that is still to be seen, and how long it takes to be gone.
        pub(super) old: RefCell<Option<gdk::Paintable>>,
        pub(super) left: Cell<f64>,
        pub(super) takes: Cell<f64>,
        pub(super) ticks: RefCell<Option<gtk::TickCallbackId>>,
        /// The way begins when it has its new place.
        pub(super) waits: RefCell<Option<(gdk::FrameClock, glib::SignalHandlerId)>>,
        /// Which way that is, of all it ever went.
        pub(super) turn: Cell<u32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Soft {
        const NAME: &'static str = "ChuckSoft";
        type Type = super::Soft;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<gtk::BinLayout>();
        }
    }

    impl ObjectImpl for Soft {
        /// (for whoever has to see it: a test)
        fn properties() -> &'static [glib::ParamSpec] {
            static ALL: std::sync::OnceLock<Vec<glib::ParamSpec>> = std::sync::OnceLock::new();
            ALL.get_or_init(|| ["off", "old"].iter().map(|n| glib::ParamSpecDouble::builder(n).read_only().build()).collect())
        }

        fn property(&self, _: usize, what: &glib::ParamSpec) -> glib::Value {
            if what.name() == "off" { self.off.get().to_value() } else { self.old.borrow().as_ref().map_or(0.0, |_| self.left.get()).to_value() }
        }

        fn dispose(&self) {
            self.obj().no_longer_waits();
            if let Some(c) = self.child.take() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Soft {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            let Some(c) = self.child.borrow().clone() else { return };
            // (whole pixels: letters between two of them are blurred)
            let by = self.off.get().round() as f32;
            s.save();
            s.translate(&graphene::Point::new(0.0, by));
            me.snapshot_child(&c, s);
            s.restore();
            if let Some(old) = self.old.borrow().as_ref() {
                if let Some(seen) = seen(&*me) {
                    s.push_opacity(self.left.get().clamp(0.0, 1.0));
                    s.push_clip(&seen);
                    old.snapshot(s, me.width() as f64, me.height() as f64);
                    s.pop();
                    s.pop();
                }
            }
        }

        fn unmap(&self) {
            self.obj().still();
            self.parent_unmap();
        }
    }
}

glib::wrapper! {
    /// Goes to its new place, and into its new look. What `melts` with the colours has the ground it stands on for its own.
    pub struct Soft(ObjectSubclass<soft::Soft>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Soft {
    pub fn new(child: &impl IsA<gtk::Widget>) -> Soft {
        let s: Soft = glib::Object::new();
        child.as_ref().set_parent(&s);
        s.imp().child.replace(Some(child.as_ref().clone()));
        s
    }

    /// It stands empty, and what was in it is on its own.
    pub fn leave(&self) -> Option<gtk::Widget> {
        self.imp().child.take().inspect(|c| c.unparent())
    }

    fn no_longer_waits(&self) {
        if let Some((clock, id)) = self.imp().waits.take() {
            clock.disconnect(id);
        }
    }

    /// It is where it is and looks as it looks.
    fn still(&self) {
        let me = self.imp();
        self.no_longer_waits();
        if let Some(id) = me.ticks.take() {
            id.remove();
        }
        me.off.set(0.0);
        me.old.take();
    }

    fn place(&self) -> Option<f64> {
        let root = self.root()?;
        let child = self.imp().child.borrow().clone()?;
        Some(child.compute_point(&root, &graphene::Point::zero())?.y() as f64)
    }

    /// Call this right before it gets another place: it goes there instead of being there.
    pub fn moves(&self) {
        let me = self.imp();
        self.no_longer_waits();
        let (Some(clock), Some(before)) = (self.frame_clock(), self.place().filter(|_| self.is_mapped() && crate::glyphs::animations_on())) else { return };
        // (on its way already: from where it is to be seen)
        let before = before + me.off.get();
        let (s, tries, turn) = (self.downgrade(), Cell::new(0), me.turn.get() + 1);
        me.turn.set(turn);
        // (between working out where things go and painting them)
        let id = clock.connect_layout(move |_| {
            let Some(s) = s.upgrade() else { return };
            let by = s.place().map_or(0.0, |now| before - now);
            if by.abs() < 1.0 && tries.replace(tries.get() + 1) < 4 {
                return;
            }
            let me = s.imp();
            // (it takes itself away when it is through, not while it runs; and only itself: a busy computer comes to that
            // when it may have been told to go somewhere else)
            let w = s.downgrade();
            glib::idle_add_local_once(move || if let Some(s) = w.upgrade().filter(|s| s.imp().turn.get() == turn) { s.no_longer_waits() });
            if tries.replace(100) >= 100 || by.abs() < 1.0 {
                return;
            }
            me.from.set(by);
            me.off.set(by);
            me.gone.set(0.0);
            s.runs();
        });
        me.waits.replace(Some((clock, id)));
    }

    /// Call this right before it looks different: the old look melts away.
    pub fn melts(&self) {
        self.melts_in(MELT);
    }

    /// As that, but what comes is something else: the old thing is out of its way sooner.
    pub fn gives_way(&self) {
        self.melts_in(MELT * 0.45);
    }

    fn melts_in(&self, takes: f64) {
        let me = self.imp();
        // (twice in a moment: the first time it still looked as it did)
        if !self.is_mapped() || !crate::glyphs::animations_on() || self.width() == 0 || me.old.borrow().is_some() && me.left.get() >= 1.0 {
            return;
        }
        // (with what it stands on, and with what is left of an older look)
        let now = gtk::WidgetPaintable::new(Some(self)).current_image();
        me.old.replace(Some(now));
        me.left.set(1.0);
        me.takes.set(takes);
        self.runs();
    }

    fn runs(&self) {
        let me = self.imp();
        self.queue_draw();
        if me.ticks.borrow().is_some() {
            return;
        }
        let last = Cell::new(None::<i64>);
        let id = self.add_tick_callback(move |s, clock| {
            let (me, dt) = (s.imp(), since(&last, clock).min(0.1));
            if me.off.get() != 0.0 {
                let t = me.gone.get() + dt / WAY;
                me.gone.set(t);
                me.off.set(if t >= 1.0 { 0.0 } else { me.from.get() * (1.0 - settling(t)) });
            }
            if me.old.borrow().is_some() {
                let left = me.left.get() - dt / me.takes.get().max(0.01);
                me.left.set(left);
                if left <= 0.0 {
                    me.old.take();
                }
            }
            s.queue_draw();
            if me.off.get() == 0.0 && me.old.borrow().is_none() {
                me.ticks.take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        me.ticks.replace(Some(id));
    }
}

/// One after the other they rise into their places, as the first screen begins.
pub fn rise(all: &[gtk::Widget]) {
    const STEPS: [&str; 4] = ["rise-1", "rise-2", "rise-3", "rise-4"];
    for (w, class) in all.iter().zip(STEPS) {
        w.add_css_class(class);
        let begun = Rc::new(Cell::new(false));
        // (counted from when it can be seen: a window takes its time to open. And only once: not each time it is shown again)
        let count = move |w: &gtk::Widget| {
            if begun.replace(true) {
                return;
            }
            let w = w.downgrade();
            glib::timeout_add_local_once(std::time::Duration::from_millis(1400), move || if let Some(w) = w.upgrade() { w.remove_css_class(class) });
        };
        if w.is_mapped() {
            count(w);
        } else {
            w.connect_map(count);
        }
    }
}

/// The colours change: every window, and what is open over it, melts from the old ones into the new ones.
pub fn look_changes() {
    fn all(w: &gtk::Widget) {
        if let Some(s) = w.downcast_ref::<Soft>().filter(|s| s.has_css_class("melts")) {
            return s.melts();
        }
        std::iter::successors(w.first_child(), |c| c.next_sibling()).for_each(|c| all(&c));
    }
    gtk::Window::list_toplevels().iter().filter(|w| w.is_mapped()).for_each(all);
}

type Which = Rc<dyn Fn(&gtk::Widget) -> Option<gtk::Widget>>;

mod marked {
    use super::*;

    #[derive(Default)]
    pub struct Marked {
        pub(super) child: RefCell<Option<gtk::Widget>>,
        pub(super) which: RefCell<Option<Which>>,
        pub(super) round: Cell<f32>,
        /// The upper and the lower edge of the mark, how much of it is to be seen, and its left edge and width.
        pub(super) top: Cell<Spring>,
        pub(super) end: Cell<Spring>,
        pub(super) seen: Cell<Spring>,
        pub(super) across: Cell<(f32, f32)>,
        pub(super) ticks: RefCell<Option<gtk::TickCallbackId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Marked {
        const NAME: &'static str = "ChuckMarked";
        type Type = super::Marked;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<gtk::BinLayout>();
            klass.set_css_name("marked");
        }
    }

    impl ObjectImpl for Marked {
        /// (for whoever has to see it: a test)
        fn properties() -> &'static [glib::ParamSpec] {
            static ALL: std::sync::OnceLock<Vec<glib::ParamSpec>> = std::sync::OnceLock::new();
            ALL.get_or_init(|| ["top", "end", "seen"].iter().map(|n| glib::ParamSpecDouble::builder(n).read_only().build()).collect())
        }

        fn property(&self, _: usize, what: &glib::ParamSpec) -> glib::Value {
            match what.name() { "top" => &self.top, "end" => &self.end, _ => &self.seen }.get().at.to_value()
        }

        fn dispose(&self) {
            if let Some(c) = self.child.take() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Marked {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            me.aim();
            let (top, end, seen, (x, w)) = (self.top.get(), self.end.get(), self.seen.get().at.clamp(0.0, 1.0) as f32, self.across.get());
            if seen > 0.0 && end.at > top.at {
                let r = graphene::Rect::new(x, top.at as f32, w, (end.at - top.at) as f32);
                let ink = me.color();
                s.push_rounded_clip(&gsk::RoundedRect::from_rect(r, self.round.get()));
                s.append_color(&gdk::RGBA::new(ink.red(), ink.green(), ink.blue(), ink.alpha() * seen), &r);
                s.pop();
            }
            self.parent_snapshot(s);
        }

        fn unmap(&self) {
            // (shown again, it is there at once)
            self.seen.set(Spring::default());
            if let Some(id) = self.ticks.take() {
                id.remove();
            }
            self.parent_unmap();
        }
    }
}

glib::wrapper! {
    /// A list whose mark, behind the row that is chosen, glides from one to the next. Its colour is this one's `color`.
    pub struct Marked(ObjectSubclass<marked::Marked>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Marked {
    /// `which`: the row that is chosen, asked every time the list is painted.
    pub fn new(child: &impl IsA<gtk::Widget>, round: f32, which: impl Fn(&gtk::Widget) -> Option<gtk::Widget> + 'static) -> Marked {
        let m: Marked = glib::Object::new();
        child.as_ref().set_parent(&m);
        let me = m.imp();
        me.child.replace(Some(child.as_ref().clone()));
        me.which.replace(Some(Rc::new(which)));
        me.round.set(round);
        m
    }

    /// A list box with one row selected.
    pub fn list(list: &gtk::ListBox, round: f32) -> Marked {
        list.add_css_class("has-mark");
        Marked::new(list, round, |l| l.downcast_ref::<gtk::ListBox>()?.selected_row().map(|r| r.upcast()))
    }

    /// Where the mark has to be.
    fn aim(&self) {
        let me = self.imp();
        let Some(c) = me.child.borrow().clone() else { return };
        let which = me.which.borrow().clone();
        let row = which.and_then(|f| f(&c)).filter(|r| r.is_mapped() && r.height() > 0);
        let at = row.as_ref().and_then(|r| r.compute_bounds(self));
        let (mut top, mut end, mut seen) = (me.top.get(), me.end.get(), me.seen.get());
        // (nothing was marked: it doesn't come flying from where the last one was)
        let new = seen.at < 0.05;
        match at {
            Some(r) => {
                me.across.set((r.x(), r.width()));
                (top.to, end.to, seen.to) = (r.y() as f64, (r.y() + r.height()) as f64, 1.0);
                if new {
                    top.rest();
                    end.rest();
                }
            }
            None => seen.to = 0.0,
        }
        if !crate::glyphs::animations_on() || new && me.ticks.borrow().is_none() {
            top.rest();
            end.rest();
            seen.rest();
        }
        me.top.set(top);
        me.end.set(end);
        me.seen.set(seen);
        if me.ticks.borrow().is_some() || top.at == top.to && end.at == end.to && seen.at == seen.to {
            return;
        }
        let last = Cell::new(None::<i64>);
        let id = self.add_tick_callback(move |m, clock| {
            let (me, dt) = (m.imp(), since(&last, clock).min(0.1));
            let (mut top, mut end, mut seen) = (me.top.get(), me.end.get(), me.seen.get());
            // (the edge in front runs ahead: it stretches on its way, and settles)
            let (a, b) = if end.to > end.at { (1.5, 2.1) } else { (2.1, 1.5) };
            let done = [top.step(dt * a), end.step(dt * b), seen.step(dt * 1.5)];
            me.top.set(top);
            me.end.set(end);
            me.seen.set(seen);
            m.queue_draw();
            if done == [true; 3] {
                me.ticks.take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        me.ticks.replace(Some(id));
    }
}

mod lit {
    use super::*;

    #[derive(Default)]
    pub struct Lit {
        pub(super) child: RefCell<Option<gtk::Widget>>,
        pub(super) began: Cell<i64>,
        pub(super) now: Cell<i64>,
        pub(super) drawn: Cell<i64>,
        pub(super) ticks: RefCell<Option<gtk::TickCallbackId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Lit {
        const NAME: &'static str = "ChuckLit";
        type Type = super::Lit;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<gtk::BinLayout>();
            klass.set_css_name("lit");
        }
    }

    impl ObjectImpl for Lit {
        fn dispose(&self) {
            if let Some(c) = self.child.take() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Lit {
        fn map(&self) {
            self.parent_map();
            if !crate::glyphs::animations_on() {
                return;
            }
            let id = self.obj().add_tick_callback(|l, clock| {
                let (me, now) = (l.imp(), clock.frame_time());
                if me.began.get() == 0 {
                    me.began.set(now);
                }
                me.now.set(now);
                // (thirty pictures a second are enough for a soft light, and it rests between two of them)
                let on = passes((now - me.began.get()) as f64 / 1e6).is_some();
                if now - me.drawn.get() >= 32_000 && (on || me.drawn.get() != 0) {
                    me.drawn.set(if on { now } else { 0 });
                    l.queue_draw();
                }
                glib::ControlFlow::Continue
            });
            self.ticks.replace(Some(id));
        }

        fn unmap(&self) {
            if let Some(id) = self.ticks.take() {
                id.remove();
            }
            self.parent_unmap();
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            self.parent_snapshot(s);
            let Some(at) = passes((self.now.get() - self.began.get()) as f64 / 1e6) else { return };
            let (w, h) = (me.width() as f32, me.height() as f32);
            // (the words themselves, once more, in light: only where it passes)
            let (broad, light) = (90.0f32, me.color());
            let x = -broad + (w.min(520.0) + broad * 2.0) * at as f32;
            let none = gdk::RGBA::new(light.red(), light.green(), light.blue(), 0.0);
            let all = graphene::Rect::new((x - broad).max(0.0), 0.0, ((x + broad).min(w) - (x - broad).max(0.0)).max(0.0), h);
            if all.width() <= 0.0 {
                return;
            }
            s.push_mask(gsk::MaskMode::Alpha);
            s.push_clip(&all);
            self.parent_snapshot(s);
            s.pop();
            s.pop();
            s.append_linear_gradient(&all, &graphene::Point::new(x - broad, 0.0), &graphene::Point::new(x + broad, h * 0.6),
                                     &[gsk::ColorStop::new(0.0, none), gsk::ColorStop::new(0.5, light), gsk::ColorStop::new(1.0, none)]);
            s.pop();
        }
    }
}

/// Where the light is that many seconds after the work began: 0 to 1, or nowhere.
fn passes(t: f64) -> Option<f64> {
    const EVERY: f64 = 2.4;
    const TAKES: f64 = 1.5;
    let t = (t - 0.5).rem_euclid(EVERY) / TAKES;
    (t < 1.0).then_some(t * t * (3.0 - 2.0 * t))
}

glib::wrapper! {
    /// Light passes over the words of what is at work. Its colour is this one's `color`.
    pub struct Lit(ObjectSubclass<lit::Lit>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Lit {
    pub fn new(child: &impl IsA<gtk::Widget>) -> Lit {
        let l: Lit = glib::Object::new();
        child.as_ref().set_parent(&l);
        l.imp().child.replace(Some(child.as_ref().clone()));
        l
    }
}

/// A bar that fills (or empties) to there, instead of being there.
pub fn fills(bar: &gtk::ProgressBar, to: f64) {
    let from = bar.fraction();
    if (from - to).abs() < 0.004 || !bar.is_mapped() {
        return bar.set_fraction(to);
    }
    let w = bar.downgrade();
    let t = adw::CallbackAnimationTarget::new(move |v| if let Some(b) = w.upgrade() { b.set_fraction(v.clamp(0.0, 1.0)) });
    adw::TimedAnimation::builder().widget(bar).value_from(from).value_to(to).duration(700).easing(adw::Easing::EaseOutCubic).target(&t).build().play();
}

/// It comes out of nothing, or goes there, and is out of the way then.
pub fn fades(w: &impl IsA<gtk::Widget>, here: bool) {
    let w = w.upcast_ref::<gtk::Widget>();
    if !w.is_mapped() && !here || !w.root().is_some_and(|r| r.is_mapped()) || !crate::glyphs::animations_on() {
        w.set_opacity(1.0);
        return w.set_visible(here);
    }
    let from = if here && !w.is_visible() { 0.0 } else { w.opacity() };
    w.set_opacity(from);
    w.set_visible(true);
    let x = w.downgrade();
    let t = adw::CallbackAnimationTarget::new(move |v| if let Some(w) = x.upgrade() { w.set_opacity(v) });
    let a = adw::TimedAnimation::builder().widget(w).value_from(from).value_to(if here { 1.0 } else { 0.0 })
        .duration(if here { 420 } else { 200 }).easing(adw::Easing::EaseOutCubic).target(&t).build();
    let x = w.downgrade();
    a.connect_done(move |_| if let Some(w) = x.upgrade().filter(|_| !here) {
        w.set_visible(false);
        w.set_opacity(1.0);
    });
    a.play();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_begins_fast_and_ends_softly() {
        assert_eq!((settling(0.0), settling(1.0), settling(7.0)), (0.0, 1.0, 1.0));
        let steps: Vec<f64> = (0..20).map(|i| settling((i + 1) as f64 / 20.0) - settling(i as f64 / 20.0)).collect();
        assert!(steps.windows(2).all(|w| w[1] < w[0]), "{steps:?}");
    }

    #[test]
    fn light_passes_and_rests() {
        let at: Vec<Option<f64>> = (0..480).map(|i| passes(i as f64 / 100.0)).collect();
        assert!(at[60] < at[100] && at[100] < at[180]);
        assert!(at[200].is_none() && at[230].is_none() && at[300].is_some());
        assert!(at.iter().flatten().all(|x| (0.0..=1.0).contains(x)));
    }
}
