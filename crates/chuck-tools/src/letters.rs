//! What a text file's bytes mean. Most are UTF-8; an old list, a Windows
//! program's export or a CSV from Excel often isn't. Such a file is read as
//! it's meant, and stays what it is when it's changed: the program that
//! reads it knows nothing else.

use encoding_rs::Encoding;
use std::path::Path;

/// What a DOS program wrote with: (its name, what the bytes from 128 on are).
#[derive(Debug, PartialEq)]
pub struct Dos(&'static str, &'static str);

/// West of the Oder, and east of it. (The American 437 has the same letters
/// as 850 wherever both have one.)
static DOS: [Dos; 2] = [
    Dos("cp850", "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}"),
    Dos("cp852", "ÇüéâäůćçłëŐőîŹÄĆÉĹĺôöĽľŚśÖÜŤťŁ×čáíóúĄąŽžĘę¬źČş«»░▒▓│┤ÁÂĚŞ╣║╗╝Żż┐└┴┬├─┼Ăă╚╔╩╦╠═╬¤đĐĎËďŇÍÎě┘┌█▄ŢŮ▀ÓßÔŃńňŠšŔÚŕŰýÝţ´\u{ad}˝˛ˇ˘§÷¸°¨˙űŘř■\u{a0}"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Letters {
    Utf8,
    /// With the mark in front that Excel needs to know it by.
    Utf8Marked,
    Utf16Le,
    Utf16Be,
    Old(&'static Encoding),
    Dos(&'static Dos),
}

impl Letters {
    /// What it's called (None: plain UTF-8, of which nothing need be said).
    pub fn name(self) -> Option<&'static str> {
        Some(match self {
            Letters::Utf8 => return None,
            Letters::Utf8Marked => "UTF-8 with a BOM",
            Letters::Utf16Le | Letters::Utf16Be => "UTF-16",
            Letters::Old(e) => e.name(),
            Letters::Dos(d) if d.0 == "cp852" => "the letters of DOS (code page 852)",
            Letters::Dos(_) => "the letters of DOS (code page 850)",
        })
    }

    /// What Python (and most else) calls it.
    pub fn codec(self) -> String {
        match self {
            Letters::Utf8 => "utf-8".into(),
            Letters::Utf8Marked => "utf-8-sig".into(),
            Letters::Utf16Le | Letters::Utf16Be => "utf-16".into(),
            Letters::Dos(d) => d.0.into(),
            Letters::Old(e) => e.name().to_lowercase().replace("windows-", "cp").replace("x-mac-cyrillic", "mac-cyrillic").replace("ibm866", "cp866"),
        }
    }

    /// Text as this file keeps it. Err: the first sign it has no letter for.
    pub fn bytes(self, text: &str) -> Result<Vec<u8>, char> {
        let wide = |mark: [u8; 2], two: fn(u16) -> [u8; 2]| mark.into_iter().chain(text.encode_utf16().flat_map(two)).collect();
        Ok(match self {
            Letters::Utf8 => text.as_bytes().to_vec(),
            Letters::Utf8Marked => [b"\xef\xbb\xbf", text.as_bytes()].concat(),
            Letters::Utf16Le => wide([0xff, 0xfe], u16::to_le_bytes),
            Letters::Utf16Be => wide([0xfe, 0xff], u16::to_be_bytes),
            Letters::Dos(d) => {
                let own: std::collections::HashMap<char, u8> = d.1.chars().zip(128..=255).collect();
                text.chars().map(|c| if c.is_ascii() { Ok(c as u8) } else { own.get(&c).copied().ok_or(c) }).collect::<Result<_, _>>()?
            }
            Letters::Old(e) => {
                let mut to = e.new_encoder();
                let mut out = Vec::with_capacity(to.max_buffer_length_from_utf8_without_replacement(text.len()).unwrap_or(text.len() * 4));
                match to.encode_from_utf8_to_vec_without_replacement(text, &mut out, true).0 {
                    encoding_rs::EncoderResult::Unmappable(c) => return Err(c),
                    _ => out,
                }
            }
        })
    }

    /// These bytes as text.
    pub fn text(self, b: &[u8]) -> String {
        let wide = |two: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.strip_prefix(b"\xff\xfe").or_else(|| b.strip_prefix(b"\xfe\xff")).unwrap_or(b)
            .as_chunks::<2>().0.iter().map(|c| two([c[0], c[1]])).collect::<Vec<_>>());
        match self {
            Letters::Utf8 => String::from_utf8_lossy(b).into_owned(),
            Letters::Utf8Marked => String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b)).into_owned(),
            Letters::Utf16Le => wide(u16::from_le_bytes),
            Letters::Utf16Be => wide(u16::from_be_bytes),
            Letters::Old(e) => e.decode_without_bom_handling(b).0.into_owned(),
            Letters::Dos(d) => {
                let own: Vec<char> = d.1.chars().collect();
                b.iter().map(|b| if b.is_ascii() { *b as char } else { own[*b as usize - 128] }).collect()
            }
        }
    }
}

