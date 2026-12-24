//! What is asked about before it runs, whatever the access: only what nothing brings back. `everyday.txt` are commands
//! of any working day, none of which may stop for a yes; `for_good.txt` ends things on a disk, a server, a phone, in a
//! database or for everybody, and none of it may go without one.

use chuck_sandbox::{classify_command, critical_why, Level};

#[test]
fn only_what_nothing_brings_back_is_asked_about() {
    let each = |t: &'static str| t.trim_end().split("\n---\n");
    let asked: Vec<&str> = each(include_str!("everyday.txt")).filter(|c| classify_command(c) == Level::Critical).collect();
    assert!(asked.is_empty(), "these are everyday, and it asked: {asked:#?}");
    let ran: Vec<&str> = each(include_str!("for_good.txt")).filter(|c| classify_command(c) != Level::Critical).collect();
    assert!(ran.is_empty(), "nothing brings these back, and it didn't ask: {ran:#?}");
    // and it says why in words of its own
    let vague: Vec<String> = each(include_str!("for_good.txt")).map(|c| (c, critical_why(c))).filter(|(_, w)| w.len() < 20 || w.contains("it can destroy data")).map(|(c, w)| format!("{c}: {w}")).collect();
    assert!(vague.is_empty(), "{vague:#?}");
    // the same as an administrator, after something else, and within another shell
    for c in ["sudo fastboot erase userdata", "cd app && npm publish", "bash -c 'helm uninstall web'", "true; ssh pi 'rm -rf /srv/www'"] {
        assert_eq!(classify_command(c), Level::Critical, "{c}");
    }
}
