//! PDFs are changed in place: forms filled in, signatures and words put on
//! pages, pages kept, dropped, turned and added; damaged and protected files
//! too; and what goes wrong is said while the file stays as it was.

use chuck_office::{pdf, see};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Made by hand, with no table of where its things are: that is found out.
const FORM: &str = "%PDF-1.4
1 0 obj <</Type/Catalog/Pages 2 0 R/AcroForm<</Fields[10 0 R 11 0 R 12 0 R 13 0 R 14 0 R 17 0 R]/DA(/Helv 0 Tf 0 g)>>>> endobj
2 0 obj <</Type/Pages/Count 3/Kids[3 0 R 4 0 R 5 0 R]/MediaBox[0 0 300 400]/Resources<</Font<</F1 6 0 R>>>>>> endobj
3 0 obj <</Type/Page/Parent 2 0 R/Contents 7 0 R/Annots[10 0 R 11 0 R 12 0 R 13 0 R 15 0 R 16 0 R]>> endobj
4 0 obj <</Type/Page/Parent 2 0 R/Contents 8 0 R/Annots[17 0 R]>> endobj
5 0 obj <</Type/Page/Parent 2 0 R/Contents 9 0 R/Rotate 90>> endobj
6 0 obj <</Type/Font/Subtype/Type1/BaseFont/Helvetica>> endobj
7 0 obj <</Length 190>> stream
BT /F1 11 Tf 20 360 Td (Full name:) Tj 0 -30 Td (Code:) Tj 0 -30 Td (City:) Tj 0 -30 Td (I agree) Tj 0 -60 Td (Signature:) Tj 100 0 Td (Date: Date:) Tj ET
endstream endobj
8 0 obj <</Length 60>> stream
BT /F1 11 Tf 20 360 Td (The hidden clause) Tj 0 -20 Td (Clause) Tj ET
endstream endobj
9 0 obj <</Length 60>> stream
BT /F1 11 Tf 0 1 -1 0 60 20 Tm (Lying down:) Tj ET
endstream endobj
10 0 obj <</Type/Annot/Subtype/Widget/FT/Tx/T(name)/Ff 2/Rect[100 355 250 372]>> endobj
11 0 obj <</Type/Annot/Subtype/Widget/FT/Tx/T(code)/Ff 16777216/MaxLen 5/Rect[100 325 200 342]>> endobj
12 0 obj <</Type/Annot/Subtype/Widget/FT/Ch/T(city)/Ff 131072/Opt[[(bg)(Beograd)][(ns)(Novi Sad)]]/Rect[100 295 200 312]>> endobj
13 0 obj <</Type/Annot/Subtype/Widget/FT/Btn/T(agree)/Rect[70 267 82 279]>> endobj
14 0 obj <</FT/Btn/T(size)/Ff 32768/Kids[15 0 R 16 0 R]>> endobj
15 0 obj <</Type/Annot/Subtype/Widget/Parent 14 0 R/Rect[20 240 32 252]/AS/Off/AP<</N<</small 18 0 R/Off 18 0 R>>>>>> endobj
16 0 obj <</Type/Annot/Subtype/Widget/Parent 14 0 R/Rect[90 240 102 252]/AS/Off/AP<</N<</large 18 0 R/Off 18 0 R>>>>>> endobj
17 0 obj <</Type/Annot/Subtype/Widget/FT/Tx/T(more)/TU(What else)/Ff 4096/Rect[20 200 200 300]>> endobj
18 0 obj <</Type/XObject/Subtype/Form/BBox[0 0 12 12]/Length 0>> stream

endstream endobj
trailer <</Root 1 0 R>>
%%EOF
";

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-pdf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("form.pdf"), FORM).unwrap();
    let ink = see::Image { w: 60, h: 20, rgb: [10, 20, 160].repeat(1200) };
    std::fs::write(d.join("sign.png"), see::png(&ink)).unwrap();
    d
}

