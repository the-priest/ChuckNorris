//! Which language something is written in: by its letters, else by its little
//! words. Enough to read it aloud with the right voice and to notice an
//! answer that isn't in the user's language, and to know nothing rather than
//! guess: a line of names or commands is in none.

use std::collections::HashMap;
use std::sync::LazyLock;

/// (code, name, its little words). A word several share counts for each of
/// them. Croatian, Serbian and Bosnian are one here: who reads one reads the others.
const WORDS: &[(&str, &str, &str)] = &[
    ("en", "English", "the and is are was were you your with this that have has not for from what which would can't don't it's there their been will of they my how why please make it doesn't i'm be to in"),
    ("de", "German", "der die das und ist nicht mit für auf ein eine einen dem den ich sie wir wird sind auch noch oder wenn nach bei zum zur habe hat kann dass mir mich dein deine ihr war aus mach bitte wie \
        warum einem einer du ihn ihm im von vom damit kannst es er wurde nur alle jetzt hier als man weil in"),
    ("fr", "French", "le les des est une pas dans pour avec sur vous nous je il elle sont cette mais ou où qui votre mon être fait c'est j'ai d'une l'on ne plus aux ce ces du de et en un la a été vos nos peut tout que"),
    ("es", "Spanish", "el los las una está con por para pero más como este esta son del al su muy también hay porque qué cómo usted mi hacer tiene lo y es de en un ya la que se no todo tu si ha he"),
    ("it", "Italian", "il gli della delle è sono con per che una non anche più questo questa nel alla dei come hai mio perché ho di ci si un puoi tutto già nella dal sul la le lo i e in al"),
    ("pt", "Portuguese", "os uma não com para mas mais como está são você isso pelo pela dos das ao também meu fazer tem em um foi seu às de que já pode tudo na no o a e do da se"),
    ("nl", "Dutch", "het een van niet met voor zijn dat deze naar maar ook wordt heb je ik mijn wat hoe waarom kan moet bij uit nog zoals er als de op te en is in om nu weer omdat"),
    ("hr", "Croatian", "je se nije sam su za na što kako ali ili kao samo može imam moj moja mi ti si da li koji koja koje biti bio ima iz ovo zašto treba bih nemoj šta gdje u i ga ih sve već bez od do te kad sad jer tvoj opet"),
    ("sl", "Slovenian", "je se ni sem so za na kaj kako ali tudi pa ki ker še že bo v z s po pri lahko tvoj moj da in zakaj vse samo zdaj spet"),
    ("pl", "Polish", "nie się jest na że to jak ale czy dla po tak mam jego oraz przez który która są być mi już tylko dlaczego proszę w z i do od ten ta może wszystko teraz ponieważ"),
    ("cs", "Czech", "je a se na to že s v z do jak ale by pro jsem jsi co nebo když už také jen proč prosím není ho si teď protože tvůj zase"),
    ("sk", "Slovak", "je a sa na to že s v z do ako ale by pre som si čo alebo keď už tiež len prečo prosím nie ho teraz pretože tvoj zase"),
    ("sv", "Swedish", "och är det att som på för en ett av med den inte jag du har kan om till från men vad hur varför min din nu finns igen eftersom"),
    ("da", "Danish", "og er det at som på for en et af med den ikke jeg du har kan om til fra men hvad hvordan hvorfor min din nu der igen fordi"),
    ("no", "Norwegian", "og er det at som på for en et av med den ikke jeg du har kan om til fra men hva hvordan hvorfor min din nå der igjen fordi"),
    ("fi", "Finnish", "on ja ei että se en mutta kun joka tai niin ole olen ovat oli nyt mitä miten miksi voit sinun minun myös kuin koska taas"),
    ("hu", "Hungarian", "a az és hogy nem van egy is de ha mint meg csak már vagy ez azt kell lehet miért hogyan most mert újra"),
    ("ro", "Romanian", "și de la în nu că cu este pe un o să din care mai pentru sunt ai am dar sau cum ce acum nou"),
    ("tr", "Turkish", "ve bir bu için ile de da ne değil var yok çok ama gibi daha nasıl neden mi mı benim senin şimdi sonra olarak çünkü yine"),
    ("ca", "Catalan", "el la els les de que i no en un una amb per és són però com més aquest teu meu perquè ara molt va"),
    ("id", "Indonesian", "yang dan di ini itu dengan untuk dari tidak ada saya anda pada ke atau akan bisa karena juga sudah apa bagaimana lagi sekarang"),
    ("vi", "Vietnamese", "và của là có không được cho một những với này trong bạn tôi để đã các người như thì vì bây giờ lại"),
];
/// Told by their letters.
const LETTERS: &[(&str, &str)] = &[("ru", "Russian"), ("uk", "Ukrainian"), ("bg", "Bulgarian"), ("sr", "Serbian"), ("el", "Greek"), ("ar", "Arabic"), ("fa", "Persian"),
    ("hi", "Hindi"), ("zh", "Chinese"), ("ja", "Japanese"), ("ko", "Korean")];
