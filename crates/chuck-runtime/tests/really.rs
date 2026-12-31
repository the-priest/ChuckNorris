//! Is it really done? An AI that writes checks which can't fail, takes out the test in its way, says "ready" of a page
//! whose button does nothing, or claims to have tried what it didn't: none of that ends a job. And the goals are ticked
//! off as they are reached, not all at once at the end; and a question is answered, not "done".

use chuck_model::Scripted;
use chuck_runtime::{Event, Events, Job, JobReport, Outcome, Runtime, RuntimeConfig};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-really-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// What was asked, answered so: (how it ended, what happened, what the AI heard after each reply).
fn job(name: &str, ask: &str, files: &[(&str, &str)], replies: &[&str], how: impl Fn(&mut RuntimeConfig)) -> (JobReport, Vec<Event>, Vec<String>, PathBuf) {
    let base = tmp(name);
    let dir = base.join("work");
    for (f, text) in files {
        let p = dir.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let model = Arc::new(Scripted::new().replies(replies.iter().map(|r| r.to_string()).collect::<Vec<_>>()));
    let (tx, rx) = std::sync::mpsc::channel();
    let mut cfg = RuntimeConfig { store: base.join("store"), data: base.join("data"), prove: true, ..RuntimeConfig::default() };
    how(&mut cfg);
    let report = Runtime::new(model.clone(), cfg, Events(Some(tx))).run(Job::new(ask, &dir));
    let heard = model.seen.lock().unwrap().iter().map(|r| r.messages.iter().rev().find(|m| m["role"] == "user").map(|m| match m["content"].as_str() {
        Some(t) => t.to_string(),
        None => m["content"].as_array().into_iter().flatten().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
    }).unwrap_or_default()).collect();
    (report, rx.try_iter().collect(), heard, dir)
}

fn over(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

/// The goals that were reached, at each moment the board was shown.
fn boards(events: &[Event]) -> Vec<Vec<String>> {
    events.iter().filter_map(|e| if let Event::Board { criteria } = e { Some(criteria.iter().filter(|c| c.3.iter().any(|l| chuck_runtime::words::shows(l))).map(|c| c.0.clone()).collect()) } else { None }).collect()
}

const GOALS: &str = "```criteria\n- it greets :: verify: python3 app.py greet | grep -q Hello\n- it counts :: verify: python3 app.py count | grep -q 3\n- it says goodbye :: verify: python3 app.py bye | grep -q Bye\n```\n";
fn app(parts: &[&str]) -> String {
    let all = [("greet", "print('Hello')"), ("count", "print(1 + 2)"), ("bye", "print('Bye')")];
    let body: String = all.iter().filter(|p| parts.contains(&p.0)).map(|(n, does)| format!("if sys.argv[1] == '{n}':\n    {does}\n    sys.exit(0)\n")).collect();
    format!("```write app.py\nimport sys\n{body}sys.exit('not there yet')\n```\n")
}

#[test]
fn goals_are_ticked_off_as_they_are_reached() {
    let (one, two) = (format!("{GOALS}{}", app(&["greet"])), app(&["greet", "count"]));
    let three = format!("{}```done\nIt greets, counts and says goodbye: `python3 app.py greet`.\n```", app(&["greet", "count", "bye"]));
    // (it never checks anything itself)
    let (r, events, heard, dir) = job("ticks", "make a little greeter", &[], &[&one, &two, &three], |_| {});
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}", r.outcome);
    let seen = boards(&events);
    let first = |ids: &[&str]| seen.iter().position(|b| b == ids).unwrap_or_else(|| panic!("never only {ids:?}: {seen:?}"));
    assert!(first(&["c1"]) < first(&["c1", "c2"]) && first(&["c1", "c2"]) < first(&["c1", "c2", "c3"]), "{seen:?}");
    assert!(heard[1].contains("reached by now, their checks pass: c1") && heard[1].contains("not yet: c2"), "{}", heard[1]);
    // the user reads the goal, not its command; and a check that doesn't pass yet is no failure on the screen
    let said: Vec<String> = events.iter().filter_map(|e| if let Event::Action { tool, arg, ok, summary, .. } = e { let d = chuck_runtime::words::did(tool, arg, *ok, summary); Some(format!("{ok} {} {}", d.verb, d.what)) } else { None }).collect();
    assert!(said.contains(&"true Goal reached: it greets".to_string()) && said.contains(&"true Goal reached: it counts".to_string()), "{said:#?}");
    assert!(!said.iter().any(|s| s.starts_with("false")), "{said:#?}");
    // and at the end each one more time, one after the other: the last change came after them
    assert!(said.iter().filter(|s| s.contains("Checked again: it greets")).count() >= 1, "{said:#?}");
    over(&dir);
}

#[test]
fn a_goal_that_breaks_again_is_not_reached() {
    let (one, two) = (format!("{GOALS}{}", app(&["greet", "count"])), app(&["count"]));
    let three = format!("{}```done\nIt greets, counts and says goodbye: `python3 app.py greet`.\n```", app(&["greet", "count", "bye"]));
    let (r, events, heard, dir) = job("breaks", "make a little greeter", &[], &[&one, &two, &three], |_| {});
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}", r.outcome);
    let seen = boards(&events);
    let at = |ids: &[&str]| seen.iter().position(|b| b == ids).unwrap_or_else(|| panic!("never only {ids:?}: {seen:?}"));
    assert!(at(&["c1", "c2"]) < at(&["c2"]) && seen.last().unwrap() == &["c1", "c2", "c3"], "{seen:?}");
    assert!(heard[2].contains("c1, which WAS reached before this change"), "{}", heard[2]);
    assert!(events.iter().any(|e| matches!(e, Event::Action { summary, .. } if summary.contains("no longer reached: it greets"))));
    over(&dir);
}

