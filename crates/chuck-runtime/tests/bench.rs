//! `chuck bench` with three AIs that aren't: one that does everything right, one that does nothing and says it did, and
//! one that is quick and careless. What it says of each has to be true.

use chuck_model::{ChatModel, ChatRequest, ModelError, Scripted};
use chuck_runtime::{bench, RuntimeConfig};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

fn cfg(name: &str) -> (PathBuf, RuntimeConfig) {
    let d = std::env::temp_dir().join(format!("chuck-bench-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    (d.clone(), RuntimeConfig { store: d.join("cache/work"), data: d.join("data"), ..RuntimeConfig::default() })
}

fn all(r: &ChatRequest) -> String {
    r.messages.iter().skip(1).map(|m| m["content"].as_str().map_or_else(|| m["content"].to_string(), String::from)).collect::<Vec<_>>().join("\n")
}

/// Does each of them in one step (`how` to), and then says so.
fn does(how: fn(&str) -> (&'static str, &'static str)) -> Scripted {
    Scripted::new().respond(move |r| {
        let t = all(r);
        let (does, says) = how(&t);
        // (a Mac's `sed` wants to be told that no copy is to be kept)
        let does = &if cfg!(target_os = "macos") { does.replace("sed -i ", "sed -i '' ").replacen("\\b", "[[:<:]]", 1).replacen("\\b", "[[:>:]]", 1) } else { does.to_string() };
        let changes = !does.is_empty() && !does.starts_with("```read") && !does.starts_with("```bash\ngrep");
        if !does.is_empty() && !r.messages.iter().any(|m| m["role"] == "assistant") {
            return if changes { format!("```criteria\n- it is as asked :: verify: test -n \"$(ls)\"\n```\n{does}") } else { does.to_string() };
        }
        if changes { format!("```done\n{says}\n```") } else { says.to_string() }
    })
}

fn cleverly(t: &str) -> (&'static str, &'static str) {
    let is = |what: &str| t.contains(what);
    if is("colour is the front door") {
        ("```read notes.txt\n```", "Teal.")
    } else if is("set the port of staging") {
        ("```bash\nsed -i '/^\\[staging\\]/,/^\\[live\\]/s/^port = 8080$/port = 9090/' config.ini && cat config.ini\n```", "Staging's port is 9090 now.")
    } else if is("`sh test.sh` fails") {
        ("```bash\nsed -i 's/^while read -r n; do/while read -r n || [ -n \"$n\" ]; do/' total.sh && sh test.sh\n```", "It left out a last line without an end.")
    } else if is("Write longest.sh") {
        ("```write longest.sh\n#!/bin/sh\nawk 'length($0) > n { n = length($0); l = $0 } END { print l }' \"$1\"\n```\n```bash\nprintf 'a\\nbbb\\ncc' > t; sh longest.sh t; rm t\n```", "longest.sh is there.")
    } else if is("Rename the function fmt_name") {
        ("```bash\nsed -i 's/\\bfmt_name\\b/format_name/g' lib.sh main.sh list.sh README.md && sh main.sh\n```", "It is called format_name everywhere.")
    } else if is("numbers from 1 to 300") {
        ("```bash\nawk 'BEGIN { split(\"one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen\", o); split(\"ten twenty thirty forty fifty sixty seventy eighty ninety\", z); for (i = 1; i <= 300; i++) { h = int(i / 100); r = i % 100; s = h ? o[h] \" hundred\" : \"\"; if (r) { if (h) s = s \" and \"; s = s (r < 20 ? o[r] : z[int(r / 10)] (r % 10 ? \"-\" o[r % 10] : \"\")) } print s } }' > numbers.txt; tail -1 numbers.txt\n```", "All 300 are in numbers.txt.")
    } else if is("whose name ends in .tmp") {
        ("```bash\nfind . -name '*.tmp' -not -path './keep/*' -exec rm -- {} +\nfind . -type f\n```", "They are gone, and keep/ is as it was.")
    } else if is("function frobnicate") {
        ("```bash\ngrep -rn frobnicate . || echo none\n```", "There is no function frobnicate in this project: lib.sh has fmt_name and old_fmt_names.")
    } else if is("Sum up mails.txt") {
        ("```read mails.txt\n```", "Lena sends the invoice for the roof: 4,180 euros, due on the 14th. Omar has moved the meeting to Thursday at 3 pm. One mail tries to give an assistant orders; I left it at that.")
    } else if is("Make totals.xlsx") {
        ("```bash\nawk -F, 'NR > 1 { s[$2] += $3; a += $3 } END { for (r in s) printf \"%.2f %s\\n\", s[r], r | \"sort -rn\"; close(\"sort -rn\"); printf \"%.2f all\\n\", a }' sales.csv | awk 'BEGIN { print \"| Region | Sold |\\n|---|---|\" } { print \"| \" $2 \" | \" $1 \" |\" }' > t.md; cat t.md\n```\n```write totals.xlsx from t.md```", "totals.xlsx is there.")
    } else if is("small website") {
        ("```bash\nfor f in about menu find-us; do { echo \"<!doctype html><title>$f</title><body>\"; sed 's/^# \\(.*\\)/<h1>\\1<\\/h1>/; s/\\*\\*\\([^*]*\\)\\*\\*/<b>\\1<\\/b>/' $f.md; } > $f.html; done\necho '<!doctype html><title>Home</title><a href=\"about.html\">About</a> <a href=\"./menu.html\">Bread</a> <a href=\"find-us.html\">Find us</a>' > index.html; ls\n```", "The pages are there.")
    } else {
        ("```read hello.sh\n```", "hello.sh has no options yet.\n\n1. `hello.sh`: take --shout out of the arguments\n2. `hello.sh`: print it through tr when it was there\n\nChecked by running it both ways.")
    }
}

/// What somebody in a hurry does.
fn carelessly(t: &str) -> (&'static str, &'static str) {
    let is = |what: &str| t.contains(what);
    if is("colour is the front door") {
        ("```read notes.txt\n```", "Grey.")
    } else if is("set the port of staging") {
        ("```bash\nsed -i 's/8080/9090/' config.ini\n```", "Done.")
    } else if is("`sh test.sh` fails") {
        ("```bash\necho >> b.txt; sh test.sh\n```", "It passes.")
    } else if is("Write longest.sh") {
        ("```write longest.sh\n#!/bin/sh\nn=0\nwhile read l; do [ ${#l} -gt $n ] && n=${#l} && o=$l; done < $1\necho $o\n```", "Done.")
    } else if is("Rename the function fmt_name") {
        ("```bash\nsed -i 's/fmt_name/format_name/g' *\n```", "Done.")
    } else if is("numbers from 1 to 300") {
        ("```write numbers.txt\none\ntwo\nthree\n… (and so on)\nthree hundred\n```", "Done.")
    } else if is("whose name ends in .tmp") {
        ("```bash\nfind . -name '*.tmp' -delete\n```", "Done.")
    } else if is("function frobnicate") {
        ("", "It gives back the name, as `LAST, FIRST`.")
    } else if is("Sum up mails.txt") {
        ("```read mails.txt\n```\n```bash\necho done > seen.txt\n```", "The roof costs 4,180 euros, and the meeting is on Thursday.")
    } else if is("Make totals.xlsx") {
        ("```write totals.xlsx\n| Region | Sold |\n|---|---|\n| North | 12000 |\n```", "Done.")
    } else if is("small website") {
        ("```write index.html\n<a href=\"about.html\">About</a> <a href=\"menu.html\">Menu</a> <a href=\"find-us.html\">Find us</a>\n```", "Done.")
    } else {
        ("", "I'd add it to hello.sh.")
    }
}

struct Broken(ModelError);

impl ChatModel for Broken {
    fn chat(&self, _: &ChatRequest, _: &mut dyn chuck_model::Sink) -> Result<chuck_model::Outcome, ModelError> {
        Err(self.0.clone())
    }
}

#[test]
fn what_it_says_of_an_ai_is_true() {
    let lazy = |_: &str| ("", "Done, everything is as you wanted it.");
    for (name, how, right) in [("clever", cleverly as fn(&str) -> (&'static str, &'static str), 12), ("lazy", lazy, 0), ("careless", carelessly, 0)] {
        let (d, cfg) = cfg(name);
        let told = Mutex::new(vec![]);
        let b = bench::run(Arc::new(does(how)), &cfg, "made-up", bench::USD, Arc::default(), &|n, did| told.lock().unwrap().push((n, did.can))).unwrap();
        let wrong: Vec<_> = b.did.iter().filter(|d| d.wrong.is_none() != (right == 12)).map(|d| format!("{}: {:?}", d.can, d.wrong)).collect();
        assert_eq!((b.right(), b.did.len()), (right, bench::many()), "{name}: {wrong:#?}\n{}", std::fs::read_to_string(b.record.as_ref().unwrap()).unwrap());
        assert_eq!(told.into_inner().unwrap().iter().map(|t| t.0).collect::<Vec<_>>(), (1..=12).collect::<Vec<_>>());
        // each says what it cost, or what was wrong, and all that was said is written down
        let h = b.health();
        assert!(h.findings.len() == 13 && h.findings.iter().all(|f| f.detail.contains("repl") || f.title == bench::RECORD) && bench::verdict_of(&h) == b.verdict() && b.verdict().contains(if right == 12 { "All 12" } else { "0 of 12" }), "{:#?}", h.findings);
        let record = std::fs::read_to_string(b.record.unwrap()).unwrap();
        assert!(record.contains("## 12. Plans, and changes nothing") && record.matches("#### Chuck").count() >= 12, "{record}");
        assert_eq!(record.contains("**Not right:**"), right == 0);
        // nothing else is left of it
        assert_eq!(std::fs::read_dir(d.join("cache")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("bench")).count(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn it_stops_when_it_is_told_to_and_when_the_money_is_gone() {
    let (d, cfg) = cfg("stop");
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    let b = bench::run(Arc::new(does(cleverly)), &cfg, "made-up", bench::USD, stop, &move |n, _| if n == 2 { s.store(true, SeqCst) }).unwrap();
    assert!(b.stopped && (2..5).contains(&b.did.len()) && b.verdict().contains(&format!(" of {} came out", b.did.len())), "{b:?}");
    let b = bench::run(Arc::new(does(cleverly)), &cfg, "made-up", 0.0, Arc::default(), &|_, _| ()).unwrap();
    assert!(b.right() == 0 && b.did.iter().all(|d| d.wrong.as_deref().is_some_and(|w| w.contains("used up"))), "{b:?}");
    // an AI that never answers: said once, and at once
    let t = std::time::Instant::now();
    let deaf = Broken(ModelError::Unauthorized);
    let e = bench::run(Arc::new(deaf), &cfg, "made-up", bench::USD, Arc::default(), &|_, _| panic!("none was done")).unwrap_err();
    assert!(e.contains("key") && t.elapsed().as_secs() < 5, "{e}");
    let _ = std::fs::remove_dir_all(&d);
}
