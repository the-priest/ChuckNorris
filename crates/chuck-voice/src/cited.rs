//! Where something is from is for the eye. Nobody who reads a page aloud says "bracket, B B C, bracket", a footnote's
//! number, or the list of links at the end. [`uncited`] takes away what only says so, however it is written; a name or a
//! link that is part of the sentence ("Reuters reports that …") stays.

use crate::clean::{re, sub, sub_with};
use fancy_regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

macro_rules! rx {
    ($p:expr) => {{
        static R: LazyLock<Regex> = LazyLock::new(|| re($p));
        &*R
    }};
}

/// Who news comes from (without "The", "News", "Online" and the ending of an address).
const NAMES: &str = "bbc|bbc world|bbc world service|bbc sport|reuters|ap|associated press|afp|agence france-presse|cnn|cnbc|cbs|nbc|abc|fox|fox business|sky|sky sports|yahoo|yahoo finance|google|msn|msnbc|npr|pbs|pbs newshour|usa today|\
    guardian|new york times|nyt|ny times|new york post|new yorker|washington post|wapo|wall street journal|wsj|los angeles times|la times|chicago tribune|boston globe|bloomberg|bloomberg law|al jazeera|al arabiya|dw|deutsche welle|\
    politico|politico europe|axios|euronews|euractiv|france 24|france24|rfi|financial times|ft|economist|the times|sunday times|times of israel|times of india|telegraph|daily telegraph|daily mail|mail online|independent|evening standard|metro|mirror|\
    daily beast|huffpost|buzzfeed|vox|vice|slate|salon|atlantic|time|time magazine|newsweek|forbes|fortune|business insider|insider|marketwatch|barron's|investopedia|seeking alpha|motley fool|morningstar|benzinga|\
    coindesk|cointelegraph|decrypt|the block|coinmarketcap|coingecko|trading economics|investing|tradingview|\
    verge|wired|ars technica|techcrunch|engadget|gizmodo|cnet|zdnet|zdnet.com|the register|register|tom's hardware|tom's guide|anandtech|pcmag|pc gamer|pcworld|ign|gamespot|eurogamer|polygon|kotaku|rock paper shotgun|steam|protondb|\
    9to5mac|9to5google|9to5linux|macrumors|android authority|android police|xda|xda developers|bleepingcomputer|bleeping computer|the hacker news|krebs on security|dark reading|securityweek|the record|\
    hacker news|lobsters|slashdot|reddit|stack overflow|stackoverflow|server fault|super user|ask ubuntu|stack exchange|quora|medium|substack|github|gitlab|codeberg|wikipedia|wikimedia|wiktionary|britannica|archwiki|arch wiki|debian wiki|\
    phoronix|lwn|omg! ubuntu|omg ubuntu|it's foss|linux today|gamingonlinux|distrowatch|mdn|mdn web docs|w3schools|geeksforgeeks|digitalocean|cloudflare|\
    nature|science|science magazine|science daily|sciencedaily|new scientist|scientific american|live science|space|phys|national geographic|smithsonian|smithsonian magazine|quanta|quanta magazine|lancet|bmj|nejm|jama|pubmed|arxiv|biorxiv|ssrn|jstor|\
    mayo clinic|webmd|healthline|medline|medlineplus|cleveland clinic|nhs|cdc|who|fda|ema|nih|noaa|nws|nasa|esa|usgs|fema|\
    imf|world bank|oecd|ecb|fed|federal reserve|eurostat|un|unicef|unhcr|un news|iea|ipcc|wto|census bureau|bls|statista|our world in data|pew research|pew research center|gallup|yougov|ipsos|\
    associated press news|upi|xinhua|cgtn|global times|south china morning post|scmp|nikkei|nikkei asia|japan times|nhk|nhk world|kyodo|asahi shimbun|mainichi|yonhap|korea herald|korea times|straits times|channel newsasia|cna|bangkok post|\
    the hindu|hindu|hindustan times|ndtv|indian express|mint|dawn|haaretz|jerusalem post|anadolu|anadolu agency|daily sabah|hurriyet|tass|interfax|ria novosti|meduza|moscow times|kyiv independent|kyiv post|ukrinform|ukrainska pravda|\
    allafrica|news24|sydney morning herald|smh|the age|abc australia|sbs|nz herald|rnz|stuff|cbc|ctv|global|globe and mail|toronto star|national post|\
    spiegel|der spiegel|zeit|die zeit|faz|süddeutsche|süddeutsche zeitung|sz|welt|die welt|bild|tagesschau|zdf|zdfheute|ard|ntv|n-tv|focus|stern|taz|tagesspiegel|handelsblatt|heise|golem|t3n|chip|computerbase|wdr|ndr|br24|mdr|swr|\
    orf|der standard|standard|kurier|krone|die presse|srf|nzz|neue zürcher zeitung|20 minuten|blick|tages-anzeiger|\
    le monde|le figaro|libération|les échos|franceinfo|bfmtv|bfm|tf1|l'équipe|mediapart|rtbf|le soir|rts|le temps|\
    el país|el mundo|abc españa|la vanguardia|rtve|marca|infobae|clarín|la nación|el universal|globo|g1|folha|folha de s.paulo|estadão|uol|público|expresso|observador|rtp|\
    corriere|corriere della sera|la repubblica|repubblica|la stampa|ansa|rai|il sole 24 ore|gazzetta dello sport|\
    nos|nu|volkskrant|telegraaf|nrc|trouw|vrt|de standaard|het laatste nieuws|\
    nrk|vg|aftenposten|dagbladet|dagens næringsliv|e24|tv 2|tv2|ntb|svt|dagens nyheter|dn|aftonbladet|expressen|svenska dagbladet|sr|dr|politiken|berlingske|ritzau|yle|helsingin sanomat|hs|rúv|iceland review|err|delfi|lrt|lsm|\
    pap|polsat|tvn24|tvp|onet|gazeta wyborcza|rzeczpospolita|čtk|čt24|novinky|idnes|seznam zprávy|tasr|sme|telex|index|444|hvg|mti|digi24|hotnews|agerpres|bta|dnevnik|\
    hina|hrt|jutarnji|jutarnji list|večernji|večernji list|slobodna dalmacija|24sata|novi list|tportal|net|n1|rtl|nova|rts srbija|b92|blic|politika|tanjug|danas|klix|avaz|rtv slo|delo|24ur|sta|kathimerini|ekathimerini|ert|\
    ec|european commission|european parliament|white house|kremlin|ukmto|centcom|nato|noaa nws|met office|yr|weather|accuweather|weather channel|weather underground|open-meteo|bom|espn|fifa|uefa|formula 1|bleacher report|the athletic|athletic|transfermarkt|imdb|rotten tomatoes|variety|deadline|hollywood reporter|billboard|pitchfork|rolling stone";

