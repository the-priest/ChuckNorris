//! Documents in a job: written from plain text, seen as they come out, read,
//! searched and changed, whatever program made them.

use chuck_win::names::Real;
use chuck_model::{ChatRequest, Scripted};
use chuck_runtime::{Event, Events, Job, JobReport, Outcome, Runtime, RuntimeConfig};
use chuck_sandbox::Access;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, OnceLock};

fn home() -> PathBuf {
    static H: OnceLock<PathBuf> = OnceLock::new();
    H.get_or_init(|| {
        let h = std::env::temp_dir().real().unwrap().join(format!("chuck-papers-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(h.join("Documents")).unwrap();
        // SAFETY: before any other thread of this program reads the environment (every test starts here)
        unsafe {
            std::env::set_var("HOME", &h);
            std::env::set_var("XDG_CONFIG_HOME", h.join(".config"));
            std::env::set_var("XDG_DATA_HOME", h.join(".local/share"));
            std::env::set_var("XDG_CACHE_HOME", h.join(".cache"));
        }
        h
    }).clone()
}

/// What the job's last message says, and how many pictures are in it.
fn heard(r: &ChatRequest) -> (String, usize) {
    let c = &r.messages.last().unwrap()["content"];
    match c.as_array() {
        None => (c.as_str().unwrap_or("").to_string(), 0),
        Some(a) => (a.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"), a.iter().filter(|p| p["type"] == "image_url").count()),
    }
}

fn run(name: &str, model: &Arc<Scripted>, dir: PathBuf, access: Access) -> (JobReport, Vec<Event>) {
    let (tx, rx) = channel();
    let cfg = RuntimeConfig { store: home().join(format!(".store-{name}")), access, ..RuntimeConfig::default() };
    let r = Runtime::new(model.clone(), cfg, Events(Some(tx))).run(Job::new("the papers", dir));
    (r, rx.try_iter().collect())
}

fn there(cmd: &str) -> bool {
    chuck_office::see::has(cmd)
}

#[test]
fn a_report_a_sheet_and_slides_are_written_read_and_changed() {
    let h = home();
    let model = Arc::new(Scripted::new().replies([
        "```write Documents/r.docx\n---\ntitle: Rent\n---\nWe pay **€900** a month.\n\n| What | Cost |\n|---|---:|\n| Rent | €900 |\n| Total | €900 |\n```\n\
         ```write Documents/b.xlsx\n# Costs\nWhat,Cost\nRent,€900.00\nWater,€30.50\nTotal,=SUM(B2:B3)\n```\n```write Documents/s.pptx\n## One\n- a point\n\nNotes: say hello\n```\n```append Documents/r.docx\nmore\n```",
        "```read Documents/r.docx```\n```grep Water Documents```\n```edit Documents/b.xlsx\nB3 = 40\nA5 = Checked\n```\n\
         ```edit Documents/r.docx\n<<<<<<< SEARCH\nWe pay €900 a month.\n=======\nWe pay €950 a month from January.\n>>>>>>> REPLACE\n```",
        "```read Documents/b.xlsx```\n```read Documents/s.pptx```\n```read Documents/r.docx```",
        "All three are ready.",
    ]));
    let (r, events) = run("three", &model, h.clone(), Access::Full);
    assert!(matches!(r.outcome, Outcome::Done { .. } | Outcome::Answered { .. }), "{:?}", r.outcome);
    let c = model.seen.lock().unwrap();
    let (first, pics) = heard(&c[1]);
    assert!(first.contains("[created Documents/r.docx"), "{first}");
    // what the formulas came to is said at once, and that a document isn't added to
    assert!(first.contains("Total | €930.50 [=SUM(B2:B3)]") && first.contains("append failed, nothing was changed"), "{first}");
    if there("soffice") && there("pdftoppm") {
        assert_eq!(pics, 2, "the report and the slides are shown as they came out: {first}");
        assert!(first.contains("LOOK Documents/r.docx (its one page)"), "{first}");
    }
    let (second, _) = heard(&c[2]);
    assert!(second.contains("We pay **€900** a month.") && second.contains("Water") && second.contains("b.xlsx:"), "{second}");
    let (third, _) = heard(&c[3]);
    assert!(third.contains("| Total | 940 [=SUM(B2:B3)]") && third.contains("Checked") && third.contains("say hello") && third.contains("We pay **€950** a month from January."), "{third}");
    // the user reads what changed, not a zip's bytes
    let diffs: Vec<String> = events.iter().filter_map(|e| if let Event::Action { tool, summary, .. } = e { Some(format!("{tool} {summary}")) } else { None }).collect();
    assert!(diffs.iter().any(|d| d.starts_with("edit changed Documents/r.docx (+1 −1)")), "{diffs:?}");
}

#[test]
fn a_pdf_is_printed_read_and_its_pages_looked_at() {
    let h = home();
    if !(there("pdftotext") && (there("soffice") || chuck_web::browser::find("auto").is_ok())) {
        return;
    }
    let model = Arc::new(Scripted::new().replies([
        "```write Documents/letter.pdf\n---\ntitle: A letter\n---\nDear all, the river was calm.\n\n\\newpage\n\n## Second\nGoodbye.\n```",
        "```read Documents/letter.pdf```\n```look Documents/letter.pdf 2```\n```look Documents/none.pdf```\n```write Documents/x.pdf\n<!doctype html><h1>Own page</h1><p>made by hand</p>\n```",
        "```read Documents/x.pdf```\n```edit Documents/letter.pdf\n<<<<<<< SEARCH\nDear\n=======\nHi\n>>>>>>> REPLACE\n```",
        "Done.",
    ]));
    let (r, _) = run("pdf", &model, h.clone(), Access::Full);
    assert!(matches!(r.outcome, Outcome::Done { .. } | Outcome::Answered { .. }), "{:?}", r.outcome);
    let c = model.seen.lock().unwrap();
    let (first, pics) = heard(&c[1]);
    assert!(first.contains("[created Documents/letter.pdf") && first.contains("2 pages") && pics == 1, "{first}");
    let (second, _) = heard(&c[2]);
    assert!(second.contains("page 2 of 2") && second.contains("the river was calm") && second.contains("no such file: Documents/none.pdf"), "{second}");
    let (third, _) = heard(&c[3]);
    assert!(third.contains("nothing was changed") && third.contains("printed on a page aren't changed"), "{third}");
    if chuck_web::browser::find("auto").is_ok() {
        assert!(third.contains("by hand"), "{third}");
    }
    assert!(std::fs::read_dir(h.join("Documents")).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().starts_with(".chuck")), "nothing is left behind");
}

#[test]
fn a_picture_is_seen_not_called_binary_and_a_scan_too() {
    let h = home();
    let d = h.join("Documents/pics");
    std::fs::create_dir_all(&d).unwrap();
    let px = |w, h| chuck_office::see::png(&chuck_office::see::Image { w, h, rgb: [200, 40, 40].repeat(w * h) });
    std::fs::write(d.join("red.png"), px(40, 30)).unwrap();
    std::fs::write(d.join("data.sqlite"), b"SQLite format 3\0\0\0\0").unwrap();
    std::fs::write(d.join("win.txt"), "\u{feff}Zdravo svete".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()).unwrap();
    let model = Arc::new(Scripted::new().replies(["```read red.png```\n```read data.sqlite```\n```read win.txt```", "It's red."]));
    let (r, _) = run("pics", &model, d.clone(), Access::Sandbox);
    assert!(matches!(r.outcome, Outcome::Done { .. } | Outcome::Answered { .. }), "{:?}", r.outcome);
    let c = model.seen.lock().unwrap();
    let (t, pics) = heard(&c[1]);
    assert!(pics == 1 && t.contains("LOOK red.png (a picture)") && t.contains("an SQLite database") && t.contains("Zdravo svete"), "{t}");
}

#[test]
fn a_restricted_folder_shows_nothing_from_outside() {
    let h = home();
    let d = h.join("Projects/p");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(h.join("Documents/private.png"), b"x").unwrap();
    let out = h.join("Documents/private.png").display().to_string();
    let model = Arc::new(Scripted::new().replies([format!("```look {out}```\n```write a.docx\n![me]({out})\n```\n```write b.docx\nplain\n```"), "Done.".into()]));
    let (_, _) = run("outside", &model, d.clone(), Access::Sandbox);
    let c = model.seen.lock().unwrap();
    let (t, pics) = heard(&c[1]);
    assert!(t.contains("is outside the project") && t.contains("is outside this folder") && t.contains("created b.docx") && !d.join("a.docx").exists(), "{t}");
    assert!(pics <= 1, "only the document it made itself");
}

#[test]
fn a_pdf_form_is_filled_in_signed_and_seen() {
    let h = home();
    if !(there("pdftotext") && there("pdftoppm")) {
        return;
    }
    let d = h.join("Documents/forms");
    std::fs::create_dir_all(&d).unwrap();
    let form = "%PDF-1.4\n1 0 obj <</Type/Catalog/Pages 2 0 R/AcroForm<</Fields[5 0 R]/DA(/Helv 0 Tf 0 g)>>>> endobj\n2 0 obj <</Type/Pages/Count 2/Kids[3 0 R 7 0 R]/MediaBox[0 0 300 200]/Resources<</Font<</F1 6 0 R>>>>>> endobj\n\
        3 0 obj <</Type/Page/Parent 2 0 R/Contents 4 0 R>> endobj\n4 0 obj <</Length 50>> stream\nBT /F1 11 Tf 20 160 Td (Please read this) Tj ET\nendstream endobj\n\
        5 0 obj <</Type/Annot/Subtype/Widget/FT/Tx/T(f1)/Rect[100 155 250 172]>> endobj\n6 0 obj <</Type/Font/Subtype/Type1/BaseFont/Helvetica>> endobj\n\
        7 0 obj <</Type/Page/Parent 2 0 R/Contents 8 0 R/Annots[5 0 R]>> endobj\n8 0 obj <</Length 80>> stream\nBT /F1 11 Tf 20 160 Td (Full name:) Tj 0 -60 Td (Signature:) Tj ET\nendstream endobj\ntrailer <</Root 1 0 R>>\n%%EOF\n";
    std::fs::write(d.join("form.pdf"), form).unwrap();
    std::fs::write(d.join("sign.png"), chuck_office::see::png(&chuck_office::see::Image { w: 60, h: 20, rgb: [10, 20, 160].repeat(1200) })).unwrap();
    std::fs::write(h.join("Documents/outside.png"), std::fs::read(d.join("sign.png")).unwrap()).unwrap();
    let out = h.join("Documents/outside.png").display().to_string();
    let model = Arc::new(Scripted::new().replies([
        "```read form.pdf```".into(),
        format!("```edit form.pdf\npage 2 after \"Signature:\" = {out}\n```\n```edit form.pdf\nf1 = Đorđe Šćepanović\npage 2 after \"Signature:\" = sign.png\n```"),
        "Filled in and signed.".into(),
    ]));
    let (r, _) = run("form", &model, d.clone(), Access::Sandbox);
    assert!(matches!(r.outcome, Outcome::Done { .. } | Outcome::Answered { .. }), "{:?}", r.outcome);
    let c = model.seen.lock().unwrap();
    let (first, _) = heard(&c[1]);
    assert!(first.contains("p2 f1 «Full name» = \"\"") && first.contains("Please read this"), "{first}");
    let (second, pics) = heard(&c[2]);
    // a restricted folder uses nothing from outside it; the page that changed is shown, and only that
    assert!(second.contains("no picture") && second.contains("f1 = Đorđe Šćepanović") && second.contains("page 2: sign.png"), "{second}");
    assert!(pics == 1 && second.contains("(page 2 of 2)"), "{second}");
    assert!(chuck_office::see::pdf_text(&d.join("form.pdf")).unwrap().contains("Đorđe Šćepanović"));
}

#[test]
fn a_translation_looks_the_same_and_a_database_is_asked() {
    let h = home();
    std::fs::create_dir_all(h.join("Deals")).unwrap();
    chuck_office::write(&h.join("Deals/Vertrag.docx"), "---\nheader: Weber GmbH\n---\n# Vertrag\n\nDie **Miete** ist am Ersten fällig.\n\n- Küche\n- Bad\n").unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```write Deals/Contract.docx like Deals/Vertrag.docx\n# Contract\n\n**Rent** is due on the first.\n\n- Kitchen\n- Bathroom\n\n[header] Weber Ltd\n```\n\
         ```write Deals/Short.docx like Deals/Vertrag.docx\n# Contract\n```\n```write Deals/None.docx like Deals/nothing.docx\n# Contract\n```",
        "```sql Deals/rents.db\ncreate table rent(who text, euro int);\ninsert into rent values ('Ana', 745), ('Ben', 910);\nselect who, euro from rent where euro > 800;\n```\nThis shows it:\n```sql\nselect 1\n```",
        "Done: the contract is in English, and Ben pays the most.",
    ]));
    let (r, events) = run("like", &model, h.clone(), Access::Full);
    assert!(matches!(r.outcome, Outcome::Done { .. } | Outcome::Answered { .. }), "{:?}", r.outcome);
    let c = model.seen.lock().unwrap();
    let (first, _) = heard(&c[1]);
    assert!(first.contains("[created Deals/Contract.docx") && first.contains("the layout of Vertrag.docx, with 5 of its 5 lines"), "{first}");
    assert!(first.contains("the old text has 5 lines and cells, the new one 1") && first.contains("there is no file"), "{first}");
    assert!(!h.join("Deals/Short.docx").exists() && !h.join("Deals/None.docx").exists());
    let now = chuck_office::read::read(&h.join("Deals/Contract.docx")).unwrap();
    assert!(now.contains("**Rent** is due on the first.") && now.contains("- Kitchen\n- Bathroom") && now.contains("[header] Weber Ltd"), "{now}");
    let (second, _) = heard(&c[2]);
    assert!(second.contains("Ben") && !second.contains("Ana  "), "{second}");
    let done: Vec<String> = events.iter().filter_map(|e| if let Event::Action { tool, arg, ok, summary, .. } = e { let d = chuck_runtime::words::did(tool, arg, *ok, summary); Some(format!("{} {}", d.verb, d.what)) } else { None }).collect();
    assert!(done.iter().any(|d| d.starts_with("In rents.db: create table rent")), "{done:?}");
}

