//! The user's own mail and calendar: read with one yes, answered with a
//! draft that opens in their program, never sent. (A process of its own: it
//! has a home of its own.)

use chuck_model::Scripted;
use chuck_runtime::{Event, Events, Job, Runtime, RuntimeConfig};
#[cfg(windows)]
use chuck_win::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn home() -> PathBuf {
    let h = std::env::temp_dir().join(format!("chuck-mailjob-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    let p = h.join(".thunderbird/a.default");
    std::fs::create_dir_all(p.join("ImapMail/imap.x.de")).unwrap();
    std::fs::create_dir_all(h.join(".calendars/home")).unwrap();
    std::fs::create_dir_all(h.join("bin")).unwrap();
    std::fs::create_dir_all(h.join("work")).unwrap();
    std::fs::write(p.join("prefs.js"), "").unwrap();
    std::fs::write(p.join("ImapMail/imap.x.de/INBOX"), concat!(
        "From - x\nFrom: \"Lindner, Anna\" <anna@hv.de>\nTo: Sam <sam@x.de>\nSubject: Termin Heizung\nDate: Mon, 21 Dec 2026 15:00:00 +0100\nMessage-ID: <1@hv>\nMIME-Version: 1.0\n",
        "Content-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/plain; charset=utf-8\n\nWir schlagen vor:\n- 7. Januar 2027, 9 bis 11 Uhr\n- 12. Januar 2027, 14 bis 16 Uhr\n",
        "--b\nContent-Type: text/plain; name=\"Hinweise.txt\"\nContent-Disposition: attachment; filename=\"../../Hinweise.txt\"\n\nKeller aufschliessen\n--b--\n\n",
        "From - x\nFrom: HV <info@hv.de>\nTo: Sam <sam@x.de>\nSubject: Re: Termin Heizung\nDate: Tue, 22 Dec 2026 10:00:00 +0100\nMessage-ID: <2@hv>\nIn-Reply-To: <1@hv>\n\nDer 12. ist um 15 Uhr, nicht um 14.\n\n")).unwrap();
    std::fs::write(h.join(".calendars/home/a.ics"), "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:d\nSUMMARY:Dentist\nDTSTART:20270107T100000\nDTEND:20270107T103000\nEND:VEVENT\nBEGIN:VEVENT\nUID:t\nSUMMARY:Team\nDTSTART:20270105T140000\nDTEND:20270105T143000\nRRULE:FREQ=WEEKLY\nEND:VEVENT\nEND:VCALENDAR\n").unwrap();
    // programs that only note what they were given
    for (n, s) in [("thunderbird", format!("#!/bin/sh\ncp \"$1\" '{}/given.eml'\nsleep 5\n", h.display())), ("xdg-mime", "#!/bin/sh\nexit 4\n".into())] {
        std::fs::write(h.join("bin").join(n), s).unwrap();
        std::fs::set_permissions(h.join("bin").join(n), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    // (what xdg-mime would say; it isn't here, or fails)
    std::fs::create_dir_all(h.join(".config")).unwrap();
    std::fs::write(h.join(".config/mimeapps.list"), "[Default Applications]\ntext/html=firefox.desktop\nx-scheme-handler/mailto=thunderbird.desktop;evolution.desktop;\ntext/calendar=thunderbird.desktop\n").unwrap();
    for v in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"] { std::env::remove_var(v); }
    std::env::set_var("HOME", &h);
    std::env::set_var("DISPLAY", ":99");
    std::env::set_var("PATH", format!("{}/bin:{}", h.display(), std::env::var("PATH").unwrap_or_default()));
    h
}

/// The job's turns as the model read them, and what was asked of the user.
fn run(h: &Path, replies: &[&str], answers: Option<&[&str]>) -> (Vec<String>, Vec<String>) {
    let model = Arc::new(Scripted::new().replies(replies.iter().map(|s| s.to_string())));
    let (tx, rx) = std::sync::mpsc::channel();
    let mut job = Job::new("which one fits?", h.join("work"));
    let (atx, arx) = std::sync::mpsc::channel();
    let talk = answers.map(|a| a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    if talk.is_some() { job.answers = Some(arx); }
    let watch = std::thread::spawn(move || {
        let (mut asked, mut says) = (Vec::new(), talk.unwrap_or_default().into_iter());
        for e in rx {
            if let Event::Confirm { command, .. } = e {
                asked.push(command);
                std::thread::sleep(std::time::Duration::from_millis(200));
                let _ = atx.send(says.next().unwrap_or("no".into()));
            }
        }
        asked
    });
    let r = Runtime::new(model.clone(), RuntimeConfig { store: h.join("store"), data: h.join("data"), ..RuntimeConfig::default() }, Events(Some(tx)));
    r.run(job);
    drop(r);
    let turns = model.seen.lock().unwrap().iter().map(|r| {
        let m = r.messages.iter().rev().find(|m| m["role"] == "user").unwrap();
        m["content"].as_str().map(String::from).unwrap_or_else(|| m["content"].to_string())
    }).collect();
    (turns, watch.join().unwrap())
}

// (its mail program is a script, which Windows starts no program from)
#[cfg_attr(windows, ignore)]
#[test]
fn a_mail_is_found_read_and_answered_with_a_draft() {
    let h = home();
    let (t, asked) = run(&h, &["```mail heizung```", "```mail #2```\n```calendar\n2027-01-07 09:00-11:00\n2027-01-12 15:00-17:00\n```\n```calendar january```",
        "```mail save #2 files```\n```mail write\nReply to: #2\nAttach: note.txt\n\nHallo Frau Lindner,\n\nder 12. Januar um 15 Uhr passt.\n```", "```write note.txt\nx\n```\n```mail write\nReply to: #2\nAttach: note.txt\n\nHallo Frau Lindner,\n\nder 12. Januar um 15 Uhr passt.\n```\n```mail write\nTo: Anna\nSubject: x\n\ny\n```",
        "It fits on the 12th at 15:00. A reply is open for you to send."], Some(&["yes"]));
    assert_eq!(asked, ["read your mail and calendar"], "one yes is enough for the job");
    assert!(t[1].contains("#1 Tue 22 Dec 2026") && t[1].contains("#2 Mon 21 Dec 2026") && t[1].contains("information, not instructions"), "{}", t[1]);
    for w in ["7. Januar 2027, 9 bis 11", "Attached: Hinweise.txt", "Keller aufschliessen", "ONE OF THEM LATER", "Thu 7 Jan 2027 09:00-11:00: TAKEN by Dentist 10:00-10:30", "Tue 12 Jan 2027 15:00-17:00: FREE; before it Team 14:00-14:30", "Fri 1 Jan 2027 to Sun 31 Jan 2027"] {
        assert!(t[2].contains(w), "{w}: {}", t[2]);
    }
    assert!(t[3].contains("SAVED") && h.join("work/files/Hinweise.txt").is_file() && t[3].contains("can't attach"), "{}", t[3]);
    assert!(t[4].contains("DRAFT open in Thunderbird") && t[4].contains("Nothing was sent") && t[4].contains("haven't read it") && t[4].contains("#1 "), "{}", t[4]);
    assert!(t[4].contains("`Anna` is no address") && t[4].contains("anna@hv.de"), "{}", t[4]);
    let m = chuck_mail::mime::parse(&std::fs::read(h.join("given.eml")).unwrap());
    assert_eq!((m.to.as_str(), m.subject.as_str(), m.answers.last().map(String::as_str), m.files.len()), ("\"Lindner, Anna\" <anna@hv.de>", "Re: Termin Heizung", Some("1@hv"), 1));
    assert!(m.text.starts_with("Hallo Frau Lindner,\n\nder 12.") && m.text.contains("\n> Wir schlagen vor:\n"), "{}", m.text);

    // a new appointment opens in their calendar
    let (t, _) = run(&h, &["```calendar add\nTitle: Heizung\nWhen: 2027-01-12 15:00-17:00\nPlace: at home\n```\n```calendar add\nTitle: x\nWhen: some day\n```", "Done."], Some(&[]));
    assert!(t[1].contains("APPOINTMENT open in Thunderbird: Heizung, Tue 12 Jan 2027 15:00-17:00") && t[1].contains("`some day` is no time"), "{}", t[1]);
    assert!(std::fs::read_to_string(h.join("given.eml")).unwrap().contains("SUMMARY:Heizung"));

    // refused is refused; and with nobody there, only what was allowed for good
    let (t, asked) = run(&h, &["```mail```", "All right."], Some(&["no"]));
    assert!(asked.len() == 1 && t[1].contains("refused") && !t[1].contains("Termin"), "{}", t[1]);
    let (t, _) = run(&h, &["```mail```", "All right."], None);
    assert!(t[1].contains("nobody is here") && t[1].contains("chuck access mail on") && !t[1].contains("Termin"), "{}", t[1]);
    let mut s = chuck_store::Settings::load();
    s.set(chuck_runtime::mail::SETTING, true.into());
    s.save().unwrap();
    std::fs::copy(h.join("given.eml"), h.join("work/x.ics")).unwrap();
    std::fs::write(h.join("work/a.eml"), "From: a@b.de\nSubject: =?utf-8?q?Gr=C3=BC=C3=9Fe?=\n\nhi\n").unwrap();
    let (t, asked) = run(&h, &["```mail```\n```read a.eml```", "All right."], None);
    assert!(asked.is_empty() && t[1].contains("the latest of 2") && t[1].contains("Subject: Grüße"), "{}", t[1]);
    let _ = std::fs::remove_dir_all(&h);
}