/// The titles a list of sources goes by.
const LISTS: &str = concat!(
    r"(?i:sources?|references?|citations?|bibliography|works cited|further reading|more reading|additional reading|learn more|links?|useful links|footnotes|quellen?|quellenangaben?|links? und quellen|fuentes?|referencias|fontes?|referências|fonti|riferimenti|",
    r"izvori?|reference|literatura|poveznice|bronn?en|źródł[ao]|zdroje?|viri|källor|källa|kilder?|lähteet|lähde|források|forrás|surse|sursa|kaynaklar|kaynak|джерела|джерело|источники|источник|извори|πηγές|出典|来源|參考|参考)");

/// "3 hours ago", "today", "Dec 24", "24.12.2026", "18:04 CET", as it stands behind a name.
const WHEN: &str = concat!(
    r"(?i)^(?:(?:updated|published|posted|accessed|retrieved|as of|on|at|stand|pristupljeno)[: ]+)*(?:(?:about |around |over |just |vor |prije |hace |il y a |há |for |pred )*(?:\d+|an?|one|two|three|a few|einer|einem|einigen)\s?(?:s|sec|secs|seconds?|m|min|mins|minutes?|h|hr|hrs|hours?|d|days?|w|wks?|weeks?|months?|mo|years?|y|stunden?|minuten?|tag(?:en)?|sata?|sati|minut[ae]?|dana?|horas?|heures?|jours?|días?|dias?|uur|dagen|timer?|dager|timmar)(?:\s(?:ago|old|earlier|geleden|siden|sedan|atrás))?|",
    r"just now|now|today|yesterday|this (?:morning|week|month|year|afternoon|evening)|last (?:night|week|month|year)|heute|gestern|danas|jučer|hoy|ayer|hier|aujourd'hui|",
    r"(?:(?:mon|tues?|wed(?:nes)?|thu(?:rs)?|fri|sat(?:ur)?|sun)(?:day)?\.?,? ?)?(?:(?:the )?\d{1,2}(?:st|nd|rd|th|\.)?(?: of)? ?)?(?:(?:jan|feb|mar|apr|may|jun|jul|aug|sept?|oct|nov|dec)[a-z]*\.?)?(?: ?\d{1,2}(?:st|nd|rd|th)?)?(?:,? ?(?:19|20)\d\d)?|",
    r"\d{1,2}[./-]\d{1,2}[./-](?:\d{2}|\d{4})\.?|(?:19|20)\d\d-\d\d(?:-\d\d)?|\d{1,2}[:.]\d\d(?: ?[ap]\.?m\.?)?(?: ?(?:uhr|h|utc|gmt|cet|cest|est|edt|et|pst|pdt|pt|bst))?)$");