#[test]
fn a_locked_file_opens_with_the_password_the_user_gave() {
    let h = home();
    std::fs::create_dir_all(h.join("Pay")).unwrap();
    chuck_office::write(&h.join("Pay/open.xlsx"), "# Pay\nName,Euro\nAna,2500\n").unwrap();
    let shut = chuck_office::lock::shut(&std::fs::read(h.join("Pay/open.xlsx")).unwrap(), "sommer 26").unwrap();
    std::fs::write(h.join("Pay/pay.xlsx"), &shut).unwrap();
    std::fs::remove_file(h.join("Pay/open.xlsx")).unwrap();
    let model = Arc::new(Scripted::new().replies([
        "```read Pay/pay.xlsx```\n```read Pay/pay.xlsx password: winter```\n```read Pay/pay.xlsx password: \"sommer 26\"```",
        "```edit Pay/pay.xlsx password: sommer 26\nA3 = Ben\nB3 = 2600\n```\n```write Pay/letter.docx password: x1\n# Pay\n\nBen has 2600.\n```\n```write Pay/note.txt password: x1\nhello\n```",
        "Ben is in the list, and it is locked as before.",
    ]));
    let (r, events) = run("locked", &model, h.clone(), Access::Full);
    assert!(matches!(r.outcome, Outcome::Done { .. } | Outcome::Answered { .. }), "{:?}", r.outcome);
    let c = model.seen.lock().unwrap();
    let (first, _) = heard(&c[1]);
    assert!(first.contains("it is locked with a password. ```read") && first.contains("that password doesn't open it") && first.contains("| Ana | 2500 |"), "{first}");
    let (second, _) = heard(&c[2]);
    assert!(second.contains("Pay/pay.xlsx is locked with that password") && second.contains("Pay/note.txt wasn't written"), "{second}");
    // the user's file is locked still, says what it should, and nothing of it lies about
    let now = std::fs::read(h.join("Pay/pay.xlsx")).unwrap();
    let open = chuck_office::lock::open(&now, "sommer 26").unwrap();
    assert!(chuck_office::read::text(&open, "xlsx").unwrap().contains("| Ben | 2600 |") && chuck_office::lock::open(&now, "x1").is_err());
    let letter = chuck_office::lock::open(&std::fs::read(h.join("Pay/letter.docx")).unwrap(), "x1").unwrap();
    assert!(chuck_office::read::text(&letter, "docx").unwrap().contains("Ben has 2600."));
    assert!(!h.join("Pay/note.txt").exists());
    let left = walk(&h).into_iter().filter(|p| p.components().any(|c| c.as_os_str() == "opened")).collect::<Vec<_>>();
    assert!(left.is_empty(), "{left:?}");
    let done: Vec<String> = events.iter().filter_map(|e| if let Event::Action { tool, arg, ok, summary, .. } = e { let d = chuck_runtime::words::did(tool, arg, *ok, summary); Some(format!("{} {} {}", d.verb, d.what, d.result)) } else { None }).collect();
    assert!(done.contains(&"Couldn't read Pay/pay.xlsx it is locked with a password".to_string()) && done.contains(&"Read pay.xlsx ".to_string())
        && done.contains(&"Put a password on Pay/pay.xlsx ".to_string()) && !done.iter().any(|d| d.contains("sommer")), "{done:#?}");
}

fn walk(d: &std::path::Path) -> Vec<PathBuf> {
    std::fs::read_dir(d).into_iter().flatten().flatten().flat_map(|e| if e.path().is_dir() { walk(&e.path()) } else { vec![e.path()] }).collect()
}
