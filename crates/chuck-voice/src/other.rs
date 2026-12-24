//! What [`crate::clean`] does for English, done for the other languages:
//! dates, abbreviations, times and signs said as they are said there, so that
//! every full stop left is the end of a sentence. The Ukrainian voice learned
//! from letters, not from sounds: for it numbers and Latin letters are written out.

use crate::clean::{re, sub, sub_with};
use fancy_regex::Regex;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// The words a language has for what is left out or written as a sign.
pub(crate) struct Says {
    pub link: &'static str,
    pub command: &'static str,
    pub code: &'static str,
    pub to: &'static str,
    pub and: &'static str,
    pub about: &'static str,
    pub dot: &'static str,
    /// gigabytes, after a number.
    pub giga: &'static str,
}

const EN: Says = Says { link: "the link", command: "the command shown", code: "the code shown", to: "to", and: "and", about: "about", dot: "dot", giga: "gigabytes" };

pub(crate) fn says(lang: &str) -> &'static Says {
    static ALL: LazyLock<HashMap<&'static str, Says>> = LazyLock::new(|| {
        [("de", "der Link", "der gezeigte Befehl", "der gezeigte Code", "bis", "und", "etwa", "Punkt", "Gigabyte"),
         ("fr", "le lien", "la commande affichée", "le code affiché", "à", "et", "environ", "point", "gigaoctets"),
         ("es", "el enlace", "el comando mostrado", "el código mostrado", "a", "y", "unos", "punto", "gigabytes"),
         ("it", "il link", "il comando mostrato", "il codice mostrato", "a", "e", "circa", "punto", "gigabyte"),
         ("pt", "o link", "o comando mostrado", "o código mostrado", "a", "e", "cerca de", "ponto", "gigabytes"),
         ("nl", "de link", "het getoonde commando", "de getoonde code", "tot", "en", "ongeveer", "punt", "gigabyte"),
         ("hr", "poveznica", "prikazana naredba", "prikazani kod", "do", "i", "oko", "točka", "gigabajta"),
         ("sl", "povezava", "prikazani ukaz", "prikazana koda", "do", "in", "približno", "pika", "gigabajtov"),
         ("pl", "link", "pokazane polecenie", "pokazany kod", "do", "i", "około", "kropka", "gigabajtów"),
         ("cs", "odkaz", "uvedený příkaz", "uvedený kód", "až", "a", "asi", "tečka", "gigabajtů"),
         ("sk", "odkaz", "uvedený príkaz", "uvedený kód", "až", "a", "asi", "bodka", "gigabajtov"),
         ("sv", "länken", "kommandot som visas", "koden som visas", "till", "och", "ungefär", "punkt", "gigabyte"),
         ("da", "linket", "den viste kommando", "den viste kode", "til", "og", "cirka", "punktum", "gigabyte"),
         ("no", "lenken", "den viste kommandoen", "den viste koden", "til", "og", "omtrent", "punktum", "gigabyte"),
         ("fi", "linkki", "näytetty komento", "näytetty koodi", "viiva", "ja", "noin", "piste", "gigatavua"),
         ("hu", "a link", "a mutatott parancs", "a mutatott kód", "és", "és", "körülbelül", "pont", "gigabájt"),
         ("ro", "linkul", "comanda afișată", "codul afișat", "până la", "și", "circa", "punct", "gigabaiți"),
         ("tr", "bağlantı", "gösterilen komut", "gösterilen kod", "ile", "ve", "yaklaşık", "nokta", "gigabayt"),
         ("ru", "ссылка", "показанная команда", "показанный код", "до", "и", "около", "точка", "гигабайт"),
         ("uk", "посилання", "показана команда", "показаний код", "до", "і", "близько", "крапка", "гігабайтів"),
         ("ca", "l'enllaç", "l'ordre mostrada", "el codi mostrat", "a", "i", "uns", "punt", "gigabytes"),
         ("el", "ο σύνδεσμος", "η εντολή που φαίνεται", "ο κώδικας που φαίνεται", "έως", "και", "περίπου", "τελεία", "γιγαμπάιτ"),
         ("id", "tautan", "perintah yang ditampilkan", "kode yang ditampilkan", "sampai", "dan", "sekitar", "titik", "gigabita"),
         ("vi", "liên kết", "lệnh được hiển thị", "mã được hiển thị", "đến", "và", "khoảng", "chấm", "gigabyte"),
         ("bg", "връзката", "показаната команда", "показаният код", "до", "и", "около", "точка", "гигабайта"),
         ("ar", "الرابط", "الأمر المعروض", "الشفرة المعروضة", "إلى", "و", "حوالي", "نقطة", "جيجابايت"),
         ("fa", "پیوند", "دستور نشان داده شده", "کد نشان داده شده", "تا", "و", "حدود", "نقطه", "گیگابایت"),
         ("hi", "लिंक", "दिखाया गया कमांड", "दिखाया गया कोड", "से", "और", "लगभग", "डॉट", "गीगाबाइट"),
         ("zh", "链接", "显示的命令", "显示的代码", "到", "和", "大约", "点", "GB")]
            .map(|(l, link, command, code, to, and, about, dot, giga)| (l, Says { link, command, code, to, and, about, dot, giga })).into_iter().collect()
    });
    static NONE: Says = Says { link: "", command: "", code: "", to: "", and: "&", about: "", dot: ".", giga: "GB" };
    if lang == "en" { &EN } else { ALL.get(lang).unwrap_or(&NONE) }
}