/// What stands before a name to say that it is one: "source:", "via".
const LEADS: &str = concat!(
    r"(?i)^(?:(sources?|quellen?|fuentes?|izvori?|kilder?|källor|källa|bron(?:nen)?|fonti?|fontes?|zdroj|źródło|источник|image|images|photo|photos|picture|credit|credits|image credit|photo credit|graphic|chart|h/t|hat tip)[ \t]*:|",
    r"(?:as )?(?:reported|published|first reported|quoted|cited)?[ \t]*(?:by|in|on|via)\b|via|from|see|see also|per|according to|says|cf\.?|laut|nach|siehe|prema|read(?: more)?(?: at| on| in)?:?|(?:more|(?:more )?details)(?: at| on| here| in)?:?|(?:data|figures|numbers) (?:from|by):?)[ \t]+");

fn names() -> &'static HashSet<&'static str> {
    static N: LazyLock<HashSet<&'static str>> = LazyLock::new(|| NAMES.split('|').map(str::trim).filter(|n| !n.is_empty()).collect());
    &N
}

/// Is `s` the name of a paper, a station, an agency?
fn is_name(s: &str) -> bool {
    let bare = s.trim().trim_matches(['"', '“', '”', '«', '»', '\'', '.']);
    let bare = bare.strip_prefix("the ").unwrap_or(bare);
    // ("time" and "metro" are words, "Time" is a magazine)
    if !bare.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit()) && !bare.contains('.') && !matches!(bare, "heise" | "heise online" | "golem" | "taz" | "tagesschau") {
        return false;
    }
    let low = bare.to_lowercase();
    let n = names();
    let known = |t: &str| n.contains(t);
    if known(&low) {
        return true;
    }
    let mut t = low.strip_prefix("the ").unwrap_or(&low);
    if known(t) {
        return true;
    }
    for end in [".com", ".co.uk", ".org", ".net", ".de", ".hr", ".no", " news", " online", " (news)", " live", " tv", " world news", " international", " magazine"] {
        t = t.strip_suffix(end).unwrap_or(t);
    }
    known(t)
}

fn is_place_on_the_web(s: &str) -> bool {
    rx!(r"(?i)^(?:https?://\S+|(?:[\w-]+\.)+(?:com|org|net|edu|gov|int|info|io|dev|ai|app|co|me|tv|news|blog|eu|uk|us|ca|au|nz|de|at|ch|fr|es|it|pt|nl|be|no|se|dk|fi|is|ie|pl|cz|sk|hu|ro|bg|gr|hr|si|rs|ba|mk|me|ua|ru|tr|il|in|jp|kr|cn|br|mx|ar)(?:/\S*)?)$").is_match(s).unwrap_or(false)
}

/// A link's place in a text that is taken apart.
const LINK: char = '\u{1}';

/// Markup and signs around a name.
fn bare(s: &str) -> &str {
    s.trim().trim_matches(|c: char| matches!(c, '*' | '_' | '~' | ' ' | '\t' | '\u{FE0F}' | '\u{200D}') || ('\u{1F000}'..='\u{1FAFF}').contains(&c) || ('\u{2600}'..='\u{27BF}').contains(&c) || ('\u{2B00}'..='\u{2BFF}').contains(&c))
}

/// Links in `s`, each as one sign. -> (the text, the words of each)
fn folded(s: &str) -> (String, Vec<String>) {
    let mut words = Vec::new();
    let mut out = String::new();
    let mut last = 0;
    for c in rx!(r"!?\[((?:[^\[\]\n]|\[[^\[\]\n]*\])*)\]\([^()\s]*(?:\([^()\s]*\)[^()\s]*)*(?:\s+\x22[^\x22\n]*\x22)?\)|<?(https?://[^\s<>()\[\]]*[^\s<>()\[\].,;:!?*_])>?").captures_iter(s).flatten() {
        let m = c.get(0).unwrap();
        out.push_str(&s[last..m.start()]);
        out.push(LINK);
        words.push(c.get(1).or(c.get(2)).map_or("", |m| m.as_str()).to_string());
        last = m.end();
    }
    out.push_str(&s[last..]);
    (out, words)
}

