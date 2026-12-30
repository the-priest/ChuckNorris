//! The clock on the wall, with C's names for its parts (and `tm_gmtoff`, which Windows' own has not).

#[allow(non_camel_case_types)]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct tm {
    pub tm_sec: i32,
    pub tm_min: i32,
    pub tm_hour: i32,
    pub tm_mday: i32,
    pub tm_mon: i32,
    pub tm_year: i32,
    pub tm_wday: i32,
    pub tm_yday: i32,
    pub tm_isdst: i32,
    /// How far it is from the world's, in seconds. (Behind what C knows of: it never looks this far.)
    pub tm_gmtoff: i64,
}

extern "C" {
    #[link_name = "_localtime64_s"]
    fn local(to: *mut tm, t: *const i64) -> i32;
    #[link_name = "_mktime64"]
    fn made(t: *mut tm) -> i64;
    #[link_name = "_mkgmtime64"]
    fn made_there(t: *mut tm) -> i64;
}

/// (Windows knows no time before 1970: it is the beginning of that then.)
pub fn localtime(secs: i64) -> tm {
    let (mut t, secs) = (tm::default(), secs.max(0));
    // SAFETY: reads and writes values of our own
    unsafe {
        local(&mut t, &secs);
        t.tm_gmtoff = made_there(&mut tm { tm_isdst: 0, ..t }) - secs;
    }
    t
}

/// The moment these parts are here; they are put in order meanwhile (the 32nd of a month is the 1st or 2nd of the next).
pub fn mktime(t: &mut tm) -> i64 {
    // SAFETY: as above
    unsafe { made(t) }
}

/// The moment they are by the world's clock.
pub fn timegm(t: &mut tm) -> i64 {
    // SAFETY: as above
    unsafe { made_there(t) }
}
