//! What the user asked for, piece by piece: what is to be done now, what is only to be kept, what is to happen later and
//! when, how they want it, and what they don't want. Read before anything is done, by the AI where the words call for it
//! and by plain code else; and held to by code: what is only to be remembered can't be begun.

use crate::exec::LeadCall;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    /// To be done at once.
    pub now: Vec<String>,
    /// To be answered.
    pub answer: Vec<String>,
    /// To be kept in mind, and no more.
    pub keep: Vec<String>,
    /// (when, what): not before.
    pub later: Vec<(String, String)>,
    pub how: Vec<String>,
    pub not: Vec<String>,
}

/// It begins with asking for something to be remembered (after "ok chuck, can you please …").
static KEEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ix)^\W*
    (?:(?:ok(?:ay)?|hey|hi|hello|yo|so|and|also|now|well|right|alright|chuck|please|pls|just|then|btw|by\ the\ way|listen|look|one\ more\ thing|
        can\ you|could\ you|will\ you|would\ you|i\ want\ you\ to|i\ need\ you\ to|i['’]?d\ like\ you\ to|you\ (?:should|have\ to|need\ to|must)|let['’]?s|oh|no|yes|yeah|man|bro|dude)[\s,.!:]+)*
    (?:remember|memori[sz]e|keep\ (?:it\ |this\ |that\ )?in\ (?:mind|your\ memory|memory)|bear\ in\ mind|(?:make|take)\ (?:a\ )?(?:mental\ )?note|note\ (?:that|down|this|for)|
        (?:don['’]?t|do\ not|never)\ forget|save\ (?:this|that|it)?\ ?(?:in|to)\ (?:your\ )?memory|learn\ that|know\ that|for\ (?:the\ )?(?:future|next\ time|later)|
        from\ now\ on|in\ (?:the\ )?future|next\ time|whenever\ i|every\ time\ i|when(?:ever)?\ i\ (?:ask|say|tell)|
        merk\ dir|vergiss\ nicht|denk\ daran|ab\ (?:jetzt|sofort)|zapamti|upamti|nemoj\ zaboraviti|od\ sad[a]?|recuerda|acu[ée]rdate|no\ olvides|souviens[- ]toi|retiens|n['’]oublie\ pas|ricorda|non\ dimenticare|lembra|zapami[ęe]taj|onthoud|kom\ ih[åa]g)\b").expect("valid regex"));

/// That only sounds like it.
static NO_KEEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bremember (?:when (?:we|you|i|it|they)\b|how (?:we|i|you)\b|the time\b|last time\b|me\b)|\bnote[ -]?(?:taking|book|pad)\b").expect("valid regex"));

/// After that something is asked for that is work of today.
static AND_NOW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:[.!;\n]|\b(?:and|then|but|also)\b|,)\s*(?:(?:and|then|now|also|please|right|after that|first|can you|could you|i want you to|go ahead and)[\s,]+)*(?:right now|now|for now|today|at once|immediately)?[\s,]*(?:build|make|create|write|fix|play|open|start|run|install|remove|delete|find|look|search|check|show|tell|change|update|add|test|finish|continue|go on|download|send|clean|do)\b").expect("valid regex"));
/// … but only then.
static ONLY_WHEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ix)\b(?:(?:when(?:ever)?|once|if|as\ soon\ as|every\ time|each\ time|until|unless|the\ next\ time)\ (?:i|i['’]m|you|we|it|they|the|there)\b|next\ time|from\ now\ on|in\ (?:the\ )?future|later(?:\ on)?|always|only\ (?:when|if)|on\ demand|
    wenn\ ich|sobald|kad\ (?:god|te|ti|ja|pitam|kažem)|cuando|quand|quando)\b").expect("valid regex"));
/// Said at the same time: do it now.
static AT_ONCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:right now|do it now|now (?:do|go|start|play|build|make|fix|open)|and (?:do|start) it (?:now|today)|at once|immediately|first (?:do|build|make|fix|finish))\b").expect("valid regex"));
/// Words that ask for a careful reading: a condition, a limit, an order, something ruled out, or something to be kept.
static CAREFUL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ix)\b(?:remember\w*|memori[sz]e|forget|in\ mind|note\ (?:that|down)|when(?:ever)?\ (?:i|you|it|we|they|the)|if\ (?:i|you|it|we|they|the)|once\ (?:i|you|it|the)|until|unless|before|after|first|then|only|just|
    don['’]?t|do\ not|never|without|instead|except|not\ (?:the|a|to|in|on|with|that|this)|no\ (?:more|need|other)|must(?:n['’]?t)?|exactly|make\ sure|always|from\ now\ on|later|wait|stop|leave|keep|same|but)\b").expect("valid regex"));

/// One that wants reading piece by piece before anything is done.
pub fn careful(said: &str) -> bool {
    // (that is a question to the AI of its own, and some seconds: only where something may be put off, or a long one has
    // many conditions. "Fix that word, and don't touch the rest" is read right without)
    let n = said.split_whitespace().count();
    !said.trim_start().starts_with('/') && n >= 4 && (puts_off(said) || n > 70 && CAREFUL.is_match(said))
}

/// Is something in it for later, or only to be kept? (By words that say so, and not by a mere "from now on", which may change something at once.)
pub fn puts_off(said: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ix)\b(?:remember\w*|memori[sz]\w*|(?:keep|bear)\ (?:it\ |that\ |this\ )?in\ mind|(?:make\ a\ |take\ )?note\ (?:that|of|down)|next\ time|in\ (?:the\ )?future|later|not\ yet|yet|for\ now|wait|until|till|every\ time|as\ soon\ as|
        when(?:ever)?\ (?:i|you|it|we|they|the|he|she|this|that|there|somebody|someone|\w+\ (?:is|has|says|comes|asks))|once\ (?:i|you|it|the|we|they|that)|if\ (?:i|we)\ (?:ask|say|tell|want)|(?:first|before)\ (?:tell|ask|show|let|you)|
        (?:don['’]?t|do\ not|never)\ (?:\w+\ ){0,3}(?:start|begin|write|do|run|build|change)\w*\ (?:it|that|this|anything|something)|only\ (?:collecting|tell|want\ to\ know)|nothing\ to\ \w+|merk\w*|zapamti\w*|später|kasnije|wenn\ ich|kad)\b").expect("valid regex"));
    R.is_match(said) || KEEP.is_match(said) && !Regex::new(r"(?i)\bfrom now on\W*$").is_ok_and(|r| r.is_match(said.trim()))
}

/// What they rule out, in their own words: "… but don't touch the css", "without a library", "nothing else".
pub fn ruled_out(said: &str) -> Vec<String> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[\s,;(])((?:(?:do\s+not|don['’]?t|never|without|leave|must\s?n['’]?t|must\s+not|nothing\s+(?:else|other)|no\s+(?:other|more|need)|not\s+(?:a\s+single|the|in|on|with|by)|except(?:\s+for)?)\b)[^.;!?\n]{2,160})").expect("valid regex"));
    // (in what stands in quotes or code nobody rules anything out)
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`[^`\n]*`|```[\s\S]*?```").expect("valid regex"));
    if said.len() > 6000 { return Vec::new() }
    let bare = QUOTED.replace_all(said, |c: &regex::Captures| "\u{1}".repeat(c[0].chars().count()));
    if bare.chars().count() != said.chars().count() { return Vec::new() }
    let all: Vec<char> = said.chars().collect();
    R.captures_iter(&bare).filter_map(|c| {
        let m = c.get(1)?;
        // ("why don't you…?" is a question)
        if bare[m.end()..].starts_with('?') { return None }
        let (a, b) = (bare[..m.start()].chars().count(), bare[..m.end()].chars().count());
        Some(all[a..b].iter().collect::<String>().trim().trim_end_matches(',').to_string())
    }).take(6).collect()
}

/// Said that nothing is to be booked, bought or paid, or that they only want to know what it costs: in their words. What
/// they said last counts ("all right, book it").
pub fn no_deal<'a>(said: impl Iterator<Item = &'a str>) -> Option<String> {
    const DEAL: &str = r"(?:book|buy|order|pay|purchase|reserve|rent|subscribe|sign\s+(?:me\s+)?up|check\s*out|spend|confirm|submit)";
    static NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?i)\b(?:do\s+not|don['’]?t|never|without|not)\s+(?:(?:actually|really|ever|yet|please|just|to|want\s+(?:you\s+)?to|go\s+and)\s+)*{DEAL}(?:ing)?\b[^.!?\n]{{0,40}}|\bnicht\s+(?:buchen|kaufen|bestellen|bezahlen)\b|\b(?:nemoj|ne)\s+(?:kup|plat|rezervir|naru)\w*")).expect("valid regex"));
    static ASKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:only|just)\s+(?:want(?:ed)?|need|like)\s+to\s+(?:know|see|look)\b|\b(?:only|just)\s+(?:looking|curious|asking)\b|\bnur\s+wissen\b|\bsamo\s+(?:me\s+)?(?:zanima|gledam|pitam)\b").expect("valid regex"));
    static PRICE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:costs?|prices?|how\s+much|fares?|flights?|tickets?|hotels?|rooms?|trains?|kostet|preis|cijena|košta)\b").expect("valid regex"));
    static YES: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?i)\b(?:{DEAL}|go\s+ahead|do\s+it|take\s+it)\b")).expect("valid regex"));
    said.fold(None, |was, s| match NO.find(s) {
        Some(m) => Some(m.as_str().trim().to_string()),
        None if PRICE.is_match(s) => ASKS.find(s).map(|m| m.as_str().to_string()).or(was),
        None if YES.is_match(s) => None,
        None => was,
    })
}

/// Read by plain code: nothing but something to keep. (None: that can't be said for sure.)
pub fn guess(said: &str) -> Option<Order> {
    let t = said.trim();
    // (a long one says more than that, and a question asks)
    if !KEEP.is_match(t) || NO_KEEP.is_match(t) || t.split_whitespace().count() > 70 || t.ends_with('?') && !Regex::new(r"(?i)\b(?:can|could|will|would) you\b").is_ok_and(|r| r.is_match(t)) || AT_ONCE.is_match(t) {
        return None;
    }
    let work = AND_NOW.find_iter(t).any(|m| {
        let (first, rest) = (t[..m.start()].trim_end_matches([',', ' ']).to_lowercase(), &t[m.start()..]);
        // ("from now on, run the tests": that is still what is to be kept. "From now on use tabs, and fix the file" isn't)
        let begins = ["from now on", "in the future", "in future", "always", "remember", "remember this", "for the future"].iter().any(|w| first.ends_with(w));
        let on_a_condition = ["when", "if ", "once ", "every time", "next time", "as soon as", "until"].iter().any(|w| first.contains(w)) && !first.contains(['.', ';', '\n']);
        !ONLY_WHEN.is_match(rest) && !begins && !on_a_condition
    });
    (!work).then(|| Order { keep: vec![t.to_string()], ..Order::default() })
}

/// What the AI is asked that reads it.
pub const READER: &str = "You read what a user says to their assistant Chuck, and sort it. You don't answer it and you don't do it. Write one line for each thing they say, each \
beginning with one of these words, and nothing else at all:
NOW: what is to be done at once
ANSWER: what they want to know, or a remark that wants a reply
REMEMBER: what is only to be kept, as a full sentence that can be understood months later
WHEN <what has to happen first>: what is to be done then, and not before
HOW: how they want it: the site, the program, the names, the numbers, the order, the style, the limit
NOT: what they don't want, or have ruled out

Go by their words, not by what would be useful. Leave nothing out and add nothing. Their own names, places and numbers stay as they are. \
\"Remember which site it is on and play it there when I ask\" is a REMEMBER and a WHEN: nothing of it is NOW. \"From now on\", \"next time\", \"always\" is REMEMBER; but what changes something that is there already (\"the fish is 15.50 from now on\", and the price stands in a file) is NOW, too. \
\"Don't start yet\", \"first tell me\" means no NOW but an ANSWER. \"Can you fix it?\" is NOW. Anger is not an order: a wish inside it is one. \
What was said aloud may be misheard: take what they most likely meant. Something of the talk before is only there to understand this message by.";

/// The lines the AI read it into.
pub fn parse(reply: &str) -> Option<Order> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[\s*>-]*(NOW|ANSWER|REMEMBER|WHEN|HOW|NOT)\b[*]*\s*([^:]*?)\s*:[*]*\s*(\S.*)$").expect("valid regex"));
    let mut o = Order::default();
    for l in reply.lines().filter(|l| !l.trim().is_empty()) {
        let Some(c) = LINE.captures(l) else { continue };
        let what = c[3].trim().trim_matches('"').to_string();
        if matches!(what.trim_end_matches('.').to_lowercase().as_str(), "none" | "nothing" | "-" | "n/a") {
            continue;
        }
        match c[1].to_uppercase().as_str() {
            "NOW" => o.now.push(what),
            "ANSWER" => o.answer.push(what),
            "REMEMBER" => o.keep.push(what),
            "WHEN" => o.later.push((if c[2].is_empty() { "they ask".into() } else { c[2].to_string() }, what)),
            "HOW" => o.how.push(what),
            _ => o.not.push(what),
        }
    }
    (o != Order::default()).then_some(o)
}

/// They only want to know how it goes: nothing in it changes the work.
pub fn how_it_goes(said: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ix)^\W*(?:(?:hey|ok(?:ay)?|so|chuck|and|well|yo|hi|hello|tell\ me)[\s,]+)*(?:
        how\ (?:far|long|is\ it|['’]?s\ it|are\ (?:you|things)|much\ (?:longer|more|is\ left))\b.*|how['’]?s\ (?:it|that|everything)\b.*|what\ (?:are\ you\ (?:doing|up\ to|working\ on)|have\ you\ (?:done|found)|did\ you\ (?:do|find)|is\ (?:it|happening|going\ on)|['’]?s\ (?:happening|going\ on|the\ status))\b.*|
        (?:are|is)\ (?:you|it|that)\ (?:done|ready|finished|there)\b.*|status\b.*|any\ (?:news|progress|luck)\b.*|wie\ weit\b.*|was\ machst\ du\b.*|kako\ ide\b.*|dokle\ si\b.*|što\ radiš\b.*|sta\ radis\b.*)$").expect("valid regex"));
    // (a wish beside it is one)
    static MORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:and|then|but|also|please)\b.*\b(?:make|add|change|use|stop|do|put|remove|fix|build|don['’]?t|instead|start|try)\b").expect("valid regex"));
    said.split_whitespace().count() < 16 && R.is_match(said.trim()) && !MORE.is_match(said)
}

/// Is anything ruled out in these words? An AI that sorts them likes to add what they don't want where they never said so.
pub fn rules_out(said: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:no|not|don['’]?t|do not|never|without|only|just|except|but|instead|nothing|none|stop|avoid|leave|keep|skip|hate|\w+n['’]t|nicht|kein\w*|ohne|nur|nemoj|ne|bez|samo|sin|solo|pas|sans|non|senza)\b").expect("valid regex"));
    R.is_match(said)
}

/// What may be used where nothing is to be begun: keeping, asking, and finding out what it is about.
const HARMLESS: &[&str] = &["remember", "forget", "remind", "routine", "daemon", "recall", "ask", "done", "plan", "read", "grep", "glob", "map", "find", "def", "refs", "search", "fetch", "skill", "calendar", "snag", "think"];

/// Is this something they will say, and not something that happens?
fn on_their_word(when: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:ask\w*|say\w*|said|tell\w*|told|want\w*|request\w*|mention\w*|need\w*|next time|again|approv\w*|agree\w*|(?:gives?|given) (?:the|a|my|their)|pi[tš]\w*|kaže\w*)\b").expect("valid regex"));
    R.is_match(when)
}

impl Order {
    /// Nothing is to be begun: it is all to be kept, or for when they ask. (Something for eight o'clock, or for when the
    /// download is over, is work: it is set up, or waited for. And who wants to know something first gets an answer.)
    pub fn waits(&self) -> bool {
        self.now.is_empty() && self.answer.is_empty() && !(self.keep.is_empty() && self.later.is_empty()) && self.later.iter().all(|(w, _)| on_their_word(w))
    }

    /// As facts to keep, each to be understood by itself.
    pub fn facts(&self) -> Vec<String> {
        self.keep.iter().cloned().chain(self.later.iter().map(|(w, x)| format!("When {}: {x}", w.trim_start_matches("when ")))).collect()
    }

    /// What it is told with their words.
    pub fn note(&self) -> String {
        let mut s = String::from("[What they said, piece by piece. Their own words above count most; this is so that none is missed:");
        let mut line = |k: &str, all: &[String]| all.iter().for_each(|x| s.push_str(&format!("\n- {k}: {x}")));
        line("to do now", &self.now);
        line("to answer", &self.answer);
        line("to remember, not to do", &self.keep);
        line(if self.waits() { "not yet, only later" } else { "only then, not before" }, &self.later.iter().map(|(w, x)| format!("when {}: {x}", w.trim_start_matches("when "))).collect::<Vec<_>>());
        line("how they want it", &self.how);
        line("what they DON'T want", &self.not);
        s.push_str(if self.waits() {
            "\nNOTHING is to be begun now. Keep it with ```remember``` (as they mean it, so that it can be followed later; look up what you don't know of it, if anything), say in one short \
             sentence that you will, and stop there.]"
        } else {
            "\nDo exactly that: all of it, the way they said, and nothing they didn't ask for. What is only to be remembered goes into ```remember```; what has a time of its own (at eight, every \
             morning, in an hour) into ```remind``` or ```routine```; what waits for their word isn't begun.]"
        });
        s
    }

    /// What it hears once before the work is called done, so that it holds the result against their words. None: there is
    /// nothing that could have been missed.
    pub fn held_against(&self, words: &[&str]) -> Option<String> {
        let points: Vec<String> = self.now.iter().filter(|_| self.now.len() > 1).cloned().chain(self.how.iter().map(|h| format!("the way they wanted it: {h}")))
            .chain(self.not.iter().map(|n| format!("NOT: {n}"))).chain(self.keep.iter().map(|k| format!("remembered: {k}"))).collect();
        // (one short sentence that rules something out is still fresh, and stands word for word before it: that needs no round of its own)
        let short = self.now.is_empty() && self.answer.is_empty() && self.how.is_empty() && self.keep.is_empty() && self.later.is_empty() && self.not.len() < 3 && words.iter().map(|w| w.split_whitespace().count()).sum::<usize>() < 60;
        (points.len() > 1 || !self.not.is_empty()).then_some(()).filter(|_| !short).map(|()| format!("[Before this is done, hold it against what they said, word for word: “{}”\n{}\nIs each of these so, as they said it and not only nearly? \
            Is there anything they didn't ask for? Put right what isn't, then finish the same way. If all of it is so, reply with just OK, and what you wrote goes out to them as it is]",
            words.join("” / “"), points.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n")))
    }

    /// The reply without what isn't to be begun, and what that was. None: there is nothing of the kind in it.
    pub fn bars(&self, reply: &str) -> Option<(String, Vec<String>)> {
        if !self.waits() {
            return None;
        }
        let mut out: Vec<(usize, usize, String)> = chuck_tools::file_blocks(reply).iter().map(|b| (b.start, b.end, format!("{} {}", b.tag, b.path))).collect();
        out.extend(chuck_tools::tool_blocks(reply, crate::exec::LEAD_TAGS).iter().filter(|t| !HARMLESS.contains(&t.tag.as_str()))
            .map(|t| (t.start, t.end, LeadCall { tag: t.tag.clone(), arg: t.arg.clone(), body: t.body.clone() }.step())));
        if out.is_empty() {
            return None;
        }
        out.sort_by_key(|x| x.0);
        let (mut kept, mut at) = (String::new(), 0);
        for (from, to, _) in &out {
            if *from >= at {
                kept.push_str(&reply[at..*from]);
                at = *to;
            }
        }
        kept.push_str(&reply[at.min(reply.len())..]);
        Some((kept, out.into_iter().map(|x| x.2).collect()))
    }
}

/// It says that it will remember, or do it then: a promise that is kept by not doing it now.
pub fn for_later(said: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ix)\b(?:i['’]?(?:ll|\ will|ve|\ have)\ (?:\w+\ )?(?:remember\w*|keep\ (?:that|this|it|\w+\ in\ mind)|noted?|make\ a\ note|wait|hold\ off|saved?|kept|memori[sz]ed?)|keep\ (?:that|this|it)\ in\ mind|from\ now\ on|next\ time|in\ (?:the\ )?future|
        (?:when|whenever|as\ soon\ as|once|the\ next\ time|if)\ you(?:['’]re|['’]d)?\b|for\ later|noted|got\ it\ saved)").expect("valid regex"));
    R.is_match(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only what may be for later is read with an AI's help: it costs some seconds.
    #[test]
    fn who_only_wants_to_know_buys_nothing() {
        let no = |s: &[&str]| no_deal(s.iter().copied()).is_some();
        for s in ["What does the flight to Turku cost with one suitcase? I only want to know. Don't book anything.", "Find me a hotel, but do not book it yet", "how much is the ticket? just curious", "Look at the shop without buying anything"] { assert!(no(&[s]), "{s}") }
        for s in ["Book the flight to Turku", "Don't change the order of the list, sort it", "I only want to know why the build fails", "Buy the blue one, not the red one", "fill in the form and submit it"] { assert!(!no(&[s]), "{s}") }
        assert!(!no(&["What does it cost? Don't book it.", "ok, book it"]) && no(&["What does it cost? Don't book it.", "and with two suitcases?"]));
    }

    #[test]
    fn what_is_plainly_to_be_done_is_begun_at_once() {
        for t in ["In intro.md, \"recieve\" is misspelled. Fix that word there. Don't touch anything else, I know about the rest.", "`python3 test_price.py` fails. Make it pass.", "Fish is 15.50 from now on.",
                  "Now take 5.00 off everything in the group \"garden\".", "Rename all .JPEG files here and in the folders below to .jpg.", "Make it a whole number in a new column, for all orders, and only once"] {
            assert!(!careful(t), "{t}");
        }
        for t in ["Remember what site Wordle is on and play it there when I ask", "Don't write anything yet.", "The database is on host db7. Nothing to write yet, I'm only collecting.", "Wait with that until the build is through", "From now on every file ends with a line. Don't do anything now",
                  "Nothing may be changed in prod/ until I say that it may."] {
            assert!(careful(t), "{t}");
        }
    }

    #[test]
    fn what_is_only_to_be_kept_is_told_from_work() {
        for k in ["remember what site wordle is on and play it on that site when i ask", "Remember what site Wordle is on, and play it on that site when I ask you to.",
                  "ok chuck remember that my server is called frodo", "can you remember to always run the tests before you say its done?", "from now on use tabs", "keep in mind that i hate yellow",
                  "don't forget: the deploy key is in the blue folder", "remember to push to main only when i say so", "next time open links in Brave", "whenever I say goodnight turn the screen off",
                  "zapamti da mi se server zove frodo", "from now on, run the tests before you say it works", "merk dir: das Passwort ändert sich im Mai", "hey chuck, remember this for later: fix the login page when I tell you", "when i ask for the news use the bbc"] {
            assert!(guess(k).is_some_and(|o| o.waits()), "{k}");
        }
        for w in ["remember when we built the shop? fix its login", "do you remember my server's name?", "remember my name is Ana and build me a website", "play wordle", "fix the login page", "remind me at 8 to call mum",
                  "remember that i like blue. now make the page blue", "remember the site and play it right now", "what do you remember about me?", "make a note taking app", "from now on use tabs, and fix the file you just wrote",
                  "remember I like blue; when that is noted, fix the footer. Now build it", "write a poem about remembering"] {
            assert!(guess(w).is_none(), "{w}");
        }
        assert!(ruled_out("build it but don't touch the css. Then test it") == ["don't touch the css"] && ruled_out("Build me a page").is_empty() && ruled_out("why don't you like it?").is_empty() && !careful("play wordle") && !careful("what time is it"));
    }

    #[test]
    fn a_reading_is_read() {
        let o = parse("REMEMBER: Wordle is played on nytimes.com/games/wordle.\nWHEN the user asks for it: play Wordle on that site\nNOW: none").unwrap();
        assert!(o.waits() && o.facts().len() == 2, "{o:?}");
        assert_eq!(o.facts()[1], "When the user asks for it: play Wordle on that site");
        let o = parse("**NOW:** make the page blue\n- NOT: touch the menu\nHOW: with plain CSS").unwrap();
        assert!(!o.waits() && o.not == ["touch the menu"], "{o:?}");
        assert!(o.held_against(&["make it blue"]).unwrap().contains("NOT: touch the menu"));
        for (r, waits) in [("WHEN the download finishes: unzip it", false), ("WHEN every day at 8: sort the Downloads folder", false), ("ANSWER: how they would do it\nWHEN the user says yes: build it", false),
                           ("WHEN the user says goodnight: turn the screen off", true), ("REMEMBER: their server is called frodo", true)] {
            assert_eq!(parse(r).unwrap().waits(), waits, "{r}");
        }
        assert!(parse("Sure, I'll do that!").is_none());
    }

    #[test]
    fn what_waits_cannot_be_begun() {
        let o = guess("remember what site wordle is on and play it on that site when i ask").unwrap();
        let (left, out) = o.bars("Sure!\n```remember Wordle is on nytimes.com```\n```browse https://nytimes.com```\n```bash\ntouch x\n```\nThere.").unwrap();
        assert!(left.contains("```remember") && !left.contains("browse") && !left.contains("touch") && left.contains("There."), "{left}");
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(o.bars("```remember x```\nGot it.").is_none() && Order { now: vec!["a".into()], ..o }.bars("```bash\nls\n```").is_none());
    }
}