/// Does `s` name nothing but where something is from, and when? `sure`: a word before it said that it does.
fn says_where(s: &str, sure: bool) -> bool {
    let s = bare(s).trim_end_matches(['.', ':', ',']);
    if s.is_empty() || s.chars().count() > 300 {
        return false;
    }
    let parts: Vec<&str> = rx!(r"\s*(?:[,;/|·•&+]|\s[—–-]\s|(?<=[\s\x01])(?:and|und|y|i|e|et|og|och|en|oraz)(?=\s))\s*").split(s).flatten().map(bare).filter(|p| !p.is_empty()).collect();
    let (mut from, mut all, mut before) = (0, true, "");
    for p in &parts {
        // (two links with a space between them are two)
        let links = p.chars().all(|c| c == LINK || c.is_whitespace());
        if links || is_name(p) || is_place_on_the_web(p) {
            from += 1;
        } else if rx!(WHEN).is_match(p).unwrap_or(false) {
            // "NRK, 3 hours ago": who says so, though nobody listed it
            from += usize::from(p.ends_with("ago") && rx!(r"^\p{Lu}{2,6}\d?$").is_match(before).unwrap_or(false));
        } else if !(rx!(r"^\p{Lu}{2,6}\d?$").is_match(p).unwrap_or(false) && parts.iter().any(|o| o.ends_with("ago"))) {
            all = false;
        }
        before = p;
    }
    all && (from > 0 || sure) || sure && (from > 0 || parts.iter().all(|p| p.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || matches!(c, '"' | '“'))))
}

/// The same for what may begin with "source:" or "via".
fn is_from(s: &str) -> bool {
    let s = bare(s);
    match rx!(LEADS).captures(s).ok().flatten() {
        Some(c) => {
            let rest = &s[c.get(0).unwrap().end()..];
            // ("via USB" and "from Ana" say something)
            let sure = c.get(1).is_some_and(|m| !rx!(r"(?i)^(?:image|images|picture|chart|graphic)$").is_match(m.as_str()).unwrap_or(false) || rest.chars().next().is_some_and(char::is_uppercase));
            says_where(rest, sure)
        }
        None => says_where(s, false),
    }
}

/// Does the text of a link say no more than that there is one?
fn only_a_way(s: &str) -> bool {
    let s = bare(s).trim_end_matches(['.', '→', '»', '>', ' ', '…']);
    is_name(s) || is_place_on_the_web(s) || is_from(s)
        || rx!(r"(?i)^(?:\d{1,3}|\[?\d{1,3}\]?|link|links?|source|here|read(?: more| on| it| the (?:full |whole |original )?(?:article|story|post|piece|paper|report|text|thread)).*|(?:the )?(?:full|original|whole) (?:article|story|post|text|report)|more(?: info| details| here)?|article|details|continue reading.*|view (?:source|article|more)|weiterlesen|mehr|quelle|hier|izvor|više|opširnije|ovdje|leer más|lire la suite|en savoir plus|lees meer|les mer)$").is_match(s).unwrap_or(false)
}

/// The line without its mark: a heading, an item, a quote.
fn unmarked(l: &str) -> &str {
    let m = rx!(r"^[ \t]*(?:>+[ \t]*)*(?:#{1,6}[ \t]+|(?:[-*+•]|\d{1,3}[.)])[ \t]+)?").find(l).ok().flatten().map_or(0, |m| m.end());
    bare(&l[m..])
}

/// A title with nothing after it but its colon: "**Sources used:**", "### 📚 Sources & further reading".
fn is_title(l: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^(?:(?i:my|the|all|main|key|primary|useful|related) )?{l}(?:[ \t]*(?:&|,|and|und|i|y|et|/)[ \t]*(?:{l}|(?i:notes|credits|data|dates|method)))*(?:[ \t]+(?i:used|consulted|checked|cited|i used|and links|for this|verwendet))?[ \t]*(?:\([^()]*\))?[*_ \t]*:?[*_ \t]*:?#*$", l = LISTS)));
    let l = unmarked(l).trim_end_matches('#').trim();
    R.is_match(l).unwrap_or(false)
}

/// "Sources: Reuters, AP": the title and all of it on one line.
fn is_listed(l: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^(?:{LISTS}(?:[ \t]+(?i:used|consulted|checked|and further reading|& further reading))?|(?i:(?:image|photo)(?: credits?)?|credits?|read more|more (?:here|info|details)|full (?:story|article)|(?:\w+ )?data|via))[*_]{{0,3}}[ \t]*[:：][*_]{{0,3}}[ \t]*(.+)$")));
    let l = unmarked(l);
    let Some(c) = R.captures(l).ok().flatten() else { return false };
    let label = l[..c.get(1).unwrap().start()].to_lowercase();
    let rest = &c[1];
    // several of them, or a link among it; "Source: a loose cable" is what was found
    if rest.contains(LINK) && !rx!(r"\w+\s+\w+\s+\w+\s+\w+\s+\w+\s+\w+\s+\w+").is_match(&rest.replace(LINK, " ")).unwrap_or(false) {
        return true;
    }
    if label.contains("data") {
        return says_where(rest, false);
    }
    says_where(rest, true) || !label.starts_with("source:") && !label.starts_with("link") && rx!(r"^\p{Lu}[^.!?]*\.?$").is_match(rest).unwrap_or(false) && rest.split_whitespace().count() < 14
}