/// So close that a few words don't tell them apart for sure: the likelier one is taken.
const NEAR: &[&[&str]] = &[&["da", "no", "sv"], &["cs", "sk"], &["hr", "sl", "sr"], &["es", "pt", "ca"]];

fn near(a: &str, b: &str) -> bool {
    a == b || NEAR.iter().any(|n| n.contains(&a) && n.contains(&b))
}

pub fn name(code: &str) -> &'static str {
    WORDS.iter().map(|w| (w.0, w.1)).chain(LETTERS.iter().copied()).find(|(c, _)| *c == code).map_or("another language", |x| x.1)
}

static WHOSE: LazyLock<HashMap<&'static str, Vec<usize>>> = LazyLock::new(|| {
    let mut m: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, (_, _, w)) in WORDS.iter().enumerate() {
        for w in w.split_whitespace() {
            let v = m.entry(w).or_default();
            if !v.contains(&i) { v.push(i) }
        }
    }
    m
});

/// By its letters, when more than half of them are another alphabet's.
fn by_letters(text: &str) -> Option<(&'static str, usize)> {
    let (mut kana, mut han, mut hangul, mut cyr, mut arab, mut greek, mut hindi, mut all) = (0, 0, 0, 0, 0, 0, 0, 0);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        all += 1;
        match c {
            '\u{3040}'..='\u{30ff}' => kana += 1,
            '\u{4e00}'..='\u{9fff}' => han += 1,
            '\u{ac00}'..='\u{d7af}' => hangul += 1,
            '\u{400}'..='\u{4ff}' => cyr += 1,
            '\u{600}'..='\u{6ff}' => arab += 1,
            '\u{370}'..='\u{3ff}' => greek += 1,
            '\u{900}'..='\u{97f}' => hindi += 1,
            _ => {}
        }
    }
    let has = |s: &str| text.contains(|c: char| s.contains(c));
    let (code, n) = if kana * 8 > kana + han && kana > 0 { ("ja", kana + han) } else {
        *[(if has("ћђљњџјЋЂЉЊЏЈ") { "sr" } else if has("іїєґІЇЄҐ") { "uk" } else if has("ъ") && !has("ыэё") { "bg" } else { "ru" }, cyr),
          (if has("پچژگکی") { "fa" } else { "ar" }, arab), ("zh", han), ("ko", hangul), ("el", greek), ("hi", hindi)].iter().max_by_key(|x| x.1)?
    };
    (n * 2 > all).then_some((code, n))
}

/// The language of a text (its code) and how much says so. None: it can't be told.
pub fn of(text: &str) -> Option<(&'static str, usize)> {
    if let Some(l) = by_letters(text) {
        return Some(l);
    }
    let mut n = [0usize; WORDS.len()];
    // (what stands in code or in quotation marks may be another's words)
    let mut quoted = false;
    for w in text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’' | '`' | '"' | '“' | '”' | '„'))).filter(|w| !w.is_empty()) {
        let marks = w.chars().filter(|c| matches!(c, '`' | '"' | '“' | '”' | '„')).count();
        if marks == 0 && !quoted {
            for i in WHOSE.get(w.to_lowercase().replace('’', "'").as_str()).into_iter().flatten() {
                n[*i] += 1;
            }
        }
        quoted ^= marks % 2 == 1;
    }
    // (the first of the best)
    let best = (0..n.len()).rev().max_by_key(|i| n[*i])?;
    let next = (0..n.len()).filter(|i| !near(WORDS[*i].0, WORDS[best].0)).map(|i| n[i]).max().unwrap_or(0);
    (n[best] >= 2 && n[best] * 2 >= next * 3).then_some((WORDS[best].0, n[best]))
}