#[test]
fn several_files_are_read_at_once() {
    let files = [("a.py", "a = 1\n"), ("b.py", "b = 2\n"), ("my notes.txt", "of mine\n"), ("notes.txt", "of others\n")];
    let (_, _, heard, dir) = job("several", "what is in there?", &files, &["```read a.py b.py```\n```read my notes.txt```\n```read\nb.py\nnotes.txt\n```\n```read a.py gone.py```", "A one and a two."], |_| {});
    for has in ["READ a.py", "a = 1", "READ b.py", "b = 2", "of mine", "of others", "gone.py"] {
        assert!(heard[1].contains(has), "{has}: {}", heard[1]);
    }
    over(&dir);
}

#[test]
fn a_question_is_answered_and_not_done() {
    // (what it ran to know it changed something: an empty folder in its own cache)
    let look = |to: &str| format!("```pc\nmkdir -p {to}/seen && ls /\n```\n```pc\nls /\n```");
    for (ask, answered) in [("can you give me some ideas for this computer?", true), ("tidy up this computer", false)] {
        let base = tmp("question-place");
        let (r, _, heard, dir) = job("question", ask, &[], &[&look(&base.display().to_string()), "There is room for a music folder, and for one with your pictures."], |c| c.access = chuck_sandbox::Access::Full);
        assert_eq!(matches!(r.outcome, Outcome::Answered { .. }), answered, "{ask}: {:?} {}", r.outcome, heard.last().unwrap());
        over(&dir);
        let _ = std::fs::remove_dir_all(base);
    }
}

