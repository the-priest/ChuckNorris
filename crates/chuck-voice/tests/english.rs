//! How English is said, without the voice: the sounds for each word, told
//! apart by the words around it (tests/english.py has the cases). And where it
//! pauses, and for how long (tests/rhythm.py, with a made-up voice). And what is done to a text and to its sound around the
//! Veteran's model (tests/veteran.py, without it). And how his own voice is taken out of the microphone (tests/room.py).

fn run(script: &str) {
    let Some(py) = chuck_voice::speak::which("python3") else { return };
    let o = std::process::Command::new(py).arg("-B").arg(format!("{}/tests/{script}", env!("CARGO_MANIFEST_DIR"))).env("PYTHONUTF8", "1").output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}

#[test]
fn english_is_said_as_the_voice_was_taught() {
    run("english.py");
}

#[test]
fn the_veteran_reads_what_is_meant() {
    run("veteran.py");
}

#[test]
fn his_own_voice_is_taken_out_of_the_microphone() {
    run("room.py");
}

#[test]
fn it_pauses_where_somebody_would() {
    run("rhythm.py");
}