/// The user wrote in one language and hears back in another, though nobody
/// asked for it: (theirs, the answer's), by name.
pub fn another(ask: &str, answer: &str) -> Option<(&'static str, &'static str)> {
    static NAMED: LazyLock<fancy_regex::Regex> = LazyLock::new(|| fancy_regex::Regex::new(concat!(r"(?i)\b(?:in (?:\w+ )?(?:english|german|french|spanish|italian|portuguese|dutch|croatian|serbian|bosnian|polish|russian|chinese|japanese|korean|arabic|greek|turkish|hindi)",
        r"|(?:auf|ins|in) (?:englisch|deutsch|franz\w+|spanisch|italienisch|kroatisch|serbisch)|na (?:engleskom|hrvatskom|njema\w+|srpskom|engleski|hrvatski)|en (?:anglais|fran\w+|ingl[eé]s|espa\w+|allemand)",
        r"|translat\w+|übersetz\w*|prevedi\w*|tradu\w+|language|sprache|jezik\w*)\b")).expect("valid regex"));
    if NAMED.is_match(ask).unwrap_or(false) {
        return None;
    }
    let (a, _) = of(ask)?;
    let (b, n) = of(answer)?;
    (!near(a, b) && n >= 5).then(|| (name(a), name(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_little_words_tell() {
        for (l, t) in [("en", "why is my pc so slow, can you fix it please"), ("de", "warum ist mein Rechner so langsam, kannst du das bitte reparieren"),
            ("hr", "zašto je moj laptop tako spor, možeš li to popraviti da radi kao prije"), ("fr", "pourquoi mon ordinateur est si lent, je ne peux pas travailler avec"),
            ("es", "por qué está tan lento el ordenador, no puedo trabajar con esto"), ("it", "perché il mio computer è lento, non riesco a lavorare con questo"),
            ("pt", "o computador está lento e não consigo trabalhar com isso, você pode ver"), ("nl", "waarom is het zo traag, ik kan niet met deze computer werken"),
            ("pl", "dlaczego mój komputer jest taki wolny, nie mogę na nim pracować"), ("ru", "почему компьютер такой медленный"), ("ja", "パソコンが遅いのはなぜですか"), ("zh", "为什么我的电脑这么慢"),
            ("uk", "чому мій комп'ютер такий повільний, він не працює"), ("sr", "зашто је мој рачунар тако спор"), ("cs", "proč je můj počítač tak pomalý, nemůžu s ním pracovat, co je to"),
            ("sv", "varför är min dator så långsam, det är inte bra att jag inte kan jobba"), ("da", "Din computer er langsom, fordi disken næsten er fuld. Nu er der plads igen, og det er godt."),
            ("no", "Datamaskinen din er treg fordi disken nesten er full. Nå er det plass igjen, og det er bra."), ("fi", "miksi tietokone on niin hidas, se ei toimi"), ("tr", "bilgisayarım neden bu kadar yavaş, bir şey var mı"),
            ("hu", "miért olyan lassú a gépem, nem lehet vele dolgozni, és ez nem jó"), ("ro", "de ce este calculatorul atât de lent, nu pot lucra cu el"), ("ko", "내 컴퓨터가 왜 이렇게 느려요"), ("el", "γιατί είναι αργός ο υπολογιστής μου"),
            ("ar", "لماذا حاسوبي بطيء"), ("fa", "چرا کامپیوتر من کند است"), ("hi", "मेरा कंप्यूटर इतना धीमा क्यों है"), ("sl", "zakaj je moj računalnik tako počasen, kaj lahko naredim, ker ne dela"),
            ("vi", "tại sao máy tính của tôi chậm và không được nhanh như trước"), ("id", "kenapa komputer saya lambat dan tidak bisa untuk kerja")] {
            assert_eq!(of(t).map(|x| x.0), Some(l), "{t}");
        }
        for t in ["", "ls -la /tmp", "Berlin Hamburg München", "report.py sales.csv", "ok", "Done."] {
            assert_eq!(of(t), None, "{t}");
        }
    }

    #[test]
    fn an_answer_in_another_language_is_noticed() {
        let ask = "write a letter to my landlord, the heating is broken since monday and he doesnt answer the phone. im in germany";
        let de = "Der Brief liegt als `Mängelanzeige.docx` bereit. Schick ihn am besten per Einschreiben, damit du nachweisen kannst, dass er angekommen ist.";
        assert_eq!(another(ask, de), Some(("English", "German")));
        assert_eq!(another(ask, "The letter is ready. It says \"seit Montag ist die Heizung in der Wohnung ausgefallen und ich konnte Sie nicht erreichen\", and gives them five days."), None);
        assert_eq!(another("translate this to german: the heating is broken", de), None);
        assert_eq!(another("write it in German please, for my landlord", de), None);
        assert_eq!((another("fix", de), another("mach das bitte für mich, es ist nicht gut", de)), (None, None));
        assert_eq!(another("zašto je moj laptop tako spor, možeš li to popraviti", "Tvoj računalnik je počasen, ker je disk skoraj poln, zdaj je spet prostor in dela."), None, "neighbours aren't told apart for sure");
    }
}