/// The lines of a file too big to be looked at whole, one after the other:
/// what it's written in shows in the first that isn't plain, wherever that is.
pub struct Lines {
    pub letters: Letters,
    sure: bool,
}

impl Lines {
    /// From how it begins. None: no text, or one whose lines don't end where a byte says so (UTF-16).
    pub fn new(some: &[u8]) -> Option<Lines> {
        let letters = letters_of(some).filter(|l| !matches!(l, Letters::Utf16Le | Letters::Utf16Be))?;
        Some(Lines { letters, sure: !some.is_ascii() })
    }

    pub fn text<'a>(&mut self, line: &'a [u8]) -> std::borrow::Cow<'a, str> {
        match std::str::from_utf8(line) {
            Ok(t) if self.letters == Letters::Utf8 || line.is_ascii() => {
                self.sure |= !line.is_ascii();
                t.into()
            }
            _ => {
                if !self.sure {
                    self.letters = letters_of(line).unwrap_or(Letters::Utf8);
                    self.sure = true;
                }
                self.letters.text(line).into()
            }
        }
    }
}

/// Like `read_text`, for a file that is to be written back: only when that
/// would lose nothing of it.
pub fn read_exact(p: &Path) -> std::io::Result<(String, Letters)> {
    let b = std::fs::read(p)?;
    let not = |why: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, why.to_string());
    let l = letters_of(&b).ok_or_else(|| not("not a text file"))?;
    let text = l.text(&b);
    if l.bytes(&text).ok().as_deref() != Some(&b[..]) {
        return Err(not("some of its bytes are no letters, and would be lost: change it with a command that leaves them (sed, or Python on its bytes)"));
    }
    Ok((text, l))
}

/// How much of a file says what it is written in.
const ENOUGH: usize = 1 << 20;

/// What bytes are written in. None: this isn't text.
pub fn letters_of(b: &[u8]) -> Option<Letters> {
    match b {
        [0xff, 0xfe, ..] => return Some(Letters::Utf16Le),
        [0xfe, 0xff, ..] => return Some(Letters::Utf16Be),
        _ => {}
    }
    if b[..b.len().min(4096)].contains(&0) {
        return None;
    }
    let bad = match std::str::from_utf8(b) {
        Ok(_) => return Some(if b.starts_with(b"\xef\xbb\xbf") { Letters::Utf8Marked } else { Letters::Utf8 }),
        // (cut off in the middle of a letter)
        Err(e) if e.error_len().is_none() => return Some(Letters::Utf8),
        Err(e) => e.valid_up_to(),
    };
    // what isn't UTF-8 begins here; a damaged UTF-8 file has far more letters that are right than wrong
    let from = bad.saturating_sub(ENOUGH / 4);
    let some = &b[from..b.len().min(from + ENOUGH)];
    let (mut right, mut wrong) = (0usize, 0usize);
    for c in some.utf8_chunks() {
        right += c.valid().chars().filter(|c| !c.is_ascii()).count();
        wrong += usize::from(!c.invalid().is_empty());
    }
    if right > wrong {
        return Some(Letters::Utf8);
    }
    // (the sign that DOS programs ended a text with counts for nothing)
    let some = some.strip_suffix(b"\x1a").unwrap_or(some);
    // a file of some program's own, though there is no zero in its beginning
    let odd = some.iter().filter(|c| **c < 32 && !matches!(c, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b)).count();
    if odd * 50 > some.len() {
        return None;
    }
    let mut d = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    d.feed(some, true);
    Some(match d.guess(None, chardetng::Utf8Detection::Deny) {
        e if e == encoding_rs::UTF_8 => Letters::Utf8,
        e => older(some, e).unwrap_or(Letters::Old(e)),
    })
}

