//! A page's readable text: scripts, navigation and the like dropped in one
//! pass, the article (when there is one) preferred over the whole page,
//! paragraph breaks kept, entities decoded.

use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("valid regex")
}

/// Never read.
const ALWAYS: &[&str] = &["head", "title", "template", "script", "style", "noscript", "svg", "nav", "aside", "select"];
/// A page's furniture where they stand by themselves; inside an article they
/// are its own headline, its date, who wrote it.
const FRAME: &[&str] = &["header", "footer"];
/// A form smaller than this is a search box; a bigger one is the page (some
/// sites put all of it in one).
const FORM: usize = 400;

/// Remove `<script>…</script>`, `<nav>…</nav>` and the like in ONE pass.
/// Each tag's closing positions are found once, so a broken page of
/// thousands of unclosed `<nav>`s costs a scan, not a scan per tag.
pub fn drop_tags(raw: &str) -> String {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    let open = OPEN.get_or_init(|| re(&format!(r"(?i)<(/?)({}|{}|form|article|main|section)\b[^>]*>", ALWAYS.join("|"), FRAME.join("|"))));
    let low = raw.to_ascii_lowercase();
    let mut closes: HashMap<String, Vec<usize>> = HashMap::new();
    let mut out = String::with_capacity(raw.len());
    let (mut pos, mut inside) = (0, 0usize);
    // the end of a form that is kept: what is in it was weighed once
    let mut kept_to = 0;
    for m in open.captures_iter(raw) {
        let whole = m.get(0).unwrap();
        if whole.start() < pos {
            continue; // inside a block already dropped
        }
        let (closing, tag) = (!m[1].is_empty(), m[2].to_ascii_lowercase());
        if matches!(tag.as_str(), "article" | "main" | "section") {
            inside = if closing { inside.saturating_sub(1) } else { inside + 1 };
            continue;
        }
        if closing || inside > 0 && FRAME.contains(&tag.as_str()) {
            continue;
        }
        let list = closes.entry(tag.clone()).or_insert_with(|| {
            let needle = format!("</{tag}");
            low.match_indices(&needle).map(|(i, _)| i).collect()
        });
        let k = list.partition_point(|&i| i < whole.end());
        let end = list.get(k).copied();
        if tag == "form" && end.is_some_and(|e| e == kept_to || strip(cut(&raw[whole.end()..e], 60_000)).chars().count() >= FORM) {
            kept_to = end.unwrap_or(0);
            continue;
        }
        out.push_str(&raw[pos..whole.start()]);
        match end {
            None => pos = whole.end(), // never closed: drop just the tag
            Some(end) => {
                pos = low[end..].find('>').map_or(raw.len(), |c| end + c + 1);
                out.push(' ');
            }
        }
    }
    out.push_str(&raw[pos..]);
    out
}

/// Decode `&amp;`, `&#39;`, `&#x2014;` and the common named entities.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    static ENT: OnceLock<Regex> = OnceLock::new();
    let ent = ENT.get_or_init(|| re(r"&(#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[a-zA-Z][a-zA-Z0-9]{1,31});"));
    ent.replace_all(s, |c: &regex::Captures| {
        let name = &c[1];
        let ch = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        } else if let Some(dec) = name.strip_prefix('#') {
            dec.parse().ok().and_then(char::from_u32)
        } else {
            named(name)
        };
        ch.map_or_else(|| c[0].to_string(), |ch| ch.to_string())
    }).into_owned()
}