/// One line of the list under such a title.
fn is_entry(l: &str, first: bool) -> bool {
    let marked = rx!(r"^[ \t]*(?:>+[ \t]*)*(?:[-*+•]|\d{1,3}[.)]|\[\^?[\w-]+\]:?|\[\d+\])[ \t]*\S").is_match(l).unwrap_or(false);
    marked || l.contains(LINK) && unmarked(l).chars().count() < 200 || first && says_where(unmarked(l), true)
}

/// Marks that point at a source: [1], [^note], 【4†x】, [citation:2], ¹.
fn unmarked_words(s: &str) -> String {
    let mut s = sub(rx!(r"[ \t]*【[^】\n]{0,80}】|[ \t]*〔[^〕\n]{0,40}〕|[ \t]*cite(?:turn\d+\w+\d+)+|[\u{E200}-\u{E2FF}]+"), s, "");
    s = sub(rx!(r"(?i)[ \t]*\[(?:citation|cite|web|source|ref|reference|search|result|doc|news|note|quelle)[ _:-]*\d[\w:.,; -]{0,30}\](?:\([^)\n]*\))?"), &s, "");
    s = sub(rx!(r"[ \t]*\[\[\^?\d{1,3}\]\]\([^)\n]*\)"), &s, "");
    // [1], [1, 2], [^1], [1](https://…)
    s = sub(rx!(r"(?i)\b(step|option|item|number|line|row|page|point|rule|pick|choose|select|enter|type|press|key|answer) \[(\d{1,3})\](?!\()"), &s, "$1 $2");
    s = sub(rx!(r"(?<!\b[a-z])(?:(?<=\S)[ \t]?|(?<=\s))\[\^?\d{1,3}(?:[ \t]*[,–-][ \t]*\^?\d{1,3})*\](?:\([^)\n]*\))?(?!:)"), &s, "");
    s = sub(rx!(r"(?<=\S)[ \t]?\[\^[\w-]{1,40}\](?!:)"), &s, "");
    sub(rx!(r"(?<=\p{L}\p{L}\p{L}|[.,;!?”)]|\d\d\d)[¹⁴-⁹⁰][⁰¹²³⁴-⁹]*|(?<=\p{L}\p{L}\p{L}|[.,;!?”)])[²³]"), &s, "")
}

/// "the World Health Organization (WHO)": the letters of the name before it.
fn is_short_for(short: &str, before: &str) -> bool {
    let n = short.chars().count();
    let first: String = before.split_whitespace().rev().filter_map(|w| w.trim_start_matches(['*', '_', '"', '“']).chars().next().filter(|c| c.is_uppercase())).take(n).collect();
    short.chars().all(char::is_uppercase) && n > 1 && first.chars().rev().eq(short.chars())
}

/// What is in brackets, when it only says where something is from.
fn unbracketed(s: &str) -> String {
    let s = sub_with(rx!(r"[ \t]*[*_]{0,2}(?:\(([^()\n]{1,300})\)|\[([^\[\]\n]{1,200})\](?![(:]))[*_]{0,2}"), s, |c| {
        let whole = &c[0];
        let inside = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        let studies = rx!(r"^(?:see |e\.g\.,? |cf\. )?\p{Lu}[\p{L}'’-]+(?:(?:,? (?:&|and) \p{Lu}[\p{L}'’-]+)+| et al\.?),? \(?(?:19|20)\d\d[a-z]?\)?(?:, (?:pp?\. ?)?[\d–-]+)?(?:; .*)?$|^\p{Lu}[\p{L}'’-]+,? (?:19|20)\d\d[a-z]?; .*(?:19|20)\d\d[a-z]?$");
        if is_from(inside) && !is_short_for(inside, &s[..c.get(0).unwrap().start()]) || studies.is_match(inside).unwrap_or(false) || c.get(2).is_some() && rx!(r"^\p{Lu}\p{Ll}[\p{L}'’-]+,? (?:19|20)\d\d[a-z]?$").is_match(inside).unwrap_or(false) {
            return String::new();
        }
        // (as of May 2026, per Reuters)
        if let Some(m) = rx!(r"(?i)[,;][ \t]*(?:sources?:|per|via|according to|from|see)[ \t]+[^,;]+$").find(inside).ok().flatten() {
            if is_from(m.as_str().trim_start_matches([',', ';', ' ', '\t'])) {
                return whole.replacen(m.as_str(), "", 1);
            }
        }
        whole.to_string()
    });
    sub(rx!(r"[ \t]*\([\s,;]*\)"), &s, "")
}