/// A file from DOS or an old Mac, whose letters Windows' pages know as signs:
/// `K”ln`, `B„ckerei`. A sign in the middle of a word tells. (`guess`: what
/// it would be else)
fn older(b: &[u8], guess: &'static Encoding) -> Option<Letters> {
    // (Chinese and Japanese stand together, not one sign inside each Latin word)
    if !guess.is_single_byte() && guess.decode_without_bom_handling(b).0.split(|c: char| c.is_ascii()).any(|r| r.chars().nth(1).is_some()) {
        return None;
    }
    // (nor is Latin text made of its rarer letters)
    let count = |f: fn(&u8) -> bool| b.iter().filter(|b| f(b)).count();
    if count(|b| !b.is_ascii()) > count(u8::is_ascii_alphabetic) * 2 {
        return None;
    }
    // does what a byte would mean stand well between these two letters?
    let fits = |c: Option<char>, (a, z): (u8, u8)| c.is_some_and(|c| c.is_alphabetic() && !matches!(c, 'ª' | 'º' | 'ˆ' | '˜' | 'ƒ') && (!c.is_uppercase() || ![a, z].iter().any(u8::is_ascii_lowercase)));
    let mut seen: Vec<(u8, (u8, u8))> = b.windows(3).filter(|w| !w[1].is_ascii() && [w[0], w[2]].iter().all(|n| n.is_ascii_alphabetic() || !n.is_ascii()) && (w[0].is_ascii() || w[2].is_ascii())).map(|w| (w[1], (w[0], w[2]))).collect();
    seen.truncate(20_000);
    let of = |l: Letters| { let all: Vec<Option<char>> = (0..=255u8).map(|b| l.text(&[b]).chars().next().filter(|c| *c != '\u{fffd}' && !c.is_control())).collect(); move |b: u8| all[b as usize] };
    // (a dash, an apostrophe or dots can stand between two words: they say nothing either way)
    let now = of(Letters::Old(guess));
    let well = |is: &dyn Fn(u8) -> Option<char>| seen.iter().filter(|(b, by)| fits(is(*b), *by)).count();
    let nothing = seen.iter().filter(|(b, _)| matches!(now(*b), Some('–' | '—' | '…' | '’' | '·' | '\u{a0}' | '\u{ad}'))).count();
    let right = if guess.is_single_byte() { well(&now) } else { 0 };
    if seen.len() - nothing <= right * 2 {
        return None;
    }
    let (n, best) = [Letters::Dos(&DOS[0]), Letters::Dos(&DOS[1]), Letters::Old(encoding_rs::MACINTOSH)].into_iter().map(|l| (well(&of(l)), l))
        .reduce(|a, b| if b.0 > a.0 { b } else { a })?;
    (n * 10 >= seen.len() * 9).then_some(best)
}