fn named(n: &str) -> Option<char> {
    Some(match n {
        "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ',
        "ndash" => '–', "mdash" => '—', "hellip" => '…', "lsquo" => '‘', "rsquo" => '’',
        "ldquo" => '“', "rdquo" => '”', "laquo" => '«', "raquo" => '»', "bull" => '•', "middot" => '·',
        "copy" => '©', "reg" => '®', "trade" => '™', "deg" => '°', "times" => '×', "divide" => '÷',
        "plusmn" => '±', "para" => '¶', "sect" => '§', "euro" => '€', "pound" => '£', "yen" => '¥',
        "cent" => '¢', "larr" => '←', "rarr" => '→', "uarr" => '↑', "darr" => '↓', "le" => '≤',
        "ge" => '≥', "ne" => '≠', "minus" => '−', "shy" => '\u{ad}', "zwj" => '\u{200d}',
        "zwnj" => '\u{200c}', "thinsp" => '\u{2009}', "ensp" => '\u{2002}', "emsp" => '\u{2003}',
        "eacute" => 'é', "egrave" => 'è', "aacute" => 'á', "agrave" => 'à', "ouml" => 'ö',
        "uuml" => 'ü', "auml" => 'ä', "szlig" => 'ß', "ntilde" => 'ñ', "ccedil" => 'ç',
        "MediumSpace" | "emsp13" | "emsp14" | "hairsp" | "numsp" | "puncsp" | "NonBreakingSpace" | "Tab" | "NewLine" => ' ',
        "ZeroWidthSpace" | "NoBreak" | "lrm" | "rlm" | "zwsp" => '\u{200b}',
        "check" | "checkmark" => '✓', "cross" => '✗', "star" | "starf" => '★', "hearts" => '♥', "infin" => '∞', "asymp" => '≈', "micro" => 'µ',
        "frasl" => '⁄', "sup2" => '²', "sup3" => '³', "sbquo" => '‚', "bdquo" => '„', "lsaquo" => '‹', "rsaquo" => '›', "dagger" => '†', "permil" => '‰',
        "prime" => '′', "Prime" => '″', "oline" => '‾', "colon" => ':', "comma" => ',', "period" => '.', "excl" => '!', "quest" => '?', "lpar" => '(',
        "rpar" => ')', "lbrack" | "lsqb" => '[', "rbrack" | "rsqb" => ']', "lbrace" | "lcub" => '{', "rbrace" | "rcub" => '}', "sol" => '/', "bsol" => '\\',
        "lowbar" => '_', "ast" => '*', "num" => '#', "percnt" => '%', "commat" => '@', "dollar" => '$', "equals" => '=', "plus" => '+', "grave" => '`',
        "verbar" | "vert" => '|', "semi" => ';', "Hat" => '^', "tilde" => '˜', "circ" => 'ˆ', "not" => '¬', "curren" => '¤', "ordm" => 'º', "ordf" => 'ª',
        "ecirc" => 'ê', "acirc" => 'â', "icirc" => 'î', "ocirc" => 'ô', "ucirc" => 'û', "euml" => 'ë', "iuml" => 'ï', "iacute" => 'í', "oacute" => 'ó',
        "uacute" => 'ú', "ograve" => 'ò', "igrave" => 'ì', "ugrave" => 'ù', "atilde" => 'ã', "otilde" => 'õ', "aring" => 'å', "aelig" => 'æ', "oslash" => 'ø',
        "oelig" => 'œ', "yacute" => 'ý', "eth" => 'ð', "thorn" => 'þ', "scaron" => 'š', "Scaron" => 'Š', "ccaron" => 'č', "Ccaron" => 'Č', "cacute" => 'ć',
        "Cacute" => 'Ć', "zcaron" => 'ž', "Zcaron" => 'Ž', "dstrok" => 'đ', "Dstrok" => 'Đ', "lstrok" => 'ł', "Lstrok" => 'Ł', "eogon" => 'ę', "aogon" => 'ą',
        "sacute" => 'ś', "zacute" => 'ź', "zdot" => 'ż', "nacute" => 'ń', "ecaron" => 'ě', "rcaron" => 'ř', "uring" => 'ů', "odblac" => 'ő', "udblac" => 'ű',
        "Eacute" => 'É', "Egrave" => 'È', "Aacute" => 'Á', "Agrave" => 'À', "Ouml" => 'Ö', "Uuml" => 'Ü', "Auml" => 'Ä', "Ntilde" => 'Ñ', "Ccedil" => 'Ç',
        "Aring" => 'Å', "AElig" => 'Æ', "Oslash" => 'Ø', "Oacute" => 'Ó', "Uacute" => 'Ú', "Iacute" => 'Í',
        "alpha" => 'α', "beta" => 'β', "gamma" => 'γ', "delta" => 'δ', "Delta" => 'Δ', "epsilon" => 'ε', "theta" => 'θ', "lambda" => 'λ', "mu" => 'μ',
        "pi" => 'π', "sigma" => 'σ', "Sigma" => 'Σ', "tau" => 'τ', "phi" => 'φ', "omega" => 'ω', "Omega" => 'Ω', "sum" => '∑', "radic" => '√', "part" => '∂',
        "int" => '∫', "isin" => '∈', "cap" => '∩', "cup" => '∪', "sub" => '⊂', "sup" => '⊃', "and" => '∧', "or" => '∨', "forall" => '∀', "exist" => '∃',
        "harr" => '↔', "rArr" => '⇒', "lArr" => '⇐', "hArr" => '⇔', "equiv" => '≡', "loz" => '◊', "nabla" => '∇', "prod" => '∏', "prop" => '∝',
        "iexcl" => '¡', "iquest" => '¿', "frac12" => '½', "frac14" => '¼', "frac34" => '¾',
        _ => return None,
    })
}