fn edit(p: &Path, lines: &str) -> Result<String, String> {
    let d = p.parent().unwrap().to_path_buf();
    pdf::edit(p, lines, &move |n| Some(d.join(n)).filter(|p| p.is_file())).map(|e| e.said)
}

fn fields(p: &Path) -> String {
    pdf::fields(p).unwrap_or_default()
}

fn poppler() -> bool {
    see::has("pdftotext")
}

#[test]
fn a_form_is_listed_filled_in_and_read_back() {
    let d = folder("form");
    let p = d.join("form.pdf");
    let l = fields(&p);
    assert!(l.contains("p2 more «What else» = \"\" (several lines)") && l.contains("(at most 5 letters)") && l.contains("[Beograd | Novi Sad]") && l.contains("(needed)"), "{l}");
    if poppler() {
        // what each is for stands beside it
        assert!(l.contains("p1 name «Full name» = \"\"") && l.contains("«I agree» = no [yes | no]"), "{l}");
    }
    // one wrong line, and nothing is written
    for (bad, why) in [("name = Ana\ncode = 123456", "at most 5 letters"), ("nam = Ana", "there are: name, "), ("city = Niš", "Beograd | Novi Sad"), ("size = huge", "small | large"), ("name = A\nhello there you", "")] {
        let r = edit(&p, bad);
        if why.is_empty() {
            assert!(r.unwrap().contains("name = A\nhello there you"), "a longer text goes on in the next line");
            std::fs::write(&p, FORM).unwrap();
        } else {
            let e = r.unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
            assert_eq!(std::fs::read(&p).unwrap(), FORM.as_bytes(), "{bad}");
        }
    }
    let said = edit(&p, "name = Đorđe \"Žika\" Šćepanović\ncode = 12345\n- city: = novi sad\nagree = yes\nsize = large\nmore = One line, (with) \\ odd = things.\nAnd another.\n").unwrap();
    assert!(said.contains("city: = novi sad") || said.contains("city = novi sad"), "{said}");
    let l = fields(&p);
    for want in ["= \"Đorđe \\\"Žika\\\" Šćepanović\"", "= \"12345\"", "= \"Novi Sad\"", "= yes", "= \"large\"", "= \"One line, (with) \\\\ odd = things.\\nAnd another.\""] {
        assert!(l.contains(want), "{want}: {l}");
    }
    if poppler() {
        let t = see::pdf_text(&p).unwrap();
        assert!(t.contains("Šćepanović") && t.contains("Novi Sad") && t.contains("odd = things"), "every reader shows it: {t}");
    }
    // changed once more, emptied, and made part of the page
    edit(&p, "code =\nagree = no\nsize = small").unwrap();
    let l = fields(&p);
    assert!(l.contains("code") && !l.contains("12345") && l.contains("= no ") && l.contains("= \"small\""), "{l}");
    edit(&p, "flatten").unwrap();
    assert!(fields(&p).is_empty());
    if poppler() {
        assert!(see::pdf_text(&p).unwrap().contains("Šćepanović"));
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn words_and_a_signature_go_where_they_are_said_to() {
    let d = folder("sign");
    let p = d.join("form.pdf");
    if !poppler() {
        return;
    }
    let e = edit(&p, "page 1 after \"Date:\" = today").unwrap_err();
    assert!(e.contains("2 times") && e.contains("1 is \"Date: Date:\" at 120,"), "{e}");
    let e = edit(&p, "page 1 after \"Nowhere\" = x\npage 9 at 1,1 = x\npage 1 at 5,5 = none.png").unwrap_err();
    assert!(e.contains("isn't on page 1") && e.contains("no page 9: it has 3") && e.contains("no picture none.png"), "{e}");
    let said = edit(&p, "page 1 after \"Signature:\" = sign.png\npage 1 after \"Date:\" 2 = 23. 12. 2026\npage 3 under \"Lying down:\" = beneath it, Ž\npage all at 5,5 size 8 = Copy").unwrap();
    assert!(said.contains("page 1-3: Copy"), "{said}");
    // of "The hidden clause" and "Clause", the one that stands by itself
    edit(&p, "page 2 after \"clause\" = 7b").unwrap();
    let w = see::pdf_words(&p, 1, 3).unwrap();
    assert!(w[1].iter().find(|w| w.t == "7b").is_some_and(|b| b.y0 > 45.0 && b.y0 < 62.0));
    let at = |page: usize, t: &str| w[page].iter().find(|w| w.t == t).unwrap_or_else(|| panic!("{t} isn't there"));
    let (label, date) = (w[0].iter().rfind(|w| w.t == "Date:").unwrap(), at(0, "23."));
    assert!(date.x0 > label.x1 && date.x0 < label.x1 + 10.0 && (date.y1 - label.y1).abs() < 1.5, "on the line, right after it");
    // (a page that lies on its side: what is put on it is upright as it is seen)
    let (down, under) = (at(2, "Lying"), at(2, "beneath"));
    assert!((under.x0 - down.x0).abs() < 2.0 && under.y0 > down.y0 && under.y0 < down.y1 + 6.0, "{} {} {} {}", under.x0, down.x0, under.y0, down.y1);
    assert!(at(0, "Copy").x0 < 8.0 && at(2, "Copy").y0 < 8.0);
    if see::has("pdftoppm") {
        assert_eq!(see::pdf_look(&p, 1, 3).unwrap().3, 3);
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn pages_are_dropped_kept_turned_and_added_and_what_is_gone_is_gone() {
    let d = folder("pages");
    let (p, other) = (d.join("form.pdf"), d.join("other.pdf"));
    std::fs::copy(&p, &other).unwrap();
    for (bad, why) in [("delete page 4", "no page 4"), ("delete pages 1-3", "no page would be left"), ("add nothing.pdf", "no file nothing.pdf"), ("add other.pdf 2-9", "no page 9"), ("make it nicer", "isn't understood")] {
        let e = edit(&p, bad).unwrap_err();
        assert!(e.contains(why), "{bad}: {e}");
    }
    let said = edit(&p, "delete page 2").unwrap();
    assert!(said.contains("it has 2 pages now"), "{said}");
    let b = std::fs::read(&p).unwrap();
    assert!(!b.windows(13).any(|w| w == b"hidden clause"), "what was taken out isn't in the file any more");
    let l = fields(&p);
    assert!(!l.contains("What else") && l.contains("name"), "its fields went with it: {l}");
    // merged: the same names once more, each still to be filled in
    let said = edit(&p, "add other.pdf 2, 1 after page 1\nadd sign.png\nrotate page 1 left").unwrap();
    assert!(said.contains("added 2 pages of other.pdf") && said.contains("it has 5 pages now"), "{said}");
    edit(&p, "name = first\nname_2 = second\nmore = third").unwrap();
    let l = fields(&p);
    assert!(l.contains("p1 name") && l.contains("\"first\"") && l.contains("p3 name_2") && l.contains("\"second\"") && l.contains("p2 more"), "{l}");
    if poppler() {
        assert_eq!(see::pdf_info(&p).unwrap().0, 5);
        edit(&p, "keep 3, 1").unwrap();
        let w = see::pdf_words(&p, 1, 2).unwrap();
        assert!(w[0].iter().any(|w| w.t == "second") && w[1].iter().any(|w| w.t == "first"), "in that order");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_protected_or_packed_file_is_opened_and_a_locked_one_says_so() {
    let d = folder("locked");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pdf");
    for name in ["rc4", "aes128", "aes256", "packed"] {
        let p = d.join(format!("{name}.pdf"));
        std::fs::copy(from.join(format!("{name}.pdf")), &p).unwrap();
        assert!(fields(&p).contains("= \"Ana (1)\""), "{name}: {}", fields(&p));
        let said = edit(&p, "name = Šaban").unwrap();
        assert_eq!(said.contains("protected"), name != "packed", "{said}");
        assert!(fields(&p).contains("= \"Šaban\""), "{name}");
        if poppler() {
            let t = see::pdf_text(&p).unwrap();
            assert!(t.contains("Name:") && t.contains("Šaban"), "{name}: {t}");
        }
    }
    // signed with a certificate: that no longer holds for a changed file, which is said
    let p = d.join("signed.pdf");
    std::fs::write(&p, FORM.replace("/FT/Tx/T(more)/TU(What else)/Ff 4096", "/FT/Sig/T(more)/V<</Type/Sig/ByteRange[0 1 2 3]/Contents<00>>>")).unwrap();
    assert!(fields(&p).contains("more = signed") && edit(&p, "name = x").unwrap().contains("it was signed with a certificate"), "{}", fields(&p));
    let p = d.join("password.pdf");
    std::fs::copy(from.join("password.pdf"), &p).unwrap();
    assert!(edit(&p, "name = x").unwrap_err().contains("locked with a password"));
    // no PDF at all, and one that broke off
    for (b, why) in [(&b"<!DOCTYPE html><html>sign in"[..], "a web page"), (b"", "empty"), (b"hello", "isn't a PDF"), (&FORM.as_bytes()[..60], "broke off")] {
        std::fs::write(&p, b).unwrap();
        let e = edit(&p, "name = x").unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

/// `CHUCK_BROKEN=20000` for a long run.
#[test]
fn a_damaged_pdf_is_read_as_far_as_it_goes_or_refused() {
    let d = folder("damaged");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pdf");
    let whole: Vec<Vec<u8>> = ["rc4", "aes256", "packed"].iter().map(|n| std::fs::read(from.join(format!("{n}.pdf"))).unwrap()).chain([FORM.as_bytes().to_vec()]).collect();
    let many = std::env::var("CHUCK_BROKEN").ok().and_then(|n| n.parse().ok()).unwrap_or(400u64);
    const ODD: &[&[u8]] = &[b"<<", b">>", b"[", b"]", b"(", b")", b" 0 R", b"-", b"0", b"99999999999999999999", b"9223372036854775807", b"4294967295", b"obj", b"stream", b"endstream", b"\0", b"/Kids", b"/Prev 0", b"xref", b"trailer"];
    let mut x = 88_172_645_463_325_252u64;
    let mut roll = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n.max(1) as u64) as usize
    };
    let p = d.join("bad.pdf");
    for i in 0..many {
        let mut b = whole[roll(whole.len())].clone();
        for _ in 0..roll(12) + 1 {
            let at = roll(b.len());
            match roll(5) {
                0 => b[at] = roll(256) as u8,
                1 => { b.drain(at..(at + roll(60)).min(b.len())); }
                2 | 3 => { let odd = ODD[roll(ODD.len())]; b.splice(at..at, odd.iter().copied()); }
                _ => { let bit = b[at..(at + roll(90)).min(b.len())].to_vec(); let to = roll(b.len()); b.splice(to..to, bit); }
            }
        }
        std::fs::write(&p, &b).unwrap();
        let t0 = Instant::now();
        let lines = ["name = Žika", "keep last", "page 1 at 9,9 = x\nflatten", "add form.pdf\nrotate all left", "add bad.pdf"][roll(5)];
        let r = std::panic::catch_unwind(|| (pdf::fields(&p), edit(&p, lines))).unwrap_or_else(|_| {
            std::fs::write(std::env::temp_dir().join("chuck-bad.pdf"), &b).unwrap();
            panic!("round {i} died ({lines:?}); the file is kept as chuck-bad.pdf")
        });
        if let Err(e) = r.1 {
            assert!(e.len() > 5);
        }
        assert!(t0.elapsed().as_secs() < 20, "round {i} took {:?}", t0.elapsed());
    }
    std::fs::remove_dir_all(d).unwrap();
}