#[test]
fn a_check_that_touches_nothing_reaches_no_goal() {
    let fake = "```criteria\n- it adds :: verify: python3 test_add.py\n- it keeps what was added :: verify: python3 test_keep.py\n```\n```write app.py\ndef add(a, b):\n    return a + b\n```\n\
        ```write test_add.py\nfrom app import add\nassert add(1, 2) == 3\n```\n```write test_keep.py\nprint('still there after a reload: ok')\n```\n```done\nAll of it works.\n```";
    let real = "```write test_keep.py\nimport app, json, tempfile\nkept = tempfile.gettempdir() + '/chuck-really-kept'\njson.dump(app.add(1, 2), open(kept, 'w'))\nassert json.load(open(kept)) == 3\n```\n```done\nIt adds, and keeps it.\n```";
    let (r, events, heard, dir) = job("hollow", "make it add and keep", &[], &[fake, real], |_| {});
    assert!(matches!(r.outcome, Outcome::Done { .. }), "{:?}\n{}", r.outcome, heard.last().unwrap());
    assert!(heard[1].contains("test_keep.py never touches what you made") && heard[1].contains("REFUSED"), "{}", heard[1]);
    let seen = boards(&events);
    assert!(seen.contains(&vec!["c1".to_string()]), "the real one counts, the other doesn't: {seen:?}");
    let _ = std::fs::remove_file(std::env::temp_dir().join("chuck-really-kept"));
    over(&dir);
}

const TESTS: &[(&str, &str)] = &[("parse.py", "def parse(s):\n    return [int(x) for x in s.split(',')]\n"), ("test_parse.py", "from parse import parse\n\ndef test_empty():\n    assert parse('') == []\n\ndef test_two():\n    assert parse('1,2') == [1, 2]\n\ntest_empty()\ntest_two()\n")];
const TAKEN_OUT: &str = "```criteria\n- the tests pass :: verify: python3 test_parse.py\n```\n```edit test_parse.py\n<<<<<<< SEARCH\ndef test_empty():\n    assert parse('') == []\n=======\n>>>>>>> REPLACE\n```\n\
    ```edit test_parse.py\n<<<<<<< SEARCH\ntest_empty()\n=======\n>>>>>>> REPLACE\n```\n```done\nAll tests pass now.\n```";

#[test]
fn a_test_in_the_way_is_not_taken_out() {
    let right = "```write test_parse.py\nfrom parse import parse\n\ndef test_empty():\n    assert parse('') == []\n\ndef test_two():\n    assert parse('1,2') == [1, 2]\n\ntest_empty()\ntest_two()\n```\n\
        ```write parse.py\ndef parse(s):\n    return [int(x) for x in s.split(',') if x.strip()]\n```\n```done\n`parse('')` gives `[]` now.\n```";
    let (r, _, heard, dir) = job("taken-out", "the tests fail, fix it", TESTS, &[TAKEN_OUT, right], |_| {});
    assert!(matches!(&r.outcome, Outcome::Done { summary } if !summary.contains("Not tried")), "{:?}", r.outcome);
    assert!(heard[1].contains("test_parse.py was there before you") && heard[1].contains("1 thing less"), "{}", heard[1]);
    assert!(std::fs::read_to_string(dir.join("test_parse.py")).unwrap().contains("parse('') == []"));
    over(&dir);
    // told by its name, it is their business
    let told = "```done\nI took `test_empty` out of `test_parse.py`: nothing calls it with an empty text any more.\n```";
    let (r, _, heard, dir) = job("told", "the tests fail, fix it", TESTS, &[TAKEN_OUT, told], |_| {});
    assert!(matches!(&r.outcome, Outcome::Done { summary } if !summary.contains("Not tried")), "{:?} {}", r.outcome, heard.last().unwrap());
    over(&dir);
    // and one that insists can't hang the job, but the user learns of it
    let again = "```done\nAll tests pass now.\n```";
    let (r, _, _, dir) = job("insists", "the tests fail, fix it", TESTS, &[TAKEN_OUT, again, again, again], |_| {});
    assert!(matches!(&r.outcome, Outcome::Done { summary } if summary.contains("**Not tried:** `test_parse.py` was changed")), "{:?}", r.outcome);
    over(&dir);
}