/// Written short, said long; a dot in them ends no sentence.
const ABBR: &[(&str, &[(&str, &str)])] = &[
    ("de", &[(r"/\s?m²", " pro Quadratmeter"), (r"(?<=\d)\s?m²", " Quadratmeter"), (r"(?<=\d)\s?km²", " Quadratkilometer"), (r"(?<=\d)\s?m³", " Kubikmeter"), (r"(?<=\d)\s?km/h\b", " Kilometer pro Stunde"),
             (r"(?<=\d)\s?°\s?C\b", " Grad Celsius"), (r"(?<=[\p{L}\d)])²", " hoch zwei"), (r"(?<=[\p{L}\d)])³", " hoch drei"), (r"(?<![^\s(])[-−](?=\d)", "minus "), (r"(?<=\d)\s?[×*]\s?(?=\d)", " mal "),
             (r"(?<=[\w)])\s\+\s(?=[\w(])", " plus "), (r"(?<=[\w)])\s=\s(?=[\w(])", " gleich "), (r"(?<=€|\d)/(?:Mt?\.?|Monat)(?![\w.])", " im Monat"), (r"\bStrg[+-](?=\w)", "Steuerung "),
             (r"\b[zZ]\.\s?[Bb]\.", "zum Beispiel"), (r"\b[dD]\.\s?h\.", "das heißt"), (r"\b[uU]\.\s?[aA]\.", "unter anderem"), (r"\b[iI]\.\s?d\.\s?R\.", "in der Regel"), (r"\busw\.", "und so weiter"),
             (r"\bbzw\.", "beziehungsweise"), (r"\b[cC]a\.", "zirka"), (r"\bNr\.", "Nummer"), (r"\b[eE]vtl\.", "eventuell"), (r"\b[gG]gf\.", "gegebenenfalls"), (r"\binkl\.", "inklusive"), (r"\bzzgl\.", "zuzüglich"),
             (r"\bDr\.", "Doktor"), (r"\bHr\.", "Herr"), (r"\bFr\.(?=\s+\p{Lu})", "Frau"), (r"\bStr\.", "Straße"), (r"(?<=\p{Ll})str\.", "straße"), (r"\bSt\.(?=\s+\p{Lu})", "Sankt"), (r"\bmax\.", "maximal"), (r"\bmin\.(?=\s+\d)", "mindestens"),
             (r"\bMio\.", "Millionen"), (r"\bMrd\.", "Milliarden"), (r"\bAbs\.", "Absatz"), (r"\bvgl\.", "vergleiche"), (r"§§?\s*(?=\d)", "Paragraph ")]),
    ("fr", &[(r"\bM\.(?=\s+\p{Lu})", "Monsieur"), (r"\bMme\b\.?", "Madame"), (r"\bp\.\s?ex\.", "par exemple"), (r"\bc\.-?à-?d\.", "c'est-à-dire"), (r"\betc\.(?=\s+\p{Ll})", "et cetera"), (r"\bn°\s*", "numéro "), (r"\benv\.", "environ")]),
    ("es", &[(r"\bSr\.", "señor"), (r"\bSra\.", "señora"), (r"\bp\.\s?ej\.", "por ejemplo"), (r"\betc\.(?=\s+\p{Ll})", "etcétera"), (r"\bn[.º]\.?º?\s*(?=\d)", "número "), (r"\bDr\.", "doctor"), (r"\bUds?\.", "usted")]),
    ("it", &[(r"\bSig\.ra\b", "signora"), (r"\bSig\.", "signor"), (r"\bes\.(?=\s)", "esempio"), (r"\becc\.(?=\s+\p{Ll})", "eccetera"), (r"\bn\.\s*(?=\d)", "numero "), (r"\bca\.", "circa")]),
    ("pt", &[(r"\bSr\.", "senhor"), (r"\bSra\.", "senhora"), (r"\bp\.\s?ex\.", "por exemplo"), (r"\betc\.(?=\s+\p{Ll})", "et cetera"), (r"\bn\.?º\s*(?=\d)", "número ")]),
    ("nl", &[(r"\bbijv\.", "bijvoorbeeld"), (r"\bd\.w\.z\.", "dat wil zeggen"), (r"\benz\.(?=\s+\p{Ll})", "enzovoort"), (r"\bnr\.", "nummer"), (r"\bca\.", "circa"), (r"\bo\.a\.", "onder andere")]),
    ("hr", &[(r"/\s?m²", " po kvadratnom metru"), (r"(?<=\d)\s?m²", " kvadratnih metara"), (r"(?<=\d)\s?km²", " kvadratnih kilometara"), (r"(?<=\d)\s?m³", " kubičnih metara"), (r"(?<=\d)\s?km/h\b", " kilometara na sat"),
             (r"(?<=\d)\s?°\s?C\b", " stupnjeva Celzija"), (r"(?<=[\p{L}\d)])²", " na kvadrat"), (r"(?<=[\p{L}\d)])³", " na treću"), (r"(?<![^\s(])[-−](?=\d)", "minus "), (r"(?<=\d)\s?[×*]\s?(?=\d)", " puta "),
             (r"(?<=\d)x\b", " puta"), (r"(?<=[\w)])\s\+\s(?=[\w(])", " plus "), (r"(?<=[\w)])\s=\s(?=[\w(])", " jednako "), (r"(?<=€|\d)/(?:mj\b(?:\.(?=\s+\p{Ll}))?|mjesec\b)", " mjesečno"), (r"\b(\d{4})\.?\s?[–-]\s?(\d{4})\b(?:\.(?=\s+\p{Ll}))?", "$1 do $2"), (r"\bCtrl[+-](?=\w)", "kontrol "),
             (r"\bdr\.\s?sc\.", "doktor znanosti"), (r"\bčl\.\s*(?=\d)", "članak "), (r"(?<=\d\. )st\.\s*(?=\d)", "stavak "), (r"\bnpr\.", "na primjer"), (r"\btj\.", "to jest"), (r"\bitd\.(?=\s+\p{Ll})", "i tako dalje"), (r"\bbr\.\s*(?=\d)", "broj "), (r"\bdr\.(?=\s+\p{Lu})", "doktor"), (r"\bg(?:od)?\.(?=\s+\p{Ll})", "godine"), (r"\bsv\.(?=\s+\p{Lu})", "sveti"),
             (r"\bcca\.?", "oko"), (r"\bul\.(?=\s+\p{Lu})", "ulica"), (r"(?<=\d)\s*%", " posto"), (r"(?<=\d)\s*€|(?<=\d)\s*EUR\b", " eura"), (r"(?<=\d)\s*\$", " dolara"), (r"\b[mM]in\b\.?(?<=\d min)", "minuta")]),
    ("pl", &[(r"\bnp\.", "na przykład"), (r"\btzn\.", "to znaczy"), (r"\bitd\.(?=\s+\p{Ll})", "i tak dalej"), (r"\bnr\b\.?\s*(?=\d)", "numer "), (r"\bok\.\s*(?=\d)", "około "), (r"\bul\.", "ulica"), (r"\bdr\b\.?(?=\s+\p{Lu})", "doktor")]),
    ("cs", &[(r"\bnapř\.", "například"), (r"\btj\.", "to jest"), (r"\batd\.(?=\s+\p{Ll})", "a tak dále"), (r"\bč\.\s*(?=\d)", "číslo "), (r"\bcca\.?", "asi")]),
    ("sk", &[(r"\bnapr\.", "napríklad"), (r"\bt\.\s?j\.", "to jest"), (r"\batď\.(?=\s+\p{Ll})", "a tak ďalej"), (r"\bč\.\s*(?=\d)", "číslo ")]),
    ("sv", &[(r"\bt\.\s?ex\.", "till exempel"), (r"\bbl\.\s?a\.", "bland annat"), (r"\bca\.?(?=\s+\d)", "cirka"), (r"\bosv\.(?=\s+\p{Ll})", "och så vidare")]),
    ("da", &[(r"\b[ft]\.\s?eks\.", "for eksempel"), (r"\bbl\.\s?a\.", "blandt andet"), (r"\bca\.", "cirka"), (r"\bosv\.(?=\s+\p{Ll})", "og så videre")]),
    ("no", &[(r"\bf\.\s?eks\.", "for eksempel"), (r"\bbl\.\s?a\.", "blant annet"), (r"\bca\.", "cirka"), (r"\bosv\.(?=\s+\p{Ll})", "og så videre")]),
    ("ru", &[(r"\bт\.\s?е\.", "то есть"), (r"\bи т\.\s?д\.(?=\s+\p{Ll})", "и так далее"), (r"\bнапр\.", "например"), (r"№\s*", "номер "), (r"\bг\.(?=\s+\p{Lu})", "город"), (r"(?<=\d) г\.(?=\s+\p{Ll})", " года")]),
    ("uk", &[(r"\bт\.\s?д\.(?=\s+\p{Ll})", "так далі"), (r"\bнапр\.", "наприклад"), (r"№\s*", "номер "), (r"(?<=\d)\s*%", " відсотків"), (r"(?<=\d)\s*€", " євро"), (r"(?<=\d)\s*₴|(?<=\d)\s*грн\b\.?", " гривень"), (r"(?<=\d)\s*\$", " доларів")]),
    ("tr", &[(r"\bvb\.(?=\s+\p{Ll})", "ve benzeri"), (r"\börn\.", "örneğin")]),
];

