//! How English is said, without the voice: the sounds for each word, told
//! apart by the words around it (tests/english.py has the cases).

#[test]
fn english_is_said_as_the_voice_was_taught() {
    let Some(py) = chuck_voice::speak::which("python3") else { return };
    let o = std::process::Command::new(py).arg("-B").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/english.py")).env("PYTHONUTF8", "1").output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}
