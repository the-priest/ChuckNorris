//! The little of CoreFoundation that the rest needs: words, numbers, lists and tables that macOS hands out.
#![allow(non_upper_case_globals)]

use std::ffi::{c_char, c_long, c_void, CString};

pub type Ref = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    pub fn CFRelease(r: Ref);
    fn CFStringCreateWithCString(a: Ref, s: *const c_char, encoding: u32) -> Ref;
    fn CFStringGetLength(s: Ref) -> c_long;
    fn CFStringGetCString(s: Ref, to: *mut c_char, size: c_long, encoding: u32) -> u8;
    fn CFGetTypeID(r: Ref) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberGetValue(n: Ref, kind: c_long, to: *mut c_void) -> u8;
    pub fn CFArrayGetCount(a: Ref) -> c_long;
    pub fn CFArrayGetValueAtIndex(a: Ref, i: c_long) -> Ref;
    fn CFDictionaryGetValue(d: Ref, k: Ref) -> Ref;
    fn CFDictionaryCreate(a: Ref, keys: *const Ref, values: *const Ref, n: c_long, k: Ref, v: Ref) -> Ref;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    pub static kCFBooleanTrue: Ref;
}

const UTF8: u32 = 0x0800_0100;

/// One that is ours, let go when it isn't needed any more.
pub struct Own(pub Ref);

impl Own {
    pub fn of(r: Ref) -> Option<Own> {
        (!r.is_null()).then_some(Own(r))
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        // SAFETY: it is one reference, and ours
        unsafe { CFRelease(self.0) }
    }
}

pub fn string(s: &str) -> Own {
    let c = CString::new(s.replace('\0', "")).unwrap_or_default();
    // SAFETY: `c` ends with a 0
    Own(unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8) })
}

/// The words in it (None: it isn't words).
pub fn words(r: Ref) -> Option<String> {
    // SAFETY: what kind it is is asked first, and there is room for the longest it can be
    unsafe {
        if r.is_null() || CFGetTypeID(r) != CFStringGetTypeID() { return None }
        let mut b = vec![0u8; CFStringGetLength(r) as usize * 4 + 1];
        (CFStringGetCString(r, b.as_mut_ptr().cast(), b.len() as c_long, UTF8) != 0).then(|| {
            b.truncate(b.iter().position(|c| *c == 0).unwrap_or(0));
            String::from_utf8_lossy(&b).into_owned()
        })
    }
}

pub fn number(r: Ref) -> Option<f64> {
    let mut n = 0f64;
    // SAFETY: what kind it is is asked first; 13 is a double
    unsafe { (!r.is_null() && CFGetTypeID(r) == CFNumberGetTypeID() && CFNumberGetValue(r, 13, (&raw mut n).cast()) != 0).then_some(n) }
}

/// What a table has under a name (it stays the table's).
pub fn get(d: Ref, k: &str) -> Ref {
    let k = string(k);
    // SAFETY: a table and a word, both there until this is over
    unsafe { CFDictionaryGetValue(d, k.0) }
}

/// A table with one entry: yes.
pub fn yes(k: &str) -> Own {
    let k = string(k);
    // SAFETY: one key and one value, which the table keeps for itself
    unsafe { Own(CFDictionaryCreate(std::ptr::null(), &k.0, &kCFBooleanTrue, 1, &raw const kCFTypeDictionaryKeyCallBacks, &raw const kCFTypeDictionaryValueCallBacks)) }
}