/// A text file's words, and what they're written in. Err for what isn't text.
pub fn read_text(p: &Path) -> std::io::Result<(String, Letters)> {
    let b = std::fs::read(p)?;
    let l = letters_of(&b).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "not a text file"))?;
    // (what is UTF-8 already isn't copied)
    let text = if l == Letters::Utf8 { String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()) } else { l.text(&b) };
    Ok((text, l))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dos_or_mac_file_is_no_windows_file() {
        let german = "1001;Müller & Söhne;Köln\r\n1002;Bäckerei Groß;Düsseldorf\r\n1003;Öztürk;Würzburg\r\n";
        let mac = Letters::Old(encoding_rs::MACINTOSH);
        for (l, text) in [(Letters::Dos(&DOS[0]), german), (Letters::Dos(&DOS[0]), "Le café a été fermé à cause de la grève. Où êtes-vous ?"), (Letters::Dos(&DOS[1]), "Żółw, gęś i źrebię: zażółć gęślą jaźń, Łódź"),
                          (mac, german), (mac, "Le café a été fermé à cause de la grève"), (Letters::Dos(&DOS[0]), "Grüße")] {
            let b = l.bytes(text).unwrap();
            assert_eq!((letters_of(&b), l.text(&b).as_str()), (Some(l), text));
        }
        // (DOS programs ended a text with this)
        let b = [&Letters::Dos(&DOS[0]).bytes("Köln").unwrap()[..], b"\x1a"].concat();
        assert_eq!(letters_of(&b), Some(Letters::Dos(&DOS[0])));
        // what Windows wrote stays its own
        for text in ["He said “hello” and—well—didn’t wait…what? naïve café", "„So“, sagte er, „geht’s nicht“ – Größe 5€", "l·l Barcel·lona ¿Qué? ©2020 Müller® 20°C 5²", "ÜBER GRÖSSE"] {
            let b = old("windows-1252", text);
            assert_eq!(letters_of(&b).unwrap().text(&b), text);
        }
        assert_eq!(Letters::Dos(&DOS[0]).bytes("a€"), Err('€'));
    }

    #[test]
    fn a_big_file_shows_its_letters_late() {
        let mut l = Lines::new(b"name;town\n").unwrap();
        assert_eq!((l.text(b"a;b").into_owned(), l.text(&old("windows-1252", "Müller;Köln")).into_owned(), l.text(&old("windows-1252", "é")).into_owned()), ("a;b".into(), "Müller;Köln".into(), "é".into()));
        assert!(l.letters.name().is_some());
        let mut l = Lines::new("Köln".as_bytes()).unwrap();
        assert_eq!((l.text("Zürich".as_bytes()).into_owned(), l.text(b"a\xffb").into_owned()), ("Zürich".into(), "a\u{fffd}b".into()));
        assert!(Lines::new(b"\xff\xfea\0").is_none() && Lines::new(b"\x7fELF\0\0").is_none());
    }

    fn old(name: &str, text: &str) -> Vec<u8> {
        encoding_rs::Encoding::for_label(name.as_bytes()).unwrap().encode(text).0.into_owned()
    }

    #[test]
    fn what_a_file_is_written_in_is_told_from_its_bytes() {
        let german = "Vorname;Name;Straße\nJürgen;Groß;Am Bühl 3\nZoë;Müller;Gärtnerweg 9\n";
        for (name, text) in [("windows-1252", german), ("windows-1252", "caf\u{e9} \u{20ac}5 \u{2013} d\u{e9}j\u{e0} vu"), ("windows-1251", "Привет, это старый файл с адресами\n"),
            ("shift_jis", "これは古いファイルです。住所録\n"), ("gbk", "这是一个旧的通讯录文件，里面有地址\n"), ("windows-1250", "Příliš žluťoučký kůň úpěl ďábelské ódy, łódź\n")] {
            let b = old(name, text);
            let l = letters_of(&b).unwrap();
            assert_eq!((l.text(&b).as_str(), l.bytes(text).unwrap() == b), (text, true), "{name}: {l:?}");
        }
        assert_eq!(letters_of(german.as_bytes()), Some(Letters::Utf8));
        assert_eq!(letters_of(&german.as_bytes()[..18]), Some(Letters::Utf8), "cut in the middle of the ß");
        assert_eq!(letters_of(b""), Some(Letters::Utf8));
        // damaged: still what it was
        let mut b = german.as_bytes().to_vec();
        b.insert(9, 0xff);
        assert_eq!(letters_of(&b), Some(Letters::Utf8));
        // no text at all
        assert_eq!(letters_of(b"\x7fELF\x01\0\0"), None);
        assert_eq!(letters_of(&(0..4000u32).map(|i| (i * i % 251) as u8 + 1).collect::<Vec<_>>()), None);
        for l in [Letters::Utf16Le, Letters::Utf16Be, Letters::Utf8Marked] {
            let b = l.bytes(german).unwrap();
            assert_eq!((letters_of(&b), l.text(&b).as_str()), (Some(l), german));
        }
        let l = letters_of(&old("windows-1252", german)).unwrap();
        assert_eq!((l.name(), l.codec().as_str(), l.bytes("a → b")), (Some("windows-1252"), "cp1252", Err('→')));
    }
}