/// What a line ends with, when it only says where it is from: " — Reuters", "| NRK | 3h ago", "Source: AP".
fn unsigned(line: &str, words: &[String]) -> String {
    let mut s = line.trim_end().to_string();
    loop {
        // the last stretch, after a sentence's end or a sign that parts
        let cut = rx!(r"(?<=[.!?…”\x22*_)\x01])[ \t]+(?=[^\s])|[ \t]+[—–|·•-]{1,2}[ \t]+|[ \t]*→[ \t]*").find_iter(&s).flatten().filter(|m| m.start() > 0).map(|m| (m.start(), m.end())).collect::<Vec<_>>();
        let found = cut.iter().find(|(from, to)| {
            let (head, tail, sign) = (&s[..*from], s[*to..].trim_start_matches([' ', '—', '–', '-', '|', '·', '•', '→']).trim(), s[*from..*to].trim());
            if bare(head).is_empty() || tail.is_empty() || !(is_from(tail) || is_listed(tail)) {
                return false;
            }
            // after a full sentence whatever names a place is a source; after a dash a link may be the thing itself
            let sentence = head.trim_end_matches(['*', '_', ' ', '"', '”', ')']).ends_with(['.', '!', '?', '…']);
            let named = tail.replace(LINK, "").chars().any(char::is_alphanumeric);
            let first = head.matches(LINK).count();
            let ways = tail.chars().filter(|c| *c == LINK).enumerate().all(|(i, _)| words.get(first + i).is_some_and(|w| only_a_way(w)));
            sentence && !sign.is_empty() || sentence && (ways || named || tail.matches(LINK).count() > 1 || head.split_whitespace().count() > 3)
                || named || ways || head.split_whitespace().count() > 6
        });
        let Some((from, _)) = found else { return s };
        s.truncate(*from);
    }
}

/// `text` without what only says where it is from.
pub(crate) fn uncited(text: &str) -> String {
    let text = sub(rx!(r"(?i)<sup>[ \t]*(?:\[[^\]<\n]{1,12}\]|<a [^>\n]*>[^<\n]{1,12}</a>)[ \t]*</sup>|(?<=\p{L}\p{L}\p{L}|[.,;!?”)])<sup>[ \t]*\d{1,3}(?:[ \t]*,[ \t]*\d{1,3})*[ \t]*</sup>"), text, "");
    // (what marks a source is taken away where it is a link, too: before the links are folded)
    let text = unmarked_words(&text);
    let mut out: Vec<String> = Vec::new();
    // under a title of sources: its first line is still to come
    let mut listed: Option<bool> = None;
    for raw in text.split('\n') {
        let (line, words) = folded(raw);
        let blank = line.trim().is_empty();
        if let Some(first) = listed {
            if blank {
                continue;
            }
            if is_entry(&line, first) {
                listed = Some(false);
                continue;
            }
            listed = None;
            out.push(String::new());
        }
        // [1]: https://…, [^1]: Some paper
        if rx!(r"^[ \t]*\[\^?[\w-]{1,40}\](?::[ \t]*\S|[ \t]+\S.*(?:\x01|\d{4}))").is_match(&line).unwrap_or(false) && !blank {
            out.push(String::new());
            continue;
        }
        if !blank && is_title(&line) && (line.trim_start().starts_with('#') || line.contains(':') || line.contains("**") || out.last().is_none_or(|l| l.trim().is_empty())) {
            listed = Some(true);
            continue;
        }
        if !blank && is_listed(&line) {
            out.push(String::new());
            continue;
        }
        // a line that is nothing but where it's from, or "Read more"
        let whole = unmarked(&line);
        let alone = whole.chars().filter(|c| *c == LINK).count();
        if !blank && (alone == 0 && says_where(whole, false) && whole.chars().count() < 120 && (rx!(r"[,·|•]|\bago\b").is_match(whole).unwrap_or(false) || line.trim().starts_with(['*', '_', '(', '—', '–']))
            || alone > 0 && whole.chars().all(|c| c == LINK || c.is_whitespace() || matches!(c, ',' | '·' | '|' | '•' | '/' | ';' | '.')) && words.iter().all(|w| only_a_way(w))
            || alone > 0 && whole.chars().any(char::is_alphanumeric) && is_from(whole) && words.iter().all(|w| only_a_way(w)))
        {
            // (what it belongs to ended before it)
            continue;
        }
        let line = unbracketed(&line);
        // the brackets took some links with them: which is which is found again by their number from the end
        let left = line.chars().filter(|c| *c == LINK).count();
        let kept = if left == words.len() { words.clone() } else { still_there(raw, &line, &words) };
        let line = unsigned(&line, &kept);
        let mut n = kept.iter();
        out.push(line.chars().map(|c| if c == LINK { n.next().map(|w| shown(raw, w)).unwrap_or_default() } else { c.to_string() }).collect());
    }
    let s = out.join("\n");
    named(&s)
}

