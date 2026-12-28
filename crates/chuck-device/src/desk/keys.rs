//! Keys by the names people and models give them, as the kernel numbers them and as X11 calls them; and which of them, held
//! how, make which letter on the user's own keyboard.

use std::collections::HashMap;

/// Of each key: the kernel's number, X11's symbol, and every name for it.
const NAMED: &[(u16, u32, &[&str])] = &[
    (28, 0xff0d, &["enter", "return"]), (1, 0xff1b, &["escape", "esc"]), (15, 0xff09, &["tab"]), (57, 0x20, &["space", "spacebar"]), (14, 0xff08, &["backspace"]), (111, 0xffff, &["delete", "del"]),
    (110, 0xff63, &["insert", "ins"]), (103, 0xff52, &["up", "arrowup", "uparrow"]), (108, 0xff54, &["down", "arrowdown", "downarrow"]), (105, 0xff51, &["left", "arrowleft", "leftarrow"]), (106, 0xff53, &["right", "arrowright", "rightarrow"]),
    (102, 0xff50, &["home"]), (107, 0xff57, &["end"]), (104, 0xff55, &["pageup", "pgup", "prior"]), (109, 0xff56, &["pagedown", "pgdn", "next"]),
    (29, 0xffe3, &["ctrl", "control", "lctrl", "leftctrl"]), (97, 0xffe4, &["rctrl", "rightctrl"]), (56, 0xffe9, &["alt", "lalt", "leftalt"]), (100, 0xfe03, &["altgr", "ralt", "rightalt"]),
    (42, 0xffe1, &["shift", "lshift", "leftshift"]), (54, 0xffe2, &["rshift", "rightshift"]), (125, 0xffeb, &["super", "win", "windows", "meta", "cmd"]), (58, 0xffe5, &["capslock", "caps"]),
    (127, 0xff67, &["menu"]), (99, 0xff61, &["print", "printscreen", "prtsc"]), (119, 0xff13, &["pause"]),
    (59, 0xffbe, &["f1"]), (60, 0xffbf, &["f2"]), (61, 0xffc0, &["f3"]), (62, 0xffc1, &["f4"]), (63, 0xffc2, &["f5"]), (64, 0xffc3, &["f6"]), (65, 0xffc4, &["f7"]), (66, 0xffc5, &["f8"]), (67, 0xffc6, &["f9"]), (68, 0xffc7, &["f10"]),
    (87, 0xffc8, &["f11"]), (88, 0xffc9, &["f12"]),
    (96, 0xff8d, &["kpenter"]), (78, 0xffab, &["kpplus", "kp+"]), (74, 0xffad, &["kpminus", "kp-"]), (55, 0xffaa, &["kpmultiply", "kp*"]), (98, 0xffaf, &["kpdivide", "kp/"]),
    (82, 0xffb0, &["kp0"]), (79, 0xffb1, &["kp1"]), (80, 0xffb2, &["kp2"]), (81, 0xffb3, &["kp3"]), (75, 0xffb4, &["kp4"]), (76, 0xffb5, &["kp5"]), (77, 0xffb6, &["kp6"]), (71, 0xffb7, &["kp7"]), (72, 0xffb8, &["kp8"]), (73, 0xffb9, &["kp9"]),
    (113, 0x1008_ff12, &["mute"]), (114, 0x1008_ff11, &["volumedown"]), (115, 0x1008_ff13, &["volumeup"]), (164, 0x1008_ff14, &["playpause", "play"]),
];

/// The signs of a key that nobody writes as themselves in `ctrl+plus`.
const SIGNS: &[(&str, char)] = &[("plus", '+'), ("minus", '-'), ("comma", ','), ("period", '.'), ("dot", '.'), ("slash", '/'), ("backslash", '\\'), ("semicolon", ';'), ("apostrophe", '\''), ("quote", '\''),
    ("grave", '`'), ("backtick", '`'), ("tilde", '~'), ("equal", '='), ("equals", '='), ("bracketleft", '['), ("bracketright", ']')];

/// Where a letter is on a keyboard with American letters: games go by the place of a key.
const ROWS: [(&str, u16); 4] = [("1234567890-=", 2), ("qwertyuiop[]", 16), ("asdfghjkl;'`", 30), ("\\zxcvbnm,./", 43)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    /// The kernel's number of it; 0: only the layout knows.
    pub code: u16,
    /// X11's symbol.
    pub sym: u32,
    /// The sign it makes, where it makes one.
    pub ch: Option<char>,
}