fn abbr(lang: &str) -> std::sync::Arc<Vec<(Regex, &'static str)>> {
    type Made = HashMap<String, std::sync::Arc<Vec<(Regex, &'static str)>>>;
    static MADE: LazyLock<Mutex<Made>> = LazyLock::new(Default::default);
    MADE.lock().unwrap_or_else(|e| e.into_inner()).entry(lang.into()).or_insert_with(|| {
        std::sync::Arc::new(ABBR.iter().find(|a| a.0 == lang).map(|a| a.1.iter().map(|(p, r)| (re(p), *r)).collect()).unwrap_or_default())
    }).clone()
}

macro_rules! rx {
    ($p:expr) => {{
        static R: LazyLock<Regex> = LazyLock::new(|| re($p));
        &R
    }};
}

/// The signs and numbers of a text without markup, as `lang` says them.
pub(crate) fn spoken(mut s: String, lang: &str) -> String {
    let w = says(lang);
    for (r, rep) in abbr(lang).iter() {
        s = sub(r, &s, rep);
    }
    // 24.12.2026 has a month's name when it is said, and 450/500 GB are so many of so many
    s = sub_with(rx!(r"(?<![\d.])(\d{1,2})\.\s?(\d{1,2})\.\s?((?:19|20)\d\d)(?!\d|\.\d)(?:\.(?=\s+[\p{Ll},;)]))?"), &s, |c| {
        const DE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
        const HR: [&str; 12] = ["siječnja", "veljače", "ožujka", "travnja", "svibnja", "lipnja", "srpnja", "kolovoza", "rujna", "listopada", "studenoga", "prosinca"];
        match (lang, c[2].parse::<usize>()) {
            ("de", Ok(m @ 1..=12)) => format!("{}. {} {}", c[1].trim_start_matches('0'), DE[m - 1], &c[3]),
            ("hr", Ok(m @ 1..=12)) => format!("{}. {} {}", c[1].trim_start_matches('0'), HR[m - 1], &c[3]),
            _ => c[0].to_string(),
        }
    });
    if let Some(of) = match lang { "de" => Some("von"), "hr" => Some("od"), _ => None } {
        s = sub(rx!(r"(?<![\w/.,])(\d+(?:[.,]\d+)?)/(\d+(?:[.,]\d+)?)(?=\s?(?:[KkMGT]i?B|%))"), &s, &format!("$1 {of} $2"));
    }
    s = sub_with(rx!(r"\b([01]?\d|2[0-3]):([0-5]\d)(?::[0-5]\d)?\b(\s*(?:Uhr|h\b))?"), &s, |c| {
        let bare = |t: &str| t.trim_start_matches('0').chars().next().map_or("0".to_string(), |_| t.trim_start_matches('0').to_string());
        match (lang, &c[2]) {
            ("de", "00") => format!("{} Uhr", bare(&c[1])),
            ("de", m) => format!("{} Uhr {}", bare(&c[1]), bare(m)),
            ("hr", m) => {
                // (jedan sat, dva sata, pet sati; jedna minuta, dvije minute, pet minuta)
                let kind = |n: &str| { let n: u32 = n.parse().unwrap_or(0); match (n % 100, n % 10) { (11..=19, _) => 2, (_, 1) => 0, (_, 2..=4) => 1, _ => 2 } };
                let (h, m) = (bare(&c[1]), bare(m));
                let hours = format!("{h} {}", ["sat", "sata", "sati"][kind(&h)]);
                if m == "0" { hours } else if c.get(3).is_some() { format!("{hours} i {m} {}", ["minuta", "minute", "minuta"][kind(&m)]) } else { format!("{h} i {m}") }
            }
            (_, "00") => bare(&c[1]),
            (_, m) => format!("{} {}", bare(&c[1]), bare(m)),
        }
    });
    s = sub(rx!(r"(?<=\d)[ \t]?[–-][ \t]?(?=\d+(?:[ \t]?(?:%|\p{L}))?(?![\d-]))(?<!\d-\d{2}-)(?<!\d{4}-)"), &s, &format!(" {} ", w.to));
    s = sub(rx!(r"(?<![\w/])~[ \t]?(?=\d)"), &s, &format!("{} ", w.about));
    s = sub(rx!(r"[ \t]+&[ \t]+"), &s, &format!(" {} ", w.and));
    s = sub_with(rx!(r"(?<=\d)\s?([KkMGT])i?B\b"), &s, |c| {
        let kind = c[1].to_uppercase();
        let g = w.giga;
        let first = |a: &str, b: &str| if g.starts_with('G') { a.to_string() } else { b.to_string() };
        let said = match (kind.as_str(), g.contains('г'), g.starts_with(['g', 'G']) && g != "GB") {
            ("G", ..) => g.to_string(),
            ("K", _, true) => first("Kilo", "kilo") + &g[4..],
            ("M", _, true) => first("Mega", "mega") + &g[4..],
            ("T", _, true) => first("Tera", "tera") + &g[4..],
            ("K", true, _) => g.replacen("гига", "кило", 1).replacen("гіга", "кіло", 1),
            ("M", true, _) => g.replacen("гига", "мега", 1).replacen("гіга", "мега", 1),
            ("T", true, _) => g.replacen("гига", "тера", 1).replacen("гіга", "тера", 1),
            _ => format!("{kind} B"),
        };
        format!(" {said}")
    });
    // the 23rd: a dot after a number is no full stop where the sentence goes on
    s = sub(rx!(r"(?<=\d)\.(?=[,;:)])"), &s, "");
    s = match lang {
        "de" => sub_with(rx!(r"\b([12]?\d|3[01]|[1-9])\.\s?(?=Januar|Jänner|Februar|März|April|Mai|Juni|Juli|August|September|Oktober|November|Dezember|Stock|Etage|Jahrhundert|Platz|Mal|Tag|Woche|Klasse|Kapitel|(?:und|oder|bis|im)\b)"), &s,
            |c| c[1].parse().map_or(c[0].to_string(), |n| format!("{} ", german(n)))),
        "hr" => sub_with(rx!(r"\b([12]?\d|3[01]|[1-9])\.\s?(?=\p{Ll})"), &s, |c| c[1].parse().map_or(c[0].to_string(), |n| format!("{} ", croatian(n)))),
        _ => sub(rx!(r"\b(\d{1,4})\.(?=\s+\p{Ll})"), &s, "$1"),
    };
    // a file's name, an address: said, not paused at
    s = sub(rx!(r"(?<=[\p{L}\d_-])\.(?=\p{L}[\p{L}\d_-]|[a-z]\b)(?<!\b\p{Lu}\.)"), &s, &format!(" {} ", w.dot));
    s = sub(rx!(r"(?<=[\p{L}\d]):(?=[\p{L}\d])"), &s, " ");
    s = sub(rx!(r"(?<=\p{L})/(?=\p{L})"), &s, " ");
    if matches!(lang, "hr" | "uk") {
        s = letters(s, lang == "uk");
    }
    // 1.250 and 1 250 are one number
    s = sub_with(rx!(r"(?<![\d.,])\d{1,3}(?:([. \x{a0}\x{202f}])\d{3}(?:\1\d{3})*)(?![\d.]*\d)"), &s, |c| c[0].chars().filter(char::is_ascii_digit).collect());
    if lang == "uk" {
        s = sub_with(rx!(r"\d+(?:[.,]\d+)*"), &s, |c| number(&c[0], &UK));
    }
    s
}

const DE_ONES: [&str; 20] = ["null", "ein", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "elf", "zwölf", "dreizehn", "vierzehn", "fünfzehn", "sechzehn", "siebzehn", "achtzehn", "neunzehn"];

/// Serbian in Latin letters, for the voice that reads those.
pub(crate) fn latin(s: &str) -> String {
    const FROM: &str = "абвгдђежзијклљмнњопрстћуфхцчџш";
    const TO: [&str; 30] = ["a", "b", "v", "g", "d", "đ", "e", "ž", "z", "i", "j", "k", "l", "lj", "m", "n", "nj", "o", "p", "r", "s", "t", "ć", "u", "f", "h", "c", "č", "dž", "š"];
    s.chars().map(|c| {
        let low = c.to_lowercase().next().unwrap_or(c);
        match FROM.chars().position(|f| f == low) {
            Some(i) if low == c => TO[i].to_string(),
            Some(i) => {
                let mut t = TO[i].chars();
                t.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + t.as_str())
            }
            None => c.to_string(),
        }
    }).collect()
}

