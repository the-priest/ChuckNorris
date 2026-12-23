//! A page can hold anything: pages torn, nested without end or made to be
//! slow are read soon, and to nothing worse than odd words.
//!
//! `CHUCK_BROKEN=20000` for a long run.

use chuck_web::{dates, html, join, normalize, parse_ddg, parse_feed};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

const BITS: &[&str] = &[
    "<html>", "</html>", "<head>", "<title>A &amp; B</title>", "<title", "<body>", "<p>", "</p>", "<p", ">", "<", "</", "/>", "<div id=\"a\">", "<div id=é>", "</div>", "<h2 id='x'>", "</h2>", "<a href=\"/x?y=1&amp;z\">a link with words</a>",
    "<a href='javascript:alert(1)'>some words here</a>", "<a href=\"", "<a href=\"//b.org/é\">words that go on</a>", "<a>", "</a>", "<nav>", "</nav>", "<form>", "</form>", "<script>if (a < b) {}</script>", "<script>", "</script>", "<style>x{}</style>", "<!--", "-->",
    "<table>", "<tr><td>1</td><td>2</td></tr>", "</table>", "<pre>  code &lt;x&gt;\n\ty</pre>", "<pre>", "</pre>", "<br>", "<br", "<article>", "</article>", "<main>", "</main>", "<li>", "<ul>", "</ul>", "&nbsp;", "&#8212;", "&#xD800;", "&#x110000;", "&#0;", "&bogus;", "&",
    "\u{e010}0\u{e011}", "\u{e010}99999999999\u{e011}", "\u{e012}x\u{e013}", "\u{e012}", "\u{0}", "\u{202e}", "é", "日本", "👍", "\n", "\r\n", "\t", " ", "word ", "longer words, and more of them. ", "2026-12-18", "18 Dec 2026", "Feb 31, 2026", "99.99.9999",
    "<meta charset=\"utf-8\">", "<meta property=\"article:published_time\" content=\"2026-12-18T09:30:00Z\">", "<meta content='", "\"datePublished\": \"2026-13-99\"", "<time datetime=\"0000-00-00\">",
    "<rss><channel>", "<item>", "</item>", "<item><title>T</title><link>https://a.org/1</link><pubDate>Fri, 18 Dec 2026 09:30:00 GMT</pubDate><description>x</description></item>", "<entry>", "</entry>", "<link href=\"https://a.org/2\"/>", "<title>", "</title>", "<link>", "</link>", "<![CDATA[", "]]>",
    "<a class=\"result__a\" href=\"//duckduckgo.com/l/?uddg=https%3A%2F%2Fa.org%2F%C3%A9&amp;rut=1\">", "<a class=\"result__snippet\">", "%", "%4", "%zz", "uddg=",
];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

fn all(page: &str) {
    let (text, places) = html::readable_with(page, 5000);
    assert!(text.chars().count() <= 5000 && places.iter().all(|p| p.1 < 5000));
    for l in html::links(page, "https://a.org/b/c?d", 40) {
        assert!(l.1.starts_with("http"), "{l:?}");
    }
    let _ = (html::title(page), html::strip(page), html::unescape(page), dates::of_page(page), dates::all_in(page), dates::parse(page), normalize(page), join("https://a.org/x/y?z", page));
    for h in parse_feed(page).into_iter().chain(parse_ddg(page, 20)) {
        assert!(h.url.starts_with("http"), "{h:?}");
        if let Some(w) = h.when { let _ = w.told(20_000); }
    }
    for cs in ["", "text/html; charset=utf-8", "text/html; charset=shift_jis", "charset=\"nonsense\""] {
        let _ = html::decode(page.as_bytes(), cs);
    }
}

#[test]
fn any_page_is_read() {
    let many = std::env::var("CHUCK_BROKEN").ok().and_then(|n| n.parse().ok()).unwrap_or(3000u64);
    for seed in 1..=many {
        let mut d = Dice(seed * 6_700_417);
        let mut page = String::new();
        for _ in 0..d.roll(60) + 1 {
            let b = BITS[d.roll(BITS.len())];
            page.push_str(&b.repeat(if d.roll(20) == 0 { d.roll(50) + 1 } else { 1 }));
        }
        let t0 = Instant::now();
        assert!(catch_unwind(AssertUnwindSafe(|| all(&page))).is_ok(), "seed {seed}: {page:?}");
        assert!(t0.elapsed() < Duration::from_secs(5), "seed {seed} took {:?}", t0.elapsed());
        // and as bytes, some of them wrong
        let mut b = page.into_bytes();
        for _ in 0..d.roll(6) { let at = d.roll(b.len()); b[at] = d.roll(256) as u8; }
        let _ = html::decode(&b, "");
    }
}

/// What makes a careless reader slow: thousands of one thing, open or closed.
#[test]
fn a_page_made_to_be_slow_is_not() {
    // (built without optimising, the readers are twenty times slower)
    let part = if cfg!(debug_assertions) { 10 } else { 1 };
    for (what, page) in [
        ("code blocks", "<pre>x = 1</pre>\n<p>some words</p>".repeat(30_000 / part)), ("open tags", "<div id=\"a\">".repeat(100_000 / part)), ("open navs", "<nav>".repeat(200_000 / part)),
        ("open forms", format!("{}</form>", "<form>a ".repeat(60_000 / part))), ("forms", "<form>a</form>".repeat(60_000 / part)), ("open links", "<a href=\"x\">".repeat(80_000 / part)), ("links", "<a href=\"/x\">some words of it</a>".repeat(40_000 / part)),
        ("open articles", "<article>".repeat(100_000 / part)), ("brackets", "<".repeat(1_000_000 / part)), ("ampersands", "&".repeat(1_000_000 / part)), ("open code", "<pre>".repeat(200_000 / part)), ("one line", "word ".repeat(600_000 / part)),
        ("empty lines", "<br>\n ".repeat(300_000 / part)), ("open items", "<item><title>".repeat(60_000 / part)), ("metas", "<meta content=\"".repeat(60_000 / part)), ("places", "<h2 id=\"a\">b</h2>".repeat(60_000 / part)),
    ] {
        let t0 = Instant::now();
        all(&page);
        let took = t0.elapsed();
        assert!(took < Duration::from_secs(12), "{what}: {took:?}");
    }
}
