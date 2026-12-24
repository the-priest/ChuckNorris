//! Something that gets narrower with the window as long as its words stay
//! whole, and moves sideways from there on. (A `GtkScrolledWindow` by itself
//! doesn't get higher when what is in it wraps: it would cut it off.)

use gtk::subclass::prelude::*;
use gtk::{glib, prelude::*};
use std::cell::{Cell, RefCell};

/// It may get as narrow as this.
const LEAST: i32 = 48;
/// What the style keeps free beside it (`viewport { margin-right }`).
const BESIDE: i32 = 1;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct AnyHeight {
        /// It never gets narrower than it would like to be.
        pub roomy: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AnyHeight {
        const NAME: &'static str = "ChuckAnyHeight";
        type Type = super::AnyHeight;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for AnyHeight {
        fn dispose(&self) {
            if let Some(c) = self.obj().first_child() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for AnyHeight {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, way: gtk::Orientation, room: i32) -> (i32, i32, i32, i32) {
            let Some(c) = self.obj().first_child() else { return (0, 0, -1, -1) };
            let (min, nat, ..) = c.measure(way, room);
            match way {
                gtk::Orientation::Horizontal => (if self.roomy.get() { nat } else { min }, nat, -1, -1),
                _ => (if room < 0 { 0 } else { min }, nat, -1, -1),
            }
        }

        fn size_allocate(&self, w: i32, h: i32, _: i32) {
            if let Some(c) = self.obj().first_child() {
                c.allocate(w, h, -1, None);
            }
        }
    }

    #[derive(Default)]
    pub struct Sideways {
        pub inner: RefCell<Option<gtk::Widget>>,
        pub scroller: RefCell<Option<gtk::ScrolledWindow>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Sideways {
        const NAME: &'static str = "ChuckSideways";
        type Type = super::Sideways;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Sideways {
        fn dispose(&self) {
            self.inner.take();
            if let Some(s) = self.scroller.take() {
                s.unparent();
            }
        }
    }

    impl WidgetImpl for Sideways {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, way: gtk::Orientation, room: i32) -> (i32, i32, i32, i32) {
            let (Some(inner), Some(s)) = (self.inner.borrow().clone(), self.scroller.borrow().clone()) else { return (0, 0, -1, -1) };
            // (asked as well, so that it says when something in it has changed)
            let least = s.measure(way, -1).0;
            let (words, whole, ..) = inner.measure(gtk::Orientation::Horizontal, -1);
            let (words, whole) = (words + BESIDE, whole + BESIDE);
            if way == gtk::Orientation::Horizontal {
                return (words.min(LEAST).max(least), whole.max(least), -1, -1);
            }
            let (min, nat, ..) = inner.measure(way, if room < 0 { room } else { room.max(words) - BESIDE });
            (min.max(least), nat.max(min).max(least), -1, -1)
        }

        fn size_allocate(&self, w: i32, h: i32, _: i32) {
            if let Some(s) = self.scroller.borrow().as_ref() {
                s.allocate(w, h, -1, None);
            }
        }
    }
}

glib::wrapper! {
    /// What is in the scroller. (Not asked for a width, a grid says how high it is when it is as narrow as it
    /// gets, and the scroller would insist on that: there was an empty strip under a table with room.)
    pub struct AnyHeight(ObjectSubclass<imp::AnyHeight>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

glib::wrapper! {
    pub struct Sideways(ObjectSubclass<imp::Sideways>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Sideways {
    /// `roomy`: there is so much side by side that nobody could read it if it got narrower.
    pub fn new(inner: &impl IsA<gtk::Widget>, roomy: bool) -> Sideways {
        let me: Sideways = glib::Object::new();
        let any: AnyHeight = glib::Object::new();
        any.imp().roomy.set(roomy);
        inner.set_parent(&any);
        let s = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Automatic).vscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_width(true).child(&any).build();
        s.set_parent(&me);
        me.imp().inner.replace(Some(any.upcast()));
        me.imp().scroller.replace(Some(s));
        me
    }
}
