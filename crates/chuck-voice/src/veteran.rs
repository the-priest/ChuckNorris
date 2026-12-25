//! The Veteran: an old soldier's voice, made out of two recordings in `assets/veteran` (an AI made those: they are nobody's own
//! voice) by a model that speaks as whoever it has heard. What it heard is in `words/veteran.npz`; `tools/veteran.py` makes that,
//! and can make another. A voice among the others in Settings, set up only once he is wanted; `veteran_server.py` is asked just as
//! Kokoro is.

use crate::speak::{sidecar, voice_dir, voice_python};
use std::path::PathBuf;

/// What he is called in the settings, and in `voices: Anna = heart, Ben = veteran`.
pub const VETERAN: &str = "veteran";
/// What he takes, once.
pub const SIZE: &str = "500 MB";

/// Chatterbox Turbo (Resemble AI, MIT), as it was on the day it was tried: what is fetched never changes.
pub(crate) const BASE: &str = "https://huggingface.co/ResembleAI/chatterbox-turbo-ONNX/resolve/d21799bd0354adb85e348b8a0442a8405110a2cf/";
/// (where it is there, its size, its sha256)
pub(crate) const FILES: &[(&str, u64, &str)] = &[
    ("tokenizer.json", 3_562_272, "3f04e34bea22f9144d1a19151154095bc9ce0430bf421304f5797e716288a906"),
    ("onnx/embed_tokens_q4.onnx", 2_844, "fd6ba1d22902e8f539d3dd6d7c1c44b98ebb4c84ebbb5e47fcb826ddcf667561"),
    ("onnx/embed_tokens_q4.onnx_data", 37_286_384, "f54a51e234b509b64c3a03bb79e1149fba7e2eba6c2d9c222f18883379e1f5d8"),
    ("onnx/language_model_q4.onnx", 274_572, "b39d03d3f8b943b9e60c6fce3fb41191dbc1df4589f913291db1e214eef669b1"),
    ("onnx/language_model_q4.onnx_data", 204_456_572, "2c029dc0acf48752473d8c74c72b5ceaaad76b9886fe106eaf2022142d5b5d5e"),
    ("onnx/conditional_decoder_q4.onnx", 2_179_022, "dccb7a6cea3472dc7f7d070eeb70ade18e6327fb4ec61a3d62cf211bfed90ea2"),
    ("onnx/conditional_decoder_q4.onnx_data", 246_397_384, "b5c5317e0b79a1a19dd3d5e2b2091ea06b15716716ab801a54eaeb906c6971ec"),
];

const SERVER: &str = include_str!("veteran_server.py");
const HEARD: &[u8] = include_bytes!("words/veteran.npz");

pub fn dir() -> PathBuf {
    voice_dir().join("veteran")
}

/// Where one of [`FILES`] is kept.
pub(crate) fn kept(file: &str) -> PathBuf {
    dir().join(file.rsplit('/').next().unwrap_or(file))
}

/// His files, and how long each is.
pub fn files() -> impl Iterator<Item = (PathBuf, u64)> {
    FILES.iter().map(|f| (kept(f.0), f.1))
}

/// Can he speak? (Each file by its size: a damaged one was never kept.)
pub fn ready() -> bool {
    voice_python().is_some() && files().all(|(f, long)| f.metadata().is_ok_and(|m| m.len() == long))
}

/// What starts him. (He reads numbers as `english.py` does, and shares `kokoro_server.py`'s way with sound: both lie beside.)
pub(crate) fn command() -> Result<Vec<String>, String> {
    let py = voice_python().filter(|_| ready()).ok_or("he isn't set up")?;
    let script = sidecar("veteran_server.py", SERVER).map_err(|e| e.to_string())?;
    let heard = sidecar("veteran.npz", HEARD).map_err(|e| e.to_string())?;
    Ok(vec![py.display().to_string(), "-u".into(), script.display().to_string(), dir().display().to_string(), heard.display().to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn his_size_is_the_one_that_is_told() {
        let all: u64 = FILES.iter().map(|f| f.1).sum();
        assert_eq!(SIZE, format!("{} MB", (all as f64 / 5e7).round() as u64 * 50));
        assert!(FILES.iter().all(|f| f.2.len() == 64 && f.2.bytes().all(|b| b.is_ascii_hexdigit())));
    }
}