/// Tags out, entities decoded, trimmed.
pub fn strip(s: &str) -> String {
    static TAG: OnceLock<Regex> = OnceLock::new();
    unescape(&TAG.get_or_init(|| re(r"<[^>]+>")).replace_all(s, "")).trim().to_string()
}

/// The longest `<article>` or `<main>` that holds real text, else the page.
/// A page of teaser cards uses `<article>` for every card; the first card
/// is not the page.
fn main_part(raw: &str) -> &str {
    static ART: OnceLock<[Regex; 2]> = OnceLock::new();
    let rx = ART.get_or_init(|| [re(r"(?is)<article\b[^>]*>(.*?)</article>"), re(r"(?is)<main\b[^>]*>(.*?)</main>")]);
    let mut best = "";
    for r in rx {
        for c in r.captures_iter(raw) {
            let inner = c.get(1).unwrap().as_str();
            if inner.len() > best.len() {
                best = inner;
            }
        }
    }
    if !best.is_empty() && strip(best).chars().count() >= 500 { best } else { raw }
}

/// The readable text of a page, at most `limit` characters.
pub fn readable(raw: &str, limit: usize) -> String {
    readable_with(raw, limit).0
}

/// The same, and where in it (counted in characters) the places are that a
/// link can lead to: `…#installation`.
pub fn readable_with(raw: &str, limit: usize) -> (String, Vec<(String, usize)>) {
    static CELL: OnceLock<Regex> = OnceLock::new();
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    static SPACES: OnceLock<Regex> = OnceLock::new();
    static GAPS: OnceLock<Regex> = OnceLock::new();
    let raw = cut(raw, crate::MAX_PAGE_BYTES);
    let raw = drop_tags(raw);
    let body = main_part(&raw);
    static PLACE: OnceLock<Regex> = OnceLock::new();
    static MARK: OnceLock<Regex> = OnceLock::new();
    let mut left = 4000;
    let body = PLACE.get_or_init(|| re(r#"(?is)<(?:h[1-6]|section|dt|dl|a|div|span|li|p|article)\b[^>]*?\s(?:id|name)\s*=\s*["']?([^"'\s>]{1,120})[^>]*>"#)).replace_all(body, |c: &regex::Captures| {
        left -= 1;
        if left < 0 { c[0].to_string() } else { format!("{}\u{e012}{}\u{e013}", &c[0], unescape(&c[1])) }
    });
    let body = body.as_ref();
    // code keeps its layout: put aside while everything else is made one flow
    static PRE: OnceLock<Regex> = OnceLock::new();
    static BESIDE: OnceLock<Regex> = OnceLock::new();
    let mut code: Vec<String> = Vec::new();
    let body = PRE.get_or_init(|| re(r"(?is)<pre\b[^>]*>(.*?)</pre>")).replace_all(body, |c: &regex::Captures| {
        static BR: OnceLock<Regex> = OnceLock::new();
        static TAG: OnceLock<Regex> = OnceLock::new();
        let inner = BR.get_or_init(|| re(r"(?i)<br\s*/?>")).replace_all(&c[1], "\n");
        let inner = unescape(&TAG.get_or_init(|| re(r"<[^>]+>")).replace_all(&inner, ""));
        code.push(inner.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim_matches('\n').to_string());
        format!("\n\u{e010}{}\u{e011}\n", code.len() - 1)
    });
    // (two links side by side are two words, whatever draws the space between them)
    let body = BESIDE.get_or_init(|| re(r"(?i)</(a|button|time|label)><(a|button|time|label|span|div|svg|img)\b")).replace_all(&body, "</$1> <$2");
    let body = CELL.get_or_init(|| re(r"(?i)</t[dh]>")).replace_all(&body, " | ");
    let body = BLOCK.get_or_init(|| re(r"(?is)<br\s*/?>|</(?:p|div|li|h[1-6]|tr|section|article|dt|dd|ul|ol|table|pre|blockquote)>"))
        .replace_all(&body, "\n");
    let text = strip(&body);
    let text = SPACES.get_or_init(|| re(r"[ \t\u{a0}]+")).replace_all(&text, " ");
    let text = GAPS.get_or_init(|| re(r"\n[ \t]*(?:\n[ \t]*)+")).replace_all(&text, "\n\n");
    let text: String = text.lines().map(str::trim).collect::<Vec<_>>().join("\n");
    let mut text = text.trim().to_string();
    if !code.is_empty() {
        static HELD: OnceLock<Regex> = OnceLock::new();
        text = HELD.get_or_init(|| re("\u{e010}([0-9]{1,9})\u{e011}"))
            .replace_all(&text, |c: &regex::Captures| c[1].parse().ok().and_then(|i: usize| code.get(i)).cloned().unwrap_or_default()).into_owned();
    }
    // the places, taken out again
    let (mut out, mut places, mut from, mut at) = (String::with_capacity(text.len()), Vec::new(), 0, 0);
    for c in MARK.get_or_init(|| re("\u{e012}([^\u{e013}\n]*)\u{e013}")).captures_iter(&text) {
        let m = c.get(0).unwrap();
        at += text[from..m.start()].chars().count();
        out.push_str(&text[from..m.start()]);
        places.push((c[1].to_string(), at));
        from = m.end();
    }
    out.push_str(&text[from..]);
    if !places.is_empty() {
        // (a mark that stood alone on its line leaves an empty one)
        let lead = out.chars().take_while(|c| c.is_whitespace()).count();
        places.iter_mut().for_each(|p| p.1 = p.1.saturating_sub(lead));
        out = out.trim().to_string();
    }
    places.retain(|p| p.1 < limit);
    (out.chars().take(limit).collect(), places)
}