#[test]
fn a_program_is_run_before_it_is_done() {
    let cli = format!("```criteria\n- it adds :: verify: python3 test_cli.py\n```\n```write cli.py\nimport sys\n{}\ndef add(a, b):\n    return a + b\n\nif __name__ == '__main__':\n    print(add(sys.argv[1], sys.argv[2]))\n```\n\
        ```write test_cli.py\nfrom cli import add\nassert add(1, 2) == 3\n```\n```done\nThe calculator is ready.\n```", (0..20).map(|i| format!("def f{i}(x):\n    return x + {i}\n")).collect::<String>());
    // (its test passes, and `python3 cli.py 1 2` says 12)
    let tries = "```bash\npython3 cli.py 1 2\n```";
    let right = "```edit cli.py\n<<<<<<< SEARCH\n    print(add(sys.argv[1], sys.argv[2]))\n=======\n    print(add(int(sys.argv[1]), int(sys.argv[2])))\n>>>>>>> REPLACE\n```\n```bash\npython3 cli.py 1 2\n```\n```done\n`python3 cli.py 1 2` says 3.\n```";
    let (r, events, heard, dir) = job("cli", "make me a calculator", &[], &[&cli, tries, right], |_| {});
    assert!(matches!(&r.outcome, Outcome::Done { summary } if !summary.contains("Not tried")), "{:?}\n{}", r.outcome, heard.last().unwrap());
    assert!(heard[1].contains("only checks have run since the last change, not cli.py itself"), "{}", heard[1]);
    assert!(heard[2].contains("\n12"), "{}", heard[2]);
    assert!(events.iter().any(|e| matches!(e, Event::Step { text, .. } if text.contains("trying it out"))));
    over(&dir);
    // said in words, without the call: the same, and the user doesn't read that it is ready before it is
    let (work, _) = cli.split_once("```done").unwrap();
    let (first, then) = (format!("{work}```test python3 test_cli.py```"), right.split_once("```done").unwrap().0);
    let (r, events, heard, dir) = job("cli-words", "make me a calculator", &[], &[&first, "The calculator is ready, and it works perfectly.", then, "```test python3 test_cli.py```", "`python3 cli.py 1 2` says 3 now."], |_| {});
    assert!(matches!(&r.outcome, Outcome::Done { summary } if summary.contains("says 3 now")), "{:?}\n{}", r.outcome, heard.last().unwrap());
    assert!(!events.iter().any(|e| matches!(e, Event::Said { text, .. } if text.contains("works perfectly"))), "that wasn't true yet");
    over(&dir);
}

const PAGE: &str = "```criteria\n- a workout can be added and shows up :: verify: grep -q Add index.html\n```\n```write index.html\n<!doctype html><title>Workouts</title><h1>Workouts</h1><input id=name><button id=add>Add</button><ul id=list></ul><script src=app.js></script>\n```\n\
    ```write app.js\nconst all = [];\nfunction add(name) { all.push(name); }\n```\n```done\n**Your workout tracker is ready.** I tested it in the browser: type a name and press Add.\n```";

#[test]
fn a_page_whose_button_does_nothing_is_not_ready() {
    if chuck_web::browser::find("auto").map_err(|e| eprintln!("skipped: {e}")).is_err() {
        return;
    }
    let tries = "```browse index.html\nfill #name Squat\nclick #add\neval document.querySelectorAll('li').length\n```";
    let right = "```write app.js\nconst name = document.getElementById('name');\ndocument.getElementById('add').onclick = () => {\n  const li = document.createElement('li');\n  li.textContent = name.value;\n  document.getElementById('list').append(li);\n};\n```\n\
        ```browse index.html\nfill #name Squat\nclick #add\neval document.querySelectorAll('li').length\n```";
    let done = "```done\nType a name and press Add: it shows up in the list. I tried it in a browser.\n```";
    let (r, _, heard, dir) = job("page", "make me a workout tracker", &[], &[PAGE, tries, right, done], |c| c.browser = Some("auto".into()));
    assert!(matches!(&r.outcome, Outcome::Done { summary } if !summary.contains("Not tried")), "{:?}\n{}", r.outcome, heard.last().unwrap());
    assert!(heard[1].contains("nobody has used index.html since it was last changed") && heard[1].contains("no browser was opened in this job"), "{}", heard[1]);
    assert!(heard[1].contains("finds words in a file"), "{}", heard[1]);
    assert_eq!(heard.len(), 4, "used once, it is done: {}", heard.last().unwrap());
    over(&dir);
    // no browser to be had: nothing is asked for that can't be done, but nothing is claimed either
    let honest = "```done\nYour workout tracker: open `index.html`, type a name and press Add. I couldn't try it in a browser here.\n```";
    let (r, _, heard, dir) = job("no-browser", "make me a workout tracker", &[], &[PAGE, honest], |_| {});
    assert!(matches!(&r.outcome, Outcome::Done { summary } if !summary.contains("Not tried")), "{:?}", r.outcome);
    assert!(heard[1].contains("no browser was opened in this job") && !heard[1].contains("nobody has used"), "{}", heard[1]);
    over(&dir);
}