/// The links of `raw` that `line` still has: it is `raw` with some brackets gone.
fn still_there(raw: &str, line: &str, words: &[String]) -> Vec<String> {
    let (all, _) = folded(raw);
    let (a, b): (Vec<char>, Vec<char>) = (all.chars().collect(), line.chars().collect());
    let (mut i, mut k, mut out) = (0, 0, Vec::new());
    // (each letter of the shorter one is found in the longer, in turn; a link only where what follows it does too)
    for (n, c) in b.iter().enumerate() {
        while i < a.len() && (a[i] != *c || *c == LINK && !b[n + 1..].iter().take(4).eq(a[i + 1..].iter().take(b.len().saturating_sub(n + 1).min(4)))) {
            k += usize::from(a[i] == LINK);
            i += 1;
        }
        if i < a.len() && a[i] == LINK {
            out.push(words.get(k).cloned().unwrap_or_default());
            k += 1;
        }
        i += 1;
    }
    out
}

/// A link as it stood: its words, or its address.
fn shown(raw: &str, words: &str) -> String {
    if words.starts_with("http") && raw.contains(words) && !raw.contains(&format!("[{words}]")) { words.to_string() } else { format!("[{words}](x)") }
}

/// "3 people were hurt [AP](https://…).": a paper's name that isn't part of the sentence.
fn named(s: &str) -> String {
    const LEADS_ON: &[&str] = &["by", "from", "to", "on", "in", "at", "via", "the", "see", "and", "or", "with", "of", "per", "check", "read", "visit", "open", "is",
        "are", "was", "a", "an", "try", "use", "like", "as", "for", "than", "told", "called", "said", "says", "according"];
    sub_with(rx!(r"(?m)([\p{L}\d%'’”\x22]+)([,:]?)((?:[ \t]+\[[^\]\n]+\]\([^)\n]*\),?)+)(?=[.!?]?[ \t]*$)"), s, |c| {
        let all = rx!(r"\[([^\]\n]+)\]").captures_iter(&c[3]).flatten().all(|l| is_name(&l[1]) || is_place_on_the_web(&l[1]));
        if !all || !c[2].is_empty() || LEADS_ON.contains(&c[1].to_lowercase().as_str()) { c[0].to_string() } else { c[1].to_string() }
    })
}

#[cfg(test)]
mod tests {
    use crate::clean::{clean, clean_in};

