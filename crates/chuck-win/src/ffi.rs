//! The letters of a name as bytes: UTF-8, or for the few names that aren't proper text what Rust itself keeps.

use std::ffi::{OsStr, OsString};

pub trait OsStrExt {
    fn as_bytes(&self) -> &[u8];
    /// (Bytes that are no text are no name here: they lead nowhere.)
    fn from_bytes(b: &[u8]) -> &OsStr;
}

impl OsStrExt for OsStr {
    fn from_bytes(b: &[u8]) -> &OsStr {
        OsStr::new(std::str::from_utf8(b).unwrap_or("\u{fffd}"))
    }

    fn as_bytes(&self) -> &[u8] {
        self.as_encoded_bytes()
    }
}

/// (Bytes that are no text have no name on Windows: what can't be read is written as `�`.)
pub trait OsStringExt {
    fn from_vec(b: Vec<u8>) -> OsString;
    fn into_vec(self) -> Vec<u8>;
}

impl OsStringExt for OsString {
    fn from_vec(b: Vec<u8>) -> OsString {
        String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()).into()
    }

    fn into_vec(self) -> Vec<u8> {
        self.into_encoded_bytes()
    }
}

/// For Windows' own functions: UTF-16, with a 0 at its end.
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain([0]).collect()
}