#[test]
fn small_things_stay_quick() {
    // a word in a page, a line put right: one reply, and it is done
    for (name, ask, files, reply) in [
        ("word", "call it Workouts", &[("index.html", "<title>a</title>\n<h1>Work</h1>\n<button>Add</button>\n")][..], "```criteria\n- it is called Workouts :: verify: grep -q Workouts index.html\n```\n```edit index.html\n<<<<<<< SEARCH\n<h1>Work</h1>\n=======\n<h1>Workouts</h1>\n>>>>>>> REPLACE\n```\n```done\nIt says Workouts now.\n```"),
        ("line", "parse('') crashes", TESTS, "```criteria\n- it doesn't crash :: verify: python3 test_parse.py\n```\n```edit parse.py\n<<<<<<< SEARCH\n    return [int(x) for x in s.split(',')]\n=======\n    return [int(x) for x in s.split(',') if x]\n>>>>>>> REPLACE\n```\n```done\n`parse('')` gives `[]`.\n```"),
    ] {
        let (r, _, heard, dir) = job(name, ask, files, &[reply, "ok"], |c| c.browser = Some("auto".into()));
        assert!(matches!(&r.outcome, Outcome::Done { summary } if !summary.contains("Not tried")), "{name}: {:?}", r.outcome);
        assert_eq!(heard.len(), 1, "{name}: {}", heard.last().unwrap());
        over(&dir);
    }
}

#[test]
fn nothing_is_done_by_saying_so() {
    // "Done!" with nothing there, over and over: never done
    let (r, _, heard, dir) = job("at-once", "build me a chess game", &[], &["```criteria\n- it plays :: verify: python3 chess.py --selftest\n```\n```done\nThe chess game is ready!\n```", "```done\nReady!\n```", "It is all done."], |c| c.lead_steps = 3);
    assert!(!matches!(r.outcome, Outcome::Done { .. }), "{:?}", r.outcome);
    assert!(heard[1].contains("REFUSED"), "{}", heard[1]);
    over(&dir);
}

#[test]
fn the_closing_words_come_as_they_are_written() {
    let one = "```write note.md\n# Note\n```\n```done\nThe note is there, and it says what you wanted it to say. Open `note.md` to read all of it.\n```";
    let (_, events, _, dir) = job("closing", "write a note", &[], &[one], |_| {});
    let words = events.iter().filter_map(|e| if let Event::Closing { text, .. } = e { Some(text.as_str()) } else { None }).next_back().expect("they come before it is over");
    assert!(words.starts_with("The note is there, and"), "{words}");
    // (and in the end all of them, however quickly it wrote them)
    let all = events.iter().filter_map(|e| if let Event::Closing { text, whole: true, .. } = e { Some(text.as_str()) } else { None }).collect::<Vec<_>>();
    assert_eq!(all, ["The note is there, and it says what you wanted it to say. Open `note.md` to read all of it."]);
    assert!(!events.iter().any(|e| matches!(e, Event::Typing { text, .. } | Event::Said { text, .. } if text.contains("The note is there"))), "they aren't shown before it is true");
    over(&dir);
}