/// Where a page leads: its links with words to them (a headline, a chapter, a
/// download), whole addresses, each once. Menus and footers are left out.
pub fn links(raw: &str, base: &str, most: usize) -> Vec<(String, String)> {
    static A: OnceLock<Regex> = OnceLock::new();
    let raw = drop_tags(cut(raw, crate::MAX_PAGE_BYTES));
    let mut out: Vec<(String, String)> = Vec::new();
    for c in A.get_or_init(|| re(r#"(?is)<a\b[^>]*?\bhref\s*=\s*(?:"([^"]*)"|'([^']*)')[^>]*>(.*?)</a>"#)).captures_iter(main_part(&raw)) {
        let href = unescape(c.get(1).or(c.get(2)).map_or("", |m| m.as_str()).trim());
        let words = strip(&c[3]).split_whitespace().collect::<Vec<_>>().join(" ");
        keep_link(&mut out, &words, &href, base, most);
    }
    out
}

/// One more of them, if it leads anywhere and says where.
pub(crate) fn keep_link(out: &mut Vec<(String, String)>, words: &str, href: &str, base: &str, most: usize) {
    let scheme = href.split(['/', '?']).next().unwrap_or("");
    if out.len() >= most || words.chars().count() < 12 || href.is_empty() || href.starts_with('#')
        || scheme.contains(':') && !matches!(scheme.to_ascii_lowercase().as_str(), "http:" | "https:")
    {
        return;
    }
    let url = crate::join(base, href);
    // (a place in a page isn't another page; `#!group/x` and `#/route` are where some sites keep theirs)
    let url = match url.split_once('#') {
        Some((page, place)) if !place.starts_with(['!', '/']) => page.to_string(),
        _ => url,
    };
    if url.trim_end_matches('/') != base.trim_end_matches('/') && url.len() < 400 && !out.iter().any(|(_, u)| *u == url) {
        out.push((cut(words, 160).to_string(), url));
    }
}

/// The page's `<title>`, if it has one.
pub fn title(raw: &str) -> Option<String> {
    static T: OnceLock<Regex> = OnceLock::new();
    T.get_or_init(|| re(r"(?is)<title[^>]*>(.*?)</title>")).captures(cut(raw, 200_000))
        .map(|c| strip(&c[1]).split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|t| !t.is_empty())
}

/// At most `n` bytes, on a character boundary.
pub fn cut(s: &str, n: usize) -> &str {
    if s.len() <= n {
        return s;
    }
    let mut k = n;
    while !s.is_char_boundary(k) {
        k -= 1;
    }
    &s[..k]
}

/// Bytes to text in the page's own charset: the Content-Type header, else a
/// `<meta charset>` near the top, else UTF-8 (windows-1252 when that fails).
pub fn decode(body: &[u8], content_type: &str) -> String {
    // a page's NULs aren't text (and nothing past here could show them)
    let t = decode_raw(body, content_type);
    if t.contains('\0') { t.replace('\0', "") } else { t }
}

fn decode_raw(body: &[u8], content_type: &str) -> String {
    static CS: OnceLock<Regex> = OnceLock::new();
    static META: OnceLock<regex::bytes::Regex> = OnceLock::new();
    let cs = CS.get_or_init(|| re(r#"(?i)charset=["']?([\w.:-]+)"#));
    let mut label = cs.captures(content_type).map(|c| c[1].to_string());
    if label.is_none() {
        let head = &body[..body.len().min(4096)];
        label = META.get_or_init(|| regex::bytes::Regex::new(r#"(?i)<meta[^>]+charset=["']?([\w.:-]+)"#).unwrap())
            .captures(head).map(|c| String::from_utf8_lossy(&c[1]).into_owned());
    }
    if let Some(enc) = label.and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes())) {
        let (text, _, bad) = enc.decode(body);
        if !bad || enc != encoding_rs::UTF_8 {
            return text.into_owned();
        }
    }
    // (a byte gone wrong, or a character cut at the end of what was read, costs that character: a page
    // is in another alphabet only when most of what isn't plain ASCII can't be UTF-8)
    let text = String::from_utf8_lossy(body);
    let (lost, good) = text.chars().filter(|c| !c.is_ascii()).fold((0, 0), |(l, g), c| if c == '\u{fffd}' { (l + 1, g) } else { (l, g + 1) });
    if lost > good {
        return encoding_rs::WINDOWS_1252.decode(body).0.into_owned();
    }
    text.trim_start_matches('\u{feff}').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_and_navigation_go_paragraphs_stay() {
        let page = "<html><head><title>T &amp; U</title><style>p{color:red}</style></head><body>\
            <nav><a href=/>Home</a> <a href=/x>Menu</a></nav>\
            <p>First   paragraph.</p><script>var x = '<p>not text</p>';</script>\
            <p>Second &mdash; with &#39;quotes&#39; and &#x2192;.</p>\
            <table><tr><td>a</td><td>b</td></tr></table><footer>© footer</footer></body></html>";
        let t = readable(page, 10_000);
        assert_eq!(t, "First paragraph.\nSecond — with 'quotes' and →.\na | b |");
        assert_eq!(title(page).as_deref(), Some("T & U"));
    }

    #[test]
    fn the_longest_real_article_wins() {
        let story = "word ".repeat(150);
        let page = format!("<article>teaser one</article><div>sidebar junk</div>\
            <article><p>{story}</p></article><article>teaser two</article>");
        let t = readable(&page, 100_000);
        assert!(t.starts_with("word word"), "{t}");
        assert!(!t.contains("sidebar") && !t.contains("teaser"));
        // a page whose only <article>s are teaser cards: the whole page is read
        let t = readable("<article>card</article><p>the real body</p>", 1000);
        assert!(t.contains("the real body") && t.contains("card"));
    }

    #[test]
    fn an_articles_own_head_and_foot_are_read_and_the_pages_are_not() {
        let card = |t: &str, d: &str| format!("<article><header><h3>{t}</h3></header><p>text</p><footer><time datetime=\"{d}\">{d}</time></footer></article>");
        let t = readable(&format!("<header>The Site <a>Log in</a></header>{}{}<footer>© The Site</footer>", card("One happened", "2026-12-17"), card("Two happened", "2026-12-16")), 1000);
        assert!(t.contains("One happened") && t.contains("2026-12-17") && t.contains("Two happened") && t.contains("2026-12-16"), "{t}");
        assert!(!t.contains("The Site") && !t.contains("Log in"), "{t}");
        // the whole page in one form (an old habit), and a search box
        let t = readable(&format!("<form><input><button>Search</button></form><form id=aspnetForm><p>{}</p></form>", "Opening hours of the office. ".repeat(20)), 9000);
        assert!(t.contains("Opening hours") && !t.contains("Search"), "{t}");
    }

    #[test]
    fn code_keeps_its_layout() {
        let t = readable("<p>Like   this:</p><pre class=x><code><span>def</span> f(x):\n    if x &lt; 2:\n        <span>return</span> 1\n</code></pre><p>Done.</p><a href=/a>One</a><a href=/b>Two</a>", 1000);
        assert_eq!(t, "Like this:\n\ndef f(x):\n    if x < 2:\n        return 1\nDone.\nOne Two");
    }

    #[test]
    fn a_link_into_a_page_finds_its_place() {
        let page = format!("<main><h1 id='top'>Guide</h1><p>{}</p><h2 class=x id=\"install\">Install it</h2><p>Run this.</p><dl><dt id=\"os.path.join\">join</dt></dl></main>", "word ".repeat(200));
        let (t, places) = readable_with(&page, 9000);
        assert!(!t.contains(['\u{e012}', '\u{e013}']) && t.starts_with("Guide"), "{t}");
        let at = |id: &str| places.iter().find(|p| p.0 == id).map(|p| t.chars().skip(p.1).take(10).collect::<String>());
        assert_eq!((at("top").as_deref(), at("install").as_deref(), at("os.path.join").as_deref()), (Some("Guide\nword"), Some("Install it"), Some("join")));
    }

    #[test]
    fn a_page_keeps_where_it_leads() {
        let page = r##"<nav><a href="/menu/entry/one">A long entry of the menu</a></nav><a href="/world/2026/vote?x=1&amp;y=2#top"><h3>Parliament passes
            the budget</h3></a><a href='https://other.org/a'>Another <b>big headline</b></a><a href="/world/2026/vote?x=1&amp;y=2">the same story again</a>
            <a href="#c">Jump to the comments</a><a href="javascript:void(0)">Open the big menu</a><a href="/x">more</a>"##;
        assert_eq!(links(page, "https://news.org/front", 9), [
            ("Parliament passes the budget".to_string(), "https://news.org/world/2026/vote?x=1&y=2".to_string()),
            ("Another big headline".to_string(), "https://other.org/a".to_string())]);
        assert_eq!(links(page, "https://news.org/front", 1).len(), 1);
    }

    #[test]
    fn unclosed_tags_are_cheap_and_dropped() {
        let page = format!("<p>keep</p>{}<p>also kept</p>", "<nav>".repeat(30_000));
        let t0 = std::time::Instant::now();
        let t = readable(&page, 1000);
        assert!(t0.elapsed().as_secs_f64() < 2.0, "took {:?}", t0.elapsed());
        assert_eq!(t, "keep\nalso kept");
    }

    #[test]
    fn charsets() {
        assert_eq!(decode(b"caf\xe9", "text/html; charset=ISO-8859-1"), "café");
        assert_eq!(decode(b"<meta charset=\"windows-1252\">\x93hi\x94", "text/html"), "<meta charset=\"windows-1252\">“hi”");
        assert_eq!(decode("naïve".as_bytes(), ""), "naïve");
        assert_eq!(decode(b"caf\xe9", ""), "café", "not UTF-8: windows-1252");
        // one byte gone wrong (or a character cut in two at the end) costs that character only
        assert_eq!(decode("naïve \u{fffd}é".as_bytes(), "text/html; charset=utf-8"), "naïve \u{fffd}é");
        assert_eq!(decode(b"na\xc3\xafve caf\xc3", "text/html; charset=utf-8"), "naïve caf\u{fffd}");
        assert_eq!(decode(b"na\xc3\xafve \xe2\x80\x9cx\xe2\x80", ""), "naïve “x\u{fffd}");
        assert_eq!(decode("ok".as_bytes(), "text/html; charset=nonsense"), "ok");
    }

    #[test]
    fn entities() {
        assert_eq!(unescape("a &lt;b&gt; &amp;amp; &#8212; &unknown; &#xZZ;"), "a <b> &amp; — &unknown; &#xZZ;");
        assert_eq!(strip("<b>bold</b> &nbsp;x "), "bold  x");
    }
}