/// `enter`, `F5`, `w`, `kp0`, `plus`.
pub fn key(name: &str) -> Option<Key> {
    let n = name.trim();
    let mut cs = n.chars();
    if let (Some(c), None) = (cs.next(), cs.next()) {
        return Some(of_char(c));
    }
    let low: String = n.to_lowercase().chars().filter(|c| !matches!(c, '_' | '-' | ' ')).collect();
    let low = low.strip_prefix("key").filter(|r| r.chars().count() == 1).unwrap_or(&low);
    if low.chars().count() == 1 {
        return Some(of_char(low.chars().next()?));
    }
    NAMED.iter().find(|k| k.2.contains(&low)).map(|k| Key { code: k.0, sym: k.1, ch: None }).or_else(|| SIGNS.iter().find(|s| s.0 == low).map(|s| of_char(s.1)))
}

fn of_char(c: char) -> Key {
    let place = c.to_ascii_lowercase();
    let code = ROWS.iter().find_map(|(r, base)| r.chars().position(|x| x == place).map(|i| base + i as u16)).unwrap_or(if c == ' ' { 57 } else { 0 });
    Key { code, sym: sym_of(c), ch: Some(c) }
}

/// The symbol for a letter.
pub fn sym_of(c: char) -> u32 {
    let n = c as u32;
    match c {
        '\n' | '\r' => 0xff0d,
        '\t' => 0xff09,
        _ if (0x20..0x7f).contains(&n) || (0xa0..0x100).contains(&n) => n,
        _ => 0x0100_0000 | n,
    }
}

/// `ctrl+shift+s`, `ctrl++`: its keys, in the order they go down.
pub fn combo(s: &str) -> Result<Vec<Key>, String> {
    let s = s.trim();
    let mut parts: Vec<&str> = Vec::new();
    if s == "+" { parts.push("+") } else if let Some(r) = s.strip_suffix("++") { parts.extend(r.split('+')); parts.push("+") } else { parts.extend(s.split('+')) }
    parts.iter().map(|p| key(p).ok_or_else(|| format!("I don't know the key `{}`", p.trim()))).collect()
}

/// How a letter is made: the key, and what is held with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Made {
    pub code: u16,
    pub shift: bool,
    pub altgr: bool,
}

/// The letters of a keyboard, from what the desktop says of it (a keymap as xkb writes one). `group`: which of its layouts is in use.
pub fn layout(keymap: &str, group: usize) -> HashMap<char, Made> {
    let mut codes: HashMap<&str, u16> = HashMap::new();
    let mut out: HashMap<char, Made> = HashMap::new();
    static CODE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static KEY: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static SYMS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let code = CODE.get_or_init(|| regex::Regex::new(r"(?m)^\s*<([\w+-]+)>\s*=\s*(\d+)\s*;").expect("valid regex"));
    let one = KEY.get_or_init(|| regex::Regex::new(r"(?s)key\s+<([\w+-]+)>\s*\{(.*?)\}\s*;").expect("valid regex"));
    // (`[ a, A ]`, `symbols[Group1]= [ a, A ]`; not the name in `symbols[Group1]`)
    let syms = SYMS.get_or_init(|| regex::Regex::new(r"(?:^|[=,{\s])\[([^\]\[]*)\]").expect("valid regex"));
    for c in code.captures_iter(keymap) {
        if let Ok(n) = c[2].parse::<u16>() {
            codes.insert(c.get(1).map_or("", |m| m.as_str()), n.saturating_sub(8)); // (X counts from 8 on)
        }
    }
    for k in one.captures_iter(keymap) {
        let Some(code) = codes.get(&k[1]).copied().filter(|c| *c > 0 && *c < 249) else { continue };
        // (the keypad has these signs as well: the plain keys are taken)
        if (71..=83).contains(&code) || code == 96 || code == 98 {
            continue;
        }
        let body = k.get(2).map_or("", |m| m.as_str());
        let groups: Vec<&str> = syms.captures_iter(body).filter_map(|c| c.get(1)).map(|m| m.as_str()).filter(|g| !g.starts_with("Set") && !g.contains("Actions")).collect();
        let Some(of) = groups.get(group).or(groups.first()) else { continue };
        for (level, name) in of.split(',').map(str::trim).enumerate().take(4) {
            if let Some(c) = letter(name) {
                let made = Made { code, shift: level % 2 == 1, altgr: level >= 2 };
                let hard = |m: &Made| u8::from(m.shift) + 2 * u8::from(m.altgr);
                if out.get(&c).is_none_or(|had| hard(&made) < hard(had)) {
                    out.insert(c, made);
                }
            }
        }
    }
    out.insert(' ', Made { code: 57, shift: false, altgr: false });
    out.insert('\n', Made { code: 28, shift: false, altgr: false });
    out.insert('\t', Made { code: 15, shift: false, altgr: false });
    out
}