    /// However an AI or a page writes where something is from: nobody hears it.
    #[test]
    fn no_source_is_read_out_however_it_is_written() {
        let mut wrong = Vec::new();
        for tail in ["(Reuters)", "(Reuters, Dec 24, 2026)", "(Reuters/AP)", "(NRK)", "(heise.de)", "(heise online, golem.de)", "(per the Financial Times)", "(according to Reuters)", "(Smith et al., 2021)",
            "(Smith, 2021; Jones & Lee, 2019)", "[Smith 2021]", "([1](https://a.org), [2](https://b.org))", "([source](https://a.org))", "([Reuters, 24 Dec](https://a.org))", "(sources: Reuters, AP)",
            "(see [Reuters](https://r.com))", "[Reuters]", "[Reuters, 24 Dec]", "[1][2][3]", "[citation:1][citation:3]", "[web:1] [web:2]", "【5:0†nyt.com】", "[^note]", "<sup>[2]</sup>",
            "([bank.no](https://bank.no/x))", "*(Source: NRK, 3 hours ago)*", "(ABCD, 3 hours ago)", "— [Nikkei Asia](https://asia.nikkei.com/x), Dec 24", "— *Nikkei Asia, 24 Dec 2026*", "| NRK | 3h ago"] {
            for text in [format!("Prices fell 3% {tail}."), format!("- **Prices fell 3%** {tail}")] {
                if clean(&text) != "Prices fell 3%." {
                    wrong.push(format!("{text}  ->  {}", clean(&text)));
                }
            }
        }
        for tail in ["*(Source: NRK, 3 hours ago)*", "(Source: [NRK](https://nrk.no), 3 hours ago)", "— *Nikkei Asia, 24 Dec 2026*", "*Source: The Verge*", "Source: The Verge.", "_via Hacker News_", "(Image: NASA)",
            "[[1]](https://a.org) [[2]](https://b.org)", "【1†source】", "[Reuters](https://r.com) [AP](https://ap.com)", "([The Guardian](https://g.com), 2h ago)", "– BBC News, 2h ago", "([link](https://a.org))",
            "[Read more](https://r.com)", "→ [Read the full article](https://r.com)", "\n   *Reuters · 2 hours ago*", "\n   Source: [AP](https://ap.com)", "\n\nRead more: [Prices fall](https://r.com), [Rents rise](https://ap.com)",
            "\n\n🔗 [Read the full article](https://r.com)", "\n\n**Sources:** [Reuters](https://r.com) · [AP](https://ap.com)", "\n\n**Sources**: Reuters, AP, BBC.", "\n\n📰 Sources: Reuters | AP | BBC",
            "\n\n### 📚 Sources\n- Reuters — \"Prices fall\" (Dec 24, 2026)\n- AP — \"Rents rise\"", "\n\n### Sources & further reading\n1. Reuters: Prices fall. https://r.com/x\n2. The Verge, \"Something\"",
            "\n\n*Sources: Reuters, AP (24 Dec 2026)*", "\n\n> Source: Reuters", "\n\nLinks:\n- https://a.org\n- https://b.org", "\n\n*Data: World Bank, IMF.*", "\n\n**Sources consulted:**\n• Reuters\n• AP",
            "\n\nReferences\n\n1. Smith, J. (2021). Prices. *Journal of Prices*, 3(2), 1–9. https://doi.org/10.1/x\n2. Jones, A. (2019). Rents.", "\n\n[1]: https://a.org\n[2]: https://b.org \"x\"",
            "[^1]\n\n[^1]: Some paper, 2024."] {
            let text = format!("Prices fell 3%. {tail}");
            if clean(&text) != "Prices fell 3%." {
                wrong.push(format!("{text}  ->  {}", clean(&text)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert_eq!(clean_in("Es ist kalt (Quelle: DWD). Es bleibt so (laut Tagesschau, vor 3 Stunden).\n\nQuellen:\n- [DWD](https://dwd.de)", "de"), "Es ist kalt. Es bleibt so.");
        assert_eq!(clean_in("Cijene su pale (izvor: HRT, prije 2 sata). Najamnine rastu.\n\nIzvori: HRT, Jutarnji list", "hr"), "Cijene su pale. Najamnine rastu.");
        assert_eq!(clean("**Talks resume** ([Reuters](https://r.com), [BBC](https://bbc.com)) — Both sides met.\n\n**[Storm hits](https://r.com)** — Reuters, 2 hours ago\nIt was a bad one."),
            "Talks resume — Both sides met.\n\nStorm hits.\nIt was a bad one.");
    }

    /// What looks a little like a source, and says something.
    #[test]
    fn what_says_something_stays() {
        for (written, want) in [
            ("Install [Firefox](https://firefox.com) or [Brave](https://brave.com).", "Install Firefox or Brave."),
            ("Good guides:\n- [Fixing Wi-Fi on Arch](https://a.org)\n- [How power saving works](https://b.org)", "Good guides:\nFixing Wi-Fi on Arch.\nHow power saving works."),
            ("- **Browser** — [Firefox](https://firefox.com)", "Browser — Firefox."),
            ("Source: a loose cable behind the desk.", "Source: a loose cable behind the desk."),
            ("The cable (USB) is loose, the disk (via USB) is fine, the letter (from Ana) came.", "The cable (USB) is loose, the disk (via USB) is fine, the letter (from Ana) came."),
            ("The concert (Oslo, Dec 24) is sold out, the agreement (Paris, 2015) holds.", "The concert (Oslo, December 24) is sold out, the agreement (Paris, 2015) holds."),
            ("Links to the left. Credit: $50 was added. Data: 3 GB used of 10.", "Links to the left. Credit: 50 dollars was added. Data: 3 gigabytes used of 10."),
            ("Reference: invoice 2231, due in May.\n\nRead more books this year!", "Reference: invoice 2231, due in May.\n\nRead more books this year!"),
            ("I checked three sources: Reuters, AP and the bank's own page. All agree.", "I checked three sources: Reuters, AP and the bank's own page. All agree."),
            ("Sources differ on how many: Reuters says 3, AP says 5.", "Sources differ on how many: Reuters says 3, AP says 5."),
            ("Reuters reports that prices fell, and the BBC agrees.", "Reuters reports that prices fell, and the BBC agrees."),
            ("The World Health Organization (WHO) and Mr. Time (my cat) agree.", "The World Health Organization (WHO) and Mister Time (my cat) agree."),
            ("Pick step [3], then `a[1]` or a[2].", "Pick step 3, then a 1 or a[2]."),
        ] {
            assert_eq!(clean(written), want, "{written:?}");
        }
    }
}
