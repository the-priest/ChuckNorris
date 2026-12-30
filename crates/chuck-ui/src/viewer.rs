//! A picture of the conversation, as large as the screen: it grows out of where it stands and goes back there. The wheel
//! or two fingers bring it nearer, the hand moves it, the arrows show the next one.

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, pango, prelude::*};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// What a picture is called, and where it is from.
#[derive(Clone, Debug, Default)]
pub struct About {
    pub path: PathBuf,
    pub title: String,
    /// The page it came from.
    pub page: Option<String>,
}

/// How long it takes to get most of the way, in seconds.
const EASE: f64 = 0.06;
/// How long it takes to open, in seconds.
const OPENS: f64 = 0.24;
const NEAREST: f64 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    /// How much larger than when all of it is seen.
    zoom: f64,
    /// How far its middle is from the window's.
    x: f64,
    y: f64,
}

const WHOLE: Place = Place { zoom: 1.0, x: 0.0, y: 0.0 };

mod imp {
    use super::*;

    pub struct Canvas {
        pub(super) pic: RefCell<Option<gdk::Texture>>,
        /// The one before it, on its way out, and how far that is; to which side.
        pub(super) before: RefCell<Option<gdk::Texture>>,
        pub(super) turned: Cell<f64>,
        pub(super) side: Cell<f64>,
        pub(super) at: Cell<Place>,
        pub(super) goal: Cell<Place>,
        /// 0: where it came from; 1: open.
        pub(super) open: Cell<f64>,
        pub(super) closing: Cell<bool>,
        pub(super) home: Cell<Option<graphene::Rect>>,
        pub(super) ticks: RefCell<Option<gtk::TickCallbackId>>,
        pub(super) closed: RefCell<Option<Box<dyn Fn()>>>,
    }