/// What the name of a symbol writes (`ccaron`: č). None: nothing, or a key that waits for the next.
fn letter(name: &str) -> Option<char> {
    let mut cs = name.chars();
    if let (Some(c), None) = (cs.next(), cs.next()) {
        return Some(c);
    }
    if let Some(n) = name.strip_prefix('U').and_then(|h| u32::from_str_radix(h, 16).ok()).filter(|_| name.len() >= 5) {
        return char::from_u32(n);
    }
    if let Some(n) = name.strip_prefix("0x").and_then(|h| u32::from_str_radix(h, 16).ok()) {
        return char::from_u32(n & 0x00ff_ffff).filter(|_| n >> 24 == 1 || n < 0x100);
    }
    const SIGN: &[(&str, char)] = &[("exclam", '!'), ("quotedbl", '"'), ("numbersign", '#'), ("dollar", '$'), ("percent", '%'), ("ampersand", '&'), ("apostrophe", '\''), ("parenleft", '('), ("parenright", ')'),
        ("asterisk", '*'), ("plus", '+'), ("comma", ','), ("minus", '-'), ("period", '.'), ("slash", '/'), ("colon", ':'), ("semicolon", ';'), ("less", '<'), ("equal", '='), ("greater", '>'), ("question", '?'), ("at", '@'),
        ("bracketleft", '['), ("backslash", '\\'), ("bracketright", ']'), ("asciicircum", '^'), ("underscore", '_'), ("grave", '`'), ("braceleft", '{'), ("bar", '|'), ("braceright", '}'), ("asciitilde", '~'),
        ("EuroSign", '€'), ("sterling", '£'), ("yen", '¥'), ("cent", '¢'), ("section", '§'), ("degree", '°'), ("ssharp", 'ß'), ("ae", 'æ'), ("AE", 'Æ'), ("oslash", 'ø'), ("Oslash", 'Ø'), ("aring", 'å'), ("Aring", 'Å'), ("eth", 'ð'), ("ETH", 'Ð'), ("thorn", 'þ'), ("THORN", 'Þ'),
        ("mu", 'µ'), ("questiondown", '¿'), ("exclamdown", '¡'), ("onehalf", '½'), ("onequarter", '¼'), ("multiply", '×'), ("division", '÷'), ("notsign", '¬'), ("brokenbar", '¦'), ("ordfeminine", 'ª'), ("masculine", 'º'), ("guillemotleft", '«'), ("guillemotright", '»'),
        ("dstroke", 'đ'), ("Dstroke", 'Đ'), ("lstroke", 'ł'), ("Lstroke", 'Ł'), ("idotless", 'ı'), ("Iabovedot", 'İ'), ("space", ' ')];
    if let Some(s) = SIGN.iter().find(|s| s.0 == name) {
        return Some(s.1);
    }
    // a letter and what is on it: `ccaron`, `Zcaron`, `eacute`, `odiaeresis`
    let base = name.chars().next().filter(char::is_ascii_alphabetic)?;
    let mark = match &name[1..] {
        "grave" => '\u{300}', "acute" => '\u{301}', "circumflex" => '\u{302}', "tilde" => '\u{303}', "macron" => '\u{304}', "breve" => '\u{306}', "abovedot" => '\u{307}', "diaeresis" => '\u{308}',
        "ring" => '\u{30a}', "doubleacute" => '\u{30b}', "caron" => '\u{30c}', "cedilla" => '\u{327}', "ogonek" => '\u{328}', _ => return None,
    };
    const WHOLE: &str = "àa\u{300}áa\u{301}âa\u{302}ãa\u{303}äa\u{308}ăa\u{306}ąa\u{328}āa\u{304}çc\u{327}ćc\u{301}čc\u{30c}ĉc\u{302}ċc\u{307}ďd\u{30c}èe\u{300}ée\u{301}êe\u{302}ëe\u{308}ěe\u{30c}ęe\u{328}ēe\u{304}ėe\u{307}ğg\u{306}ģg\u{327}ġg\u{307}ìi\u{300}íi\u{301}îi\u{302}ïi\u{308}īi\u{304}įi\u{328}\
        ķk\u{327}ĺl\u{301}ľl\u{30c}ļl\u{327}ñn\u{303}ńn\u{301}ňn\u{30c}ņn\u{327}òo\u{300}óo\u{301}ôo\u{302}õo\u{303}öo\u{308}őo\u{30b}ōo\u{304}ŕr\u{301}řr\u{30c}śs\u{301}šs\u{30c}şs\u{327}ŝs\u{302}ťt\u{30c}ţt\u{327}ùu\u{300}úu\u{301}ûu\u{302}üu\u{308}ůu\u{30a}űu\u{30b}ūu\u{304}ųu\u{328}ýy\u{301}ÿy\u{308}źz\u{301}žz\u{30c}żz\u{307}";
    let all: Vec<char> = WHOLE.chars().collect();
    let c = all.chunks(3).find(|c| c.len() == 3 && c[1] == base.to_ascii_lowercase() && c[2] == mark)?[0];
    if base.is_ascii_uppercase() { c.to_uppercase().next() } else { Some(c) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_go_by_many_names() {
        for (n, code, sym) in [("Enter", 28, 0xff0d), ("page_up", 104, 0xff55), ("ArrowLeft", 105, 0xff51), ("KeyW", 17, 'w' as u32), ("w", 17, 'w' as u32), ("W", 17, 'W' as u32), ("5", 6, '5' as u32), ("F12", 88, 0xffc9), ("/", 53, '/' as u32), ("plus", 0, '+' as u32), ("č", 0, 0x0100_010d)] {
            assert_eq!(key(n).map(|k| (k.code, k.sym)), Some((code, sym)), "{n}");
        }
        assert!(key("banana").is_none() && key("").is_none());
        let n = |s: &str| combo(s).map(|k| k.iter().map(|k| k.code).collect::<Vec<_>>());
        assert_eq!((n("ctrl+shift+s"), n("ctrl + c"), n("w")), (Ok(vec![29, 42, 31]), Ok(vec![29, 46]), Ok(vec![17])));
        assert_eq!(combo("ctrl++").unwrap()[1].ch, Some('+'));
        assert!(n("ctrl+nope").unwrap_err().contains("nope"));
    }

    #[test]
    fn letters_are_found_on_the_users_own_keyboard() {
        let map = "xkb_keycodes \"x\" {\n  <AD06> = 29;\n <AE01> = 10;\n<AC10> = 47;\n <AD01> = 24;\n <KP1> = 87;\n};\nxkb_symbols \"x\" {\n key <AD06> { [ z, Z, leftarrow, yen ] };\n key <AE01> {\n type= \"FOUR\",\n symbols[Group1]= [ 1, exclam, asciitilde, dead_tilde ],\n symbols[Group2]= [ 9, question ]\n };\n\
            key <AC10> { [ ccaron, Ccaron, 0x1000142, U0141 ] };\n key <AD01> { [ q, Q, backslash, Greek_OMEGA ] };\n key <KP1> { [ KP_End, 1 ] };\n};";
        let m = layout(map, 0);
        let of = |c: char| m.get(&c).map(|m| (m.code, m.shift, m.altgr));
        assert_eq!([of('z'), of('Z'), of('!'), of('~'), of('č'), of('Č'), of('\\'), of('ł'), of('Ł'), of('1')],
                   [Some((21, false, false)), Some((21, true, false)), Some((2, true, false)), Some((2, false, true)), Some((39, false, false)), Some((39, true, false)), Some((16, false, true)), Some((39, false, true)), Some((39, true, true)), Some((2, false, false))]);
        assert_eq!(layout(map, 1).get(&'9').map(|m| m.code), Some(2), "the second layout");
        assert_eq!((letter("odiaeresis"), letter("Zcaron"), letter("ssharp"), letter("dead_acute"), letter("NoSymbol"), letter("F1")), (Some('ö'), Some('Ž'), Some('ß'), None, None, None));
        assert!(layout("nonsense", 0).contains_key(&' '));
    }
}