/// PDF is spelled out (espeak-ng doesn't name Croatian letters); for a voice
/// that knows only Cyrillic letters (`uk`) an English name is written in them.
fn letters(s: String, uk: bool) -> String {
    const NAMES: [[&str; 2]; 26] = [["a", "ей"], ["be", "бі"], ["ce", "сі"], ["de", "ді"], ["e", "і"], ["ef", "еф"], ["ge", "джі"], ["ha", "ейч"], ["i", "ай"], ["jot", "джей"], ["ka", "кей"], ["el", "ел"], ["em", "ем"],
        ["en", "ен"], ["o", "оу"], ["pe", "пі"], ["ku", "кью"], ["er", "ар"], ["es", "ес"], ["te", "ті"], ["u", "ю"], ["ve", "ві"], ["duplo ve", "дабл ю"], ["iks", "екс"], ["ipsilon", "вай"], ["ze", "зет"]];
    let s = sub_with(rx!(r"\b[A-Z]{2,5}\b"), &s, |c| {
        // (NATO is said as a word)
        if !uk && c[0].contains(['A', 'E', 'I', 'O', 'U']) && c[0].len() > 3 { return c[0].to_string() }
        c[0].bytes().map(|b| NAMES[(b - b'A') as usize][uk as usize]).collect::<Vec<_>>().join(" ")
    });
    if !uk {
        return s;
    }
    const TWO: &[(&str, &str)] = &[("chr", "хр"), ("sh", "ш"), ("ch", "ч"), ("ph", "ф"), ("th", "т"), ("ck", "к"), ("oo", "у"), ("ee", "і"), ("ea", "і"), ("qu", "кв")];
    const ONE: [&str; 26] = ["а", "б", "к", "д", "е", "ф", "г", "х", "і", "дж", "к", "л", "м", "н", "о", "п", "к", "р", "с", "т", "у", "в", "в", "кс", "і", "з"];
    sub_with(rx!(r"[A-Za-z]+"), &s, |c| {
        let w = c[0].to_lowercase();
        let (mut out, mut at) = (String::new(), 0);
        while at < w.len() {
            match TWO.iter().find(|t| w[at..].starts_with(t.0)) {
                Some(t) => { out += t.1; at += t.0.len() }
                // (the e at the end is silent: Chrome)
                None if &w[at..] == "e" && at > 2 => at += 1,
                None => { out += ONE[(w.as_bytes()[at] - b'a') as usize]; at += 1 }
            }
        }
        out
    })
}