    impl Default for Canvas {
        fn default() -> Self {
            Canvas { pic: RefCell::default(), before: RefCell::default(), turned: Cell::new(1.0), side: Cell::new(1.0), at: Cell::new(WHOLE), goal: Cell::new(WHOLE),
                     open: Cell::new(0.0), closing: Cell::new(false), home: Cell::new(None), ticks: RefCell::default(), closed: RefCell::default() }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Canvas {
        const NAME: &'static str = "ChuckCanvas";
        type Type = super::Canvas;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Canvas {
        /// (for whoever has to see it: a test)
        fn properties() -> &'static [glib::ParamSpec] {
            static ALL: std::sync::OnceLock<Vec<glib::ParamSpec>> = std::sync::OnceLock::new();
            ALL.get_or_init(|| ["zoom", "x", "y", "open"].map(|n| glib::ParamSpecDouble::builder(n).read_only().build()).into())
        }

        fn property(&self, _: usize, p: &glib::ParamSpec) -> glib::Value {
            let a = self.at.get();
            match p.name() { "zoom" => a.zoom, "x" => a.x, "y" => a.y, _ => self.open.get() }.to_value()
        }
    }

    impl WidgetImpl for Canvas {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            let (w, h) = (me.width() as f32, me.height() as f32);
            let open = eased(self.open.get());
            s.append_color(&gdk::RGBA::new(0.035, 0.035, 0.04, 0.96 * open as f32), &graphene::Rect::new(0.0, 0.0, w, h));
            let turned = eased(self.turned.get());
            if let Some(old) = self.before.borrow().as_ref().filter(|_| turned < 1.0) {
                let r = me.fits(old, WHOLE);
                draw(s, old, &r.offset_r((-60.0 * self.side.get() * turned) as f32, 0.0), 1.0 - turned, 0.0, me.scale_factor());
            }
            let Some(pic) = self.pic.borrow().clone() else { return };
            let r = me.fits(&pic, self.at.get());
            let r = r.offset_r((60.0 * self.side.get() * (1.0 - turned)) as f32, 0.0);
            // (from where it stands in the conversation, whose corners are round)
            let (r, alpha) = match self.home.get() {
                Some(from) if open < 1.0 => (from.interpolate(&r, open), 1.0),
                _ => (r, open),
            };
            draw(s, &pic, &r, alpha * turned, 10.0 * (1.0 - open), me.scale_factor());
        }
    }
}

/// Fast at first, slow at the end.
fn eased(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn draw(s: &gtk::Snapshot, pic: &gdk::Texture, r: &graphene::Rect, alpha: f64, round: f64, scale: i32) {
    if alpha <= 0.0 || r.width() < 1.0 {
        return;
    }
    if alpha < 1.0 {
        s.push_opacity(alpha);
    }
    if round > 0.5 {
        s.push_rounded_clip(&gsk::RoundedRect::from_rect(*r, round as f32));
    }
    // (made smaller, every point of it counts; made much larger, one sees them)
    let k = r.width() * scale as f32 / pic.width().max(1) as f32;
    s.append_scaled_texture(pic, if k > 5.0 { gsk::ScalingFilter::Nearest } else if k < 0.9 { gsk::ScalingFilter::Trilinear } else { gsk::ScalingFilter::Linear }, r);
    if round > 0.5 {
        s.pop();
    }
    if alpha < 1.0 {
        s.pop();
    }
}

glib::wrapper! {
    pub struct Canvas(ObjectSubclass<imp::Canvas>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Canvas {
    /// How large it is, whole: never blown up more than twice.
    fn size(&self, pic: &gdk::Texture) -> (f64, f64) {
        let (pw, ph) = (pic.width().max(1) as f64, pic.height().max(1) as f64);
        let k = (self.width() as f64 / pw).min(self.height() as f64 / ph).min(2.0 / self.scale_factor() as f64);
        (pw * k, ph * k)
    }

    fn fits(&self, pic: &gdk::Texture, at: Place) -> graphene::Rect {
        let (w, h) = self.size(pic);
        let (w, h) = (w * at.zoom, h * at.zoom);
        graphene::Rect::new((self.width() as f64 / 2.0 + at.x - w / 2.0) as f32, (self.height() as f64 / 2.0 + at.y - h / 2.0) as f32, w as f32, h as f32)
    }

    /// The zoom at which a point of it is a point of the screen.
    fn real(&self) -> f64 {
        let pic = self.imp().pic.borrow();
        pic.as_ref().map_or(1.0, |p| p.width() as f64 / self.scale_factor() as f64 / self.size(p).0.max(1.0))
    }

    /// Within reason: no smaller than whole, and never moved out of sight.
    fn within(&self, p: Place) -> Place {
        let zoom = p.zoom.clamp(1.0, NEAREST.max(self.real() * 2.0));
        let Some(pic) = self.imp().pic.borrow().clone() else { return WHOLE };
        let (w, h) = self.size(&pic);
        let most = |len: f64, room: i32| ((len * zoom - room as f64) / 2.0).max(0.0);
        let (mx, my) = (most(w, self.width()), most(h, self.height()));
        Place { zoom, x: p.x.clamp(-mx, mx), y: p.y.clamp(-my, my) }
    }

    /// Nearer or further, what is under that point staying there. `now`: it follows the fingers.
    fn zoom_to(&self, zoom: f64, x: f64, y: f64, now: bool) {
        let g = self.imp().goal.get();
        let zoom = zoom.clamp(1.0, NEAREST.max(self.real() * 2.0));
        let (dx, dy, k) = (x - self.width() as f64 / 2.0, y - self.height() as f64 / 2.0, zoom / g.zoom);
        self.go(Place { zoom, x: dx - (dx - g.x) * k, y: dy - (dy - g.y) * k }, now);
    }

    fn go(&self, to: Place, now: bool) {
        let me = self.imp();
        let to = self.within(to);
        me.goal.set(to);
        if now || !crate::glyphs::animations_on() {
            me.at.set(to);
        }
        self.queue_draw();
        self.moves();
    }

    fn is_on(&self, x: f64, y: f64) -> bool {
        let me = self.imp();
        me.pic.borrow().as_ref().is_some_and(|p| self.fits(p, me.at.get()).contains_point(&graphene::Point::new(x as f32, y as f32)))
    }

    fn moves(&self) {
        let me = self.imp();
        if me.ticks.borrow().is_some() {
            return;
        }
        let last = Cell::new(None::<i64>);
        let id = self.add_tick_callback(move |c, clock| {
            let (me, now) = (c.imp(), clock.frame_time());
            let dt = last.replace(Some(now)).map_or(0.0, |l| (now - l) as f64 / 1e6);
            let step = if crate::glyphs::animations_on() { dt / OPENS } else { 1.0 };
            let shut = me.closing.get();
            me.open.set((me.open.get() + if shut { -step * 1.3 } else { step }).clamp(0.0, 1.0));
            me.turned.set((me.turned.get() + step * 1.2).min(1.0));
            let (a, g) = (me.at.get(), me.goal.get());
            let k = 1.0 - (-dt / EASE).exp();
            let near = |a: f64, g: f64, much: f64| (g - a).abs() < much;
            let there = near(a.zoom, g.zoom, 0.001 * g.zoom) && near(a.x, g.x, 0.3) && near(a.y, g.y, 0.3);
            me.at.set(if there { g } else { Place { zoom: a.zoom + (g.zoom - a.zoom) * k, x: a.x + (g.x - a.x) * k, y: a.y + (g.y - a.y) * k } });
            c.queue_draw();
            if shut && me.open.get() <= 0.0 {
                me.ticks.take();
                let closed = me.closed.take();
                if let Some(f) = closed {
                    // (it takes this away, which isn't for the middle of a frame)
                    crate::next(f);
                }
                return glib::ControlFlow::Break;
            }
            if !shut && there && me.open.get() >= 1.0 && me.turned.get() >= 1.0 {
                me.before.take();
                me.ticks.take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        me.ticks.replace(Some(id));
    }
}

thread_local!(static ALL: RefCell<Vec<(glib::WeakRef<gtk::Button>, About)>> = const { RefCell::new(Vec::new()) });

/// The picture on this button opens as large as the screen.
pub fn opens(b: &gtk::Button, about: About) {
    b.set_cursor_from_name(Some("zoom-in"));
    b.add_css_class("opens-picture");
    ALL.with_borrow_mut(|all| {
        all.retain(|(w, _)| w.upgrade().is_some());
        all.push((b.downgrade(), about));
    });
    b.connect_clicked(show);
}

/// The picture a widget is, or shows on it.
fn picture_of(w: &gtk::Widget) -> Option<gtk::Picture> {
    if let Some(p) = w.downcast_ref::<gtk::Picture>() {
        return Some(p.clone());
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        if let Some(p) = picture_of(&x) {
            return Some(p);
        }
        c = x.next_sibling();
    }
    None
}

/// What is known of the picture there.
pub fn about(w: &gtk::Widget) -> Option<(gtk::Button, About)> {
    let b = w.ancestor(gtk::Button::static_type()).or_else(|| Some(w.clone())).and_downcast::<gtk::Button>()?;
    ALL.with_borrow(|all| all.iter().find(|(x, _)| x.upgrade().as_ref() == Some(&b)).map(|(_, a)| (b.clone(), a.clone())))
}

/// The picture there, for another program.
pub fn copy(b: &gtk::Button) {
    if let Some(t) = texture(b) {
        b.clipboard().set_texture(&t);
    }
}

type One = (gtk::Button, About);

/// All that stand beside it (in the conversation, or above the box), in the order one reads them.
fn beside(b: &gtk::Button) -> Vec<One> {
    let in_list = |w: &gtk::Widget| std::iter::successors(w.parent(), |w| w.parent()).find(|w| w.is::<gtk::ScrolledWindow>() || w.has_css_class("attach-row"));
    let list = in_list(b.upcast_ref());
    let mut all: Vec<(i32, i32, One)> = ALL.with_borrow(|all| all.iter().filter_map(|(w, a)| Some((w.upgrade()?, a.clone())))
        .filter(|(w, _)| w.is_mapped() && in_list(w.upcast_ref()) == list && texture(w).is_some())
        .map(|(w, a)| { let r = list.as_ref().and_then(|l| w.compute_bounds(l)); let (x, y) = r.map_or((0, 0), |r| (r.x() as i32, r.y() as i32)); (y, x, (w, a)) }).collect());
    all.sort_by_key(|a| (a.0, a.1));
    all.into_iter().map(|a| a.2).collect()
}

fn texture(b: &gtk::Button) -> Option<gdk::Texture> {
    picture_of(b.upcast_ref())?.paintable().and_downcast::<gdk::Texture>()
}

/// Where a picture is seen in the window, itself, not the room it has.
fn seen(b: &gtk::Button, on: &gtk::Widget) -> Option<graphene::Rect> {
    let p = picture_of(b.upcast_ref())?;
    let r = p.compute_bounds(on)?;
    let t = p.paintable()?;
    let (w, h) = (t.intrinsic_width().max(1) as f32, t.intrinsic_height().max(1) as f32);
    let (kx, ky) = (r.width() / w, r.height() / h);
    let k = if p.content_fit() == gtk::ContentFit::Cover { kx.max(ky) } else { kx.min(ky) };
    let (w, h) = (w * k, h * k);
    // (out of sight, it goes nowhere)
    let there = r.y() + r.height() > 0.0 && r.y() < on.height() as f32;
    there.then(|| graphene::Rect::new(r.x() + (r.width() - w) / 2.0, r.y() + (r.height() - h) / 2.0, w, h))
}

/// The class of the overlay in the window that it is shown on.
pub const STAGE: &str = "stage";

/// Is one shown on this?
pub fn is_open(stage: &gtk::Widget) -> bool {
    stage.has_css_class(STAGE) && stage.first_child().is_some_and(|under| under.next_sibling().is_some())
}

fn stage(w: &impl IsA<gtk::Widget>) -> Option<gtk::Overlay> {
    let mut at = w.as_ref().parent();
    while let Some(x) = at {
        if x.has_css_class(STAGE) {
            return x.downcast().ok();
        }
        at = x.parent();
    }
    None
}

struct Viewer {
    canvas: Canvas,
    root: gtk::Overlay,
    stage: gtk::Overlay,
    all: Vec<One>,
    now: Cell<usize>,
    title: gtk::Label,
    count: gtk::Label,
    page: gtk::Button,
    bars: Vec<gtk::Revealer>,
    /// When the hand last moved.
    moved: Cell<i64>,
    /// The words that stand there for a moment, and how often there were any.
    says: Cell<u32>,
    full: gtk::Button,
    /// The window was made to fill the screen for this.
    grew: Cell<bool>,
    window: gtk::Window,
    from: Option<gtk::Widget>,
}

/// Whether the window fills the screen with it, as it was the last time.
const KEEP: &str = "pictures_full_screen";

/// Show the picture on that button.
pub fn show(b: &gtk::Button) {
    let Some((stage, pic)) = stage(b).zip(texture(b)) else { return };
    let Some(window) = b.root().and_downcast::<gtk::Window>() else { return };
    let all = beside(b);
    let now = all.iter().position(|a| a.0 == *b).unwrap_or(0);
    let canvas: Canvas = glib::Object::new();
    canvas.set_hexpand(true);
    canvas.set_vexpand(true);
    let root = gtk::Overlay::builder().child(&canvas).focusable(true).build();
    root.add_css_class("viewer");
    let button = |icon: &str, what: &str| {
        let b = crate::icons::button(icon);
        b.add_css_class("viewer-btn");
        b.set_tooltip_text(Some(what));
        b.set_focus_on_click(false);
        b
    };
    let bar = |what: &gtk::Widget, x: gtk::Align, y: gtk::Align| {
        let r = gtk::Revealer::builder().child(what).halign(x).valign(y).transition_type(gtk::RevealerTransitionType::Crossfade).transition_duration(180).reveal_child(true).build();
        root.add_overlay(&r);
        r
    };
    let words = |class: &str| {
        let l = gtk::Label::builder().ellipsize(pango::EllipsizeMode::End).build();
        l.add_css_class(class);
        l
    };
    // what it is, in a corner; what can be done with it, in the other
    let name = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    name.add_css_class("viewer-bar");
    let (title, count) = (words("viewer-title"), words("viewer-count"));
    title.set_max_width_chars(48);
    count.set_ellipsize(pango::EllipsizeMode::None);
    name.append(&title);
    name.append(&count);
    let tools = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    tools.add_css_class("viewer-bar");
    let page = button("globe", "Open the page it is from");
    let copy = button("copy", &crate::keys("Copy it (Ctrl+C)"));
    let save = button("save", &crate::keys("Save it… (Ctrl+S)"));
    let other = button("image", "Open in another program");
    let full = button("expand", "");
    let close = button("close", "Close (Esc)");
    for b in [&page, &copy, &save, &other, &full, &close] {
        tools.append(b);
    }
    let mut bars = vec![bar(name.upcast_ref(), gtk::Align::Start, gtk::Align::Start), bar(tools.upcast_ref(), gtk::Align::End, gtk::Align::Start)];
    let (left, right) = (button("left", "The one before (←)"), button("right", "The next (→)"));
    if all.len() > 1 {
        for (b, x) in [(&left, gtk::Align::Start), (&right, gtk::Align::End)] {
            b.add_css_class("viewer-turn");
            bars.push(bar(b.upcast_ref(), x, gtk::Align::Center));
        }
    }
    let from = gtk::prelude::GtkWindowExt::focus(&window);
    let v = Rc::new(Viewer { canvas: canvas.clone(), root: root.clone(), stage: stage.clone(), all, now: Cell::new(now), title, count, page: page.clone(), bars, moved: Cell::new(0), says: Cell::new(0),
                             full: full.clone(), grew: Cell::new(false), window: window.clone(), from });
    canvas.imp().home.set(seen(b, stage.upcast_ref()));
    canvas.imp().pic.replace(Some(pic));
    // (what is behind it is out of reach meanwhile)
    if let Some(behind) = stage.child() {
        behind.set_can_focus(false);
        behind.set_can_target(false);
    }
    stage.add_overlay(&root);
    b.set_opacity(0.0);
    canvas.moves();
    root.grab_focus();
    v.named();
    v.awake();
    let on = |b: &gtk::Button, f: fn(&Rc<Viewer>)| {
        let v = Rc::downgrade(&v);
        b.connect_clicked(move |_| if let Some(v) = v.upgrade() { v.awake(); f(&v) });
    };
    on(&close, Viewer::close);
    on(&copy, |v| v.copy());
    on(&other, |v| crate::window::launch(v.all[v.now.get()].1.path.clone()));
    on(&save, Viewer::save);
    on(&page, |v| if let Some(p) = &v.all[v.now.get()].1.page { crate::media::open_uri(p, &v.root) });
    on(&full, |v| v.fill(!v.window.is_fullscreen(), true));
    on(&left, |v| v.turn(-1));
    on(&right, |v| v.turn(1));
    v.hands();
    v.keys();
    let w = Rc::downgrade(&v);
    let id = window.connect_fullscreened_notify(move |_| if let Some(v) = w.upgrade() { v.sized() });
    v.sized();
    if chuck_store::Settings::load().map.get(KEEP).and_then(|k| k.as_bool()).unwrap_or(true) {
        v.fill(true, false);
    }
    // it lives as long as it is on the screen
    let id = RefCell::new(Some(id));
    let v2 = v.clone();
    canvas.imp().closed.replace(Some(Box::new(move || {
        if let Some(id) = id.take() {
            v2.window.disconnect(id);
        }
        v2.gone();
    })));
}

impl Viewer {
    fn named(&self) {
        let (b, a) = &self.all[self.now.get()];
        self.title.set_label(&crate::shown(&a.title));
        self.title.set_visible(!a.title.trim().is_empty());
        let size = texture(b).map(|t| format!("{} × {}", t.width(), t.height())).unwrap_or_default();
        self.count.set_label(&if self.all.len() > 1 { format!("{} of {}  ·  {size}", self.now.get() + 1, self.all.len()) } else { size });
        self.page.set_visible(a.page.is_some());
    }

    /// A few words in place of its name, for a moment.
    fn say(self: &Rc<Viewer>, what: &str) {
        self.count.set_label(what);
        self.awake();
        let n = self.says.get() + 1;
        self.says.set(n);
        let v = Rc::downgrade(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(1800), move || if let Some(v) = v.upgrade().filter(|v| v.says.get() == n) { v.named() });
    }

    /// The bars are there while the hand moves, and leave the picture alone after a while.
    fn awake(self: &Rc<Viewer>) {
        let now = glib::monotonic_time();
        self.moved.set(now);
        self.canvas.set_cursor_from_name(None);
        for b in &self.bars {
            b.set_reveal_child(true);
        }
        let v = Rc::downgrade(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(2600), move || {
            let Some(v) = v.upgrade().filter(|v| v.moved.get() == now) else { return };
            // (not while it points at one of them)
            if v.bars.iter().any(|b| b.state_flags().contains(gtk::StateFlags::PRELIGHT)) {
                return;
            }
            v.bars.iter().for_each(|b| b.set_reveal_child(false));
            v.canvas.set_cursor_from_name(Some("none"));
        });
    }

    fn turn(self: &Rc<Viewer>, by: i32) {
        let n = self.all.len() as i32;
        let to = (self.now.get() as i32 + by).rem_euclid(n);
        if n < 2 || self.canvas.imp().closing.get() {
            return;
        }
        let Some(pic) = texture(&self.all[to as usize].0) else { return };
        self.all[self.now.get()].0.set_opacity(1.0);
        self.all[to as usize].0.set_opacity(0.0);
        self.now.set(to as usize);
        let c = self.canvas.imp();
        c.before.replace(c.pic.replace(Some(pic)));
        c.side.set(by.signum() as f64);
        c.turned.set(0.0);
        c.at.set(WHOLE);
        c.goal.set(WHOLE);
        self.canvas.queue_draw();
        self.canvas.moves();
        self.named();
    }

    fn copy(self: &Rc<Viewer>) {
        copy(&self.all[self.now.get()].0);
        self.say("Copied");
    }

    fn save(self: &Rc<Viewer>) {
        let a = self.all[self.now.get()].1.clone();
        let name = a.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "picture.png".into());
        let v = Rc::downgrade(self);
        crate::media::save_as(&a.path, &name, &self.window, move |r| if let Some(v) = v.upgrade() {
            v.say(&match r { Ok(to) => format!("Saved: {}", to.display()), Err(e) => format!("Not saved: {e}") });
            v.root.grab_focus();
        });
    }

    fn fill(&self, on: bool, keep: bool) {
        if on == self.window.is_fullscreen() {
            return;
        }
        self.grew.set(on);
        if on { self.window.fullscreen() } else { self.window.unfullscreen() }
        if keep {
            let mut s = chuck_store::Settings::load();
            s.set(KEEP, on.into());
            let _ = s.save();
        }
    }

    fn sized(&self) {
        let on = self.window.is_fullscreen();
        crate::icons::on(&self.full, if on { "shrink" } else { "expand" });
        self.full.set_tooltip_text(Some(if on { "As large as the window (F)" } else { "As large as the screen (F)" }));
    }

    fn close(self: &Rc<Viewer>) {
        let c = self.canvas.imp();
        if c.closing.replace(true) {
            return;
        }
        // (the window goes back to its size first: where the picture stands is known only then)
        if self.grew.get() && self.window.is_fullscreen() {
            self.window.unfullscreen();
        }
        let at = self.now.get();
        c.home.set(if self.grew.get() { None } else { seen(&self.all[at].0, self.stage.upcast_ref()) });
        c.goal.set(WHOLE);
        self.bars.iter().for_each(|b| b.set_reveal_child(false));
        if c.home.get().is_none() {
            self.all[at].0.set_opacity(1.0);
        }
        self.canvas.moves();
    }

    /// It is closed: all as it was.
    fn gone(&self) {
        for (b, _) in &self.all {
            b.set_opacity(1.0);
        }
        if let Some(behind) = self.stage.child() {
            behind.set_can_focus(true);
            behind.set_can_target(true);
        }
        self.stage.remove_overlay(&self.root);
        if let Some(f) = self.from.as_ref().filter(|f| f.is_mapped()) {
            f.grab_focus();
        }
    }

    fn hands(self: &Rc<Viewer>) {
        let c = &self.canvas;
        let at = Rc::new(Cell::new((0.0, 0.0)));
        let weak = || Rc::downgrade(self);
        let (v, p) = (weak(), at.clone());
        let m = gtk::EventControllerMotion::new();
        m.connect_motion(move |_, x, y| {
            // (the window moving under a resting hand is no hand moving)
            if p.replace((x, y)) != (x, y) {
                if let Some(v) = v.upgrade() {
                    v.awake();
                }
            }
        });
        self.root.add_controller(m);
        let (v, p) = (weak(), at.clone());
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        wheel.connect_scroll(move |s, dx, dy| {
            let Some(v) = v.upgrade() else { return glib::Propagation::Proceed };
            let (c, (x, y)) = (&v.canvas, p.get());
            let g = c.imp().goal.get();
            let near = s.current_event_state().intersects(gdk::ModifierType::CONTROL_MASK | crate::CMD);
            if s.unit() == gdk::ScrollUnit::Surface && !near {
                // two fingers: they move it about
                c.go(Place { x: g.x - dx, y: g.y - dy, ..g }, true);
            } else {
                let by = if s.unit() == gdk::ScrollUnit::Surface { dy / 100.0 } else { dy };
                c.zoom_to(g.zoom * 1.25f64.powf(-by), x, y, false);
            }
            glib::Propagation::Stop
        });
        c.add_controller(wheel);
        let (v, start) = (weak(), Rc::new(Cell::new(1.0)));
        let pinch = gtk::GestureZoom::new();
        let (v2, s2) = (v.clone(), start.clone());
        pinch.connect_begin(move |_, _| if let Some(v) = v2.upgrade() { s2.set(v.canvas.imp().goal.get().zoom) });
        pinch.connect_scale_changed(move |g, k| if let Some(v) = v.upgrade() {
            let (x, y) = g.bounding_box_center().unwrap_or((v.canvas.width() as f64 / 2.0, v.canvas.height() as f64 / 2.0));
            v.canvas.zoom_to(start.get() * k, x, y, true);
        });
        c.add_controller(pinch);
        let begun = Rc::new(Cell::new(WHOLE));
        let drag = gtk::GestureDrag::new();
        let (v, b2) = (weak(), begun.clone());
        drag.connect_drag_begin(move |_, _, _| if let Some(v) = v.upgrade() { b2.set(v.canvas.imp().goal.get()) });
        let v = weak();
        drag.connect_drag_update(move |g, dx, dy| if let Some(v) = v.upgrade() {
            let b = begun.get();
            if b.zoom > 1.0 && dx.hypot(dy) > 4.0 {
                g.set_state(gtk::EventSequenceState::Claimed);
                v.canvas.set_cursor_from_name(Some("grabbing"));
                v.canvas.go(Place { x: b.x + dx, y: b.y + dy, ..b }, true);
            }
        });
        let v = weak();
        drag.connect_drag_end(move |_, _, _| if let Some(v) = v.upgrade() { v.canvas.set_cursor_from_name(None) });
        c.add_controller(drag);
        // once beside it: closed. Twice on it: near, and back
        let click = gtk::GestureClick::new();
        let v = weak();
        click.connect_released(move |_, n, x, y| if let Some(v) = v.upgrade() {
            let c = &v.canvas;
            if !c.is_on(x, y) {
                return v.close();
            }
            if n == 2 {
                let z = c.imp().goal.get().zoom;
                c.zoom_to(if z > 1.01 { 1.0 } else { c.real().max(2.5) }, x, y, false);
            }
        });
        c.add_controller(click);
    }

    fn keys(self: &Rc<Viewer>) {
        let k = gtk::EventControllerKey::new();
        k.set_propagation_phase(gtk::PropagationPhase::Capture);
        let v = Rc::downgrade(self);
        k.connect_key_pressed(move |_, key, _, state| {
            let Some(v) = v.upgrade() else { return glib::Propagation::Proceed };
            let c = &v.canvas;
            let (x, y) = (c.width() as f64 / 2.0, c.height() as f64 / 2.0);
            let g = c.imp().goal.get();
            let ctrl = state.contains(crate::CMD);
            use gdk::Key as K;
            match key {
                K::c if ctrl => v.copy(),
                K::s if ctrl => v.save(),
                // (closes Chuck)
                K::q | K::Q if ctrl => return glib::Propagation::Proceed,
                K::Escape | K::q => v.close(),
                K::Left | K::KP_Left | K::Page_Up | K::BackSpace => v.turn(-1),
                K::Right | K::KP_Right | K::Page_Down | K::space => v.turn(1),
                K::plus | K::KP_Add | K::equal => c.zoom_to(g.zoom * 1.4, x, y, false),
                K::minus | K::KP_Subtract => c.zoom_to(g.zoom / 1.4, x, y, false),
                K::_0 | K::KP_0 => c.go(WHOLE, false),
                K::_1 | K::KP_1 => c.zoom_to(c.real(), x, y, false),
                K::f | K::F | K::F11 => v.fill(!v.window.is_fullscreen(), true),
                // (Tab goes round its buttons, Enter presses them)
                K::Tab | K::ISO_Left_Tab | K::Return | K::KP_Enter => {
                    v.awake();
                    return glib::Propagation::Proceed;
                }
                _ => {}
            }
            glib::Propagation::Stop
        });
        self.root.add_controller(k);
    }
}