/// 23 -> dreiundzwanzigsten
fn german(n: usize) -> String {
    match n {
        1 => "ersten".into(),
        3 => "dritten".into(),
        7 => "siebten".into(),
        8 => "achten".into(),
        0..=19 => format!("{}ten", DE_ONES[n.min(19)]),
        _ => format!("{}{}sten", if n.is_multiple_of(10) { String::new() } else { format!("{}und", DE_ONES[n % 10]) }, if n < 30 { "zwanzig" } else { "dreißig" }),
    }
}

/// 23 -> dvadeset trećeg
fn croatian(n: usize) -> String {
    const ONES: [&str; 21] = ["nultog", "prvog", "drugog", "trećeg", "četvrtog", "petog", "šestog", "sedmog", "osmog", "devetog", "desetog", "jedanaestog", "dvanaestog", "trinaestog", "četrnaestog",
        "petnaestog", "šesnaestog", "sedamnaestog", "osamnaestog", "devetnaestog", "dvadesetog"];
    match n {
        0..=20 => ONES[n].into(),
        30 => "tridesetog".into(),
        _ => format!("{} {}", if n < 30 { "dvadeset" } else { "trideset" }, ONES[n % 10]),
    }
}

struct Count {
    ones: [&'static str; 20],
    tens: [&'static str; 8],
    hundreds: [&'static str; 9],
    /// One, two to four, more; is it of the female kind (dvije tisuće)?
    steps: [([&'static str; 3], bool); 3],
    /// one and two of the female kind
    she: [&'static str; 2],
    comma: &'static str,
}

const UK: Count = Count {
    ones: ["нуль", "один", "два", "три", "чотири", "п'ять", "шість", "сім", "вісім", "дев'ять", "десять", "одинадцять", "дванадцять", "тринадцять", "чотирнадцять", "п'ятнадцять", "шістнадцять", "сімнадцять", "вісімнадцять", "дев'ятнадцять"],
    tens: ["двадцять", "тридцять", "сорок", "п'ятдесят", "шістдесят", "сімдесят", "вісімдесят", "дев'яносто"],
    hundreds: ["сто", "двісті", "триста", "чотириста", "п'ятсот", "шістсот", "сімсот", "вісімсот", "дев'ятсот"],
    steps: [(["тисяча", "тисячі", "тисяч"], true), (["мільйон", "мільйони", "мільйонів"], false), (["мільярд", "мільярди", "мільярдів"], false)],
    she: ["одна", "дві"],
    comma: "кома",
};
/// `1234,5` in words.
fn number(s: &str, w: &Count) -> String {
    let one_by_one = |s: &str| s.bytes().map(|b| w.ones[(b - b'0') as usize]).collect::<Vec<_>>().join(" ");
    // an address, a version: 192.168.1.1
    if s.matches(['.', ',']).count() > 1 {
        return s.split(['.', ',']).map(|p| number(p, w)).collect::<Vec<_>>().join(&format!(" {} ", says("uk").dot));
    }
    let (whole, rest) = s.split_once(['.', ',']).unwrap_or((s, ""));
    // a code or a phone number
    if whole.len() > 12 || whole.len() > 1 && whole.starts_with('0') {
        return one_by_one(whole);
    }
    let said = count(whole.parse().unwrap_or(0), w);
    if rest.is_empty() {
        return said;
    }
    format!("{said} {} {}", w.comma, if rest.starts_with('0') || rest.len() > 2 { one_by_one(rest) } else { count(rest.parse().unwrap_or(0), w) })
}

fn count(n: u64, w: &Count) -> String {
    if n == 0 {
        return w.ones[0].into();
    }
    let small = |n: usize, she: bool| {
        let mut v = Vec::new();
        if n >= 100 { v.push(w.hundreds[n / 100 - 1]) }
        let r = n % 100;
        let one = |k: usize| if she && (k == 1 || k == 2) { w.she[k - 1] } else { w.ones[k] };
        if r >= 20 {
            v.push(w.tens[r / 10 - 2]);
            if !r.is_multiple_of(10) { v.push(one(r % 10)) }
        } else if r > 0 {
            v.push(one(r));
        }
        v.join(" ")
    };
    let mut out: Vec<String> = Vec::new();
    for (k, (names, she)) in w.steps.iter().enumerate().rev() {
        let part = (n / 1000u64.pow(k as u32 + 1) % 1000) as usize;
        if part > 0 {
            let form = match (part % 10, part % 100) { (1, r) if r != 11 => 0, (2..=4, r) if !(12..=14).contains(&r) => 1, _ => 2 };
            out.push(if part == 1 && k == 0 { names[0].to_string() } else { format!("{} {}", small(part, *she), names[form]) });
        }
    }
    if !n.is_multiple_of(1000) { out.push(small((n % 1000) as usize, false)) }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clean::{clean_in, pieces};

    #[test]
    fn numbers_in_words() {
        for (n, t) in [("0", "нуль"), ("20", "двадцять"), ("345", "триста сорок п'ять"), ("2026", "дві тисячі двадцять шість"), ("1001", "тисяча один"), ("12000", "дванадцять тисяч"),
            ("3,5", "три кома п'ять"), ("21000", "двадцять одна тисяча"), ("5000000", "п'ять мільйонів"), ("091", "нуль дев'ять один"), ("10.0.0.1", "десять крапка нуль крапка нуль крапка один")] {
            assert_eq!(number(n, &UK), t, "{n}");
        }
        assert_eq!([1, 3, 16, 20, 23, 31].map(german), ["ersten", "dritten", "sechzehnten", "zwanzigsten", "dreiundzwanzigsten", "einunddreißigsten"]);
        assert_eq!([1, 20, 23, 30].map(croatian), ["prvog", "dvadesetog", "dvadeset trećeg", "tridesetog"]);
    }

    #[test]
    fn each_language_says_it_its_own_way() {
        for (l, from, to) in [
            ("de", "Der Brief ist **fertig**, z.B. für den 23. Dezember um 14:30 Uhr. Es kostet ca. 5–6 €.", "Der Brief ist fertig, zum Beispiel für den dreiundzwanzigsten Dezember um 14 Uhr 30. Es kostet zirka 5 bis 6 €."),
            ("de", "Siehe `brief.docx` und [die Seite](https://a.b/c), § 536 BGB. Es sind 20 GB frei", "Siehe brief Punkt docx und die Seite, Paragraph 536 BGB. Es sind 20 Gigabyte frei."),
            ("hr", "Datoteka je iz 23. prosinca 2026., ima 20 GB i košta 1.250,50 €.", "Datoteka je iz dvadeset trećeg prosinca 2026, ima 20 gigabajta i košta 1250,50 eura."),
            ("hr", "Stan ima 65 m² i košta 1.250 €/m². Vani je -5 °C, vjetar 20 km/h.", "Stan ima 65 kvadratnih metara i košta 1250 eura po kvadratnom metru. Vani je minus 5 stupnjeva Celzija, vjetar 20 kilometara na sat."),
            ("hr", "Od 2019.-2021. bilo je tako; 24. 12. 2026. u 14:05 h ili 8:00.", "Od 2019 do 2021 bilo je tako; dvadeset četvrtog prosinca 2026 u 14 sati i 5 minuta ili 8 sati."),
            ("hr", "Disk je pun, 450/500 GB: 9,99 €/mj. Pritisni Ctrl+C.", "Disk je pun, 450 od 500 gigabajta: 9,99 eura mjesečno. Pritisni kontrol C."),
            ("de", "65 m² zu 9 €/m² am 24.12.2026, 450/500 GB, x² = 4.", "65 Quadratmeter zu 9 € pro Quadratmeter am vierundzwanzigsten Dezember 2026, 450 von 500 Gigabyte, x hoch zwei gleich 4."),
            ("fr", "Il a 65 m² ; ouvre C:\\Users\\ana\\notes.txt, <b>vite</b> &amp; bien.", "Il a 65 m²; ouvre notes point txt, vite et bien."),
            ("hr", "Otvori PDF u GIMP-u, USB radi.", "Otvori pe de ef u GIMP-u, u es be radi."),
            ("sr", "Твој лаптоп је спор, диск има 20 GB.", "Tvoj laptop je spor, disk ima 20 gigabajta."),
            ("uk", "Chrome працює, файл PDF готовий на 5%.", "хром працює, файл пі ді еф готовий на п'ять відсотків."),
            ("bg", "Файлът PDF е готов: 1 250 лева, 192.168.1.10", "Файлът PDF е готов: 1250 лева, 192.168.1.10."),
            ("ru", "Файл готов, т.е. свободно 20 GB.", "Файл готов, то есть свободно 20 гигабайт."),
            ("fr", "Voir https://a.b/c pour M. Dupont, p. ex. demain.", "Voir le lien pour Monsieur Dupont, par exemple demain."),
            ("pl", "To jest np. plik nr 5 & inne.", "To jest na przykład plik numer 5 i inne."),
            ("zh", "你的电脑很慢。", "你的电脑很慢。")] {
            assert_eq!(clean_in(from, l), to, "{from}");
        }
        // one sentence, one piece
        assert_eq!(pieces(&clean_in("Er kommt am 3. Mai oder z. B. am 4. Juni. Dann nicht mehr.", "de"), 0).len(), 2);
    }
}
