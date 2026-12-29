//! Whose words are these? On a call the microphone is open all the time, also while Chuck speaks, and what comes out of the
//! loudspeaker comes in again. But he knows what he is saying: what is written down of it are his own words, and whatever
//! isn't among them is somebody who talks to him.

/// Who is heard, as far as can be told from what was written down so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Who {
    /// The loudspeaker.
    Himself,
    /// Somebody speaks to him.
    You,
    /// Too little to say.
    Unsure,
}

fn words(t: &str) -> Vec<String> {
    t.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).map(|w| w.replace(['\'', '’'], "")).filter(|w| !w.is_empty()).collect()
}

/// Two spellings of one sound: "browser", "brows are"; "build", "built".
fn alike(a: &str, b: &str) -> bool {
    if a == b { return true }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (short, long) = (a.len().min(b.len()), a.len().max(b.len()));
    if short < 4 { return false }
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same >= 4 && 5 * same >= 3 * long { return true }
    // (a letter or two apart)
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let (mut last, mut left) = (row[0], i + 1);
        row[0] = left;
        for (j, y) in b.iter().enumerate() {
            let now = (last + usize::from(x != y)).min(row[j + 1] + 1).min(left + 1);
            (last, left) = (row[j + 1], now);
            row[j + 1] = now;
        }
    }
    long > 4 && 4 * row[b.len()] <= long
}

/// Words one says to somebody who is to be quiet, or to listen: one is enough.
const CALLS: &[&str] = &["stop", "wait", "chuck", "hey", "quiet", "enough", "hold", "pause", "halt", "stani", "čekaj", "halo", "warte", "para", "espera", "attends", "aspetta"];

/// Figures are said in words and written down as figures, or the other way round.
fn a_number(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_digit()) || matches!(w, "zero" | "one" | "two" | "three" | "four" | "five" | "six" | "seven" | "eight" | "nine" | "ten" | "eleven" | "twelve" | "thirteen" | "fourteen" | "fifteen"
        | "sixteen" | "seventeen" | "eighteen" | "nineteen" | "twenty" | "thirty" | "forty" | "fifty" | "sixty" | "seventy" | "eighty" | "ninety" | "hundred" | "thousand" | "million" | "point")
}

/// How far the sound of it is from the nearest thing he is saying: 0 the same, 1 nothing alike. ("Straddle bows running":
/// "Rattlebone runs at".)
fn far(heard: &[String], saying: &[String]) -> f64 {
    let (h, s): (Vec<char>, Vec<char>) = (heard.concat().chars().collect(), saying.concat().chars().collect());
    if h.is_empty() || s.is_empty() { return 1.0 }
    // (it may begin and end anywhere in it)
    let mut row = vec![0usize; s.len() + 1];
    for (i, x) in h.iter().enumerate() {
        let (mut last, mut left) = (row[0], i + 1);
        row[0] = left;
        for (j, y) in s.iter().enumerate() {
            let now = (last + usize::from(x != y)).min(row[j + 1] + 1).min(left + 1);
            (last, left) = (row[j + 1], now);
            row[j + 1] = now;
        }
    }
    row.iter().copied().min().unwrap_or(h.len()) as f64 / h.len() as f64
}

/// The words of `heard` that aren't among those he is `saying`.
fn fresh(heard: &[String], saying: &[String]) -> Vec<bool> {
    heard.iter().map(|w| !(a_number(w) || saying.iter().any(|s| alike(w, s)))).collect()
}

/// It is one of the words that stop him at once; anything else is waited for once more, or a scrap that was misheard would.
pub fn calls(heard: &str, saying: &str) -> bool {
    let (h, s) = (words(heard), words(saying));
    h.iter().zip(fresh(&h, &s)).any(|(w, f)| f && CALLS.contains(&w.as_str()))
}

pub fn who(heard: &str, saying: &str) -> Who {
    let (h, s) = (words(heard), words(saying));
    if h.is_empty() { return Who::Unsure }
    let new = fresh(&h, &s);
    // (a word stuttered over and over is one)
    let n = h.iter().zip(&new).filter(|x| *x.1).map(|x| x.0).collect::<std::collections::BTreeSet<_>>().len();
    let all = h.iter().collect::<std::collections::BTreeSet<_>>().len();
    let letters = h.iter().map(|w| w.chars().count()).sum::<usize>();
    if h.iter().zip(&new).any(|(w, f)| *f && CALLS.contains(&w.as_str())) || n >= 3 && (2 * n >= all || n >= 4 && 5 * n >= 2 * all) && far(&h, &s) > 0.5 {
        Who::You
    } else if h.len() >= 3 && 3 * n <= all || letters >= 10 && far(&h, &s) <= 0.4 {
        Who::Himself
    } else {
        Who::Unsure
    }
}

/// What is left of it without his own words before and after it (and within: a run of them is his).
pub fn without(heard: &str, saying: &str) -> String {
    let s = words(saying);
    let parts: Vec<&str> = heard.split_whitespace().collect();
    let new: Vec<bool> = parts.iter().map(|p| { let w = words(p); w.is_empty() || fresh(&w, &s).iter().any(|f| *f) }).collect();
    if !new.contains(&true) { return String::new() }
    let mut keep = vec![true; parts.len()];
    let mut i = 0;
    while i < parts.len() {
        if new[i] { i += 1; continue }
        // (one word that was misheard doesn't end his sentence)
        let mut end = i;
        while end < parts.len() && (!new[end] || end + 2 < parts.len() && !new[end + 1] && !new[end + 2] && end > i + 1) { end += 1 }
        if end - i >= 4 { keep[i..end].iter_mut().for_each(|k| *k = false) }
        i = end;
    }
    parts.iter().zip(keep).filter(|x| x.1).map(|x| *x.0).collect::<Vec<_>>().join(" ").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HE: &str = "I have changed the menu and started the build. It takes about a minute, and then I will look at the page in the browser to see whether the buttons are where you want them.";

    /// As a real microphone and a real ear wrote it down, with the loudspeaker and somebody else in it.
    #[test]
    fn his_own_voice_is_told_from_yours() {
        for h in ["I have changed the", "Menu and started the boot.", "It takes about a minute", "To see the browser to see", "Whether the buttons", "Then you and started the build.", "ww ww ww", "It takes about a year to get out of", "Where you want them"] {
            assert_ne!(who(h, HE), Who::You, "{h}");
        }
        for h in ["No make it blue not", "Stop.", "wait", "Chuck, what about the login", "remember what site wordle is on", "how far are you with the login page"] {
            assert_eq!(who(h, HE), Who::You, "{h}");
        }
        for h in ["Uh,", "No makeup", "Menu, and", "No no no"] { assert_eq!(who(h, HE), Who::Unsure, "{h}"); }
        // (with nothing said there is nobody else)
        assert_eq!(who("make it blue please", ""), Who::You);
    }

    /// Misheard, through a small loudspeaker in a room.
    #[test]
    fn a_scrap_of_him_isnt_you() {
        let he = "Rattlebone runs at sixty pictures a second. The jump in the second level is too high by about a hand, so the player falls into the spikes every single time.";
        for h in ["Rattlebone runs at 60 pictures", "To jump in the second level is", "High by about a hand."] { assert_ne!(who(h, he), Who::You, "{h}"); }
        assert_ne!(who("Eight thousand eight eight eight", "The server listens on port 8080"), Who::You);
        assert_eq!(who("can you make the jump lower instead please", he), Who::You);
    }

    #[test]
    fn your_words_are_what_is_left() {
        assert_eq!(without("No make it blue, not red. You'll get the page and the brows are to see whether the buttons are where you want them.", HE), "No make it blue, not red. You'll get");
        assert_eq!(without("It takes about a minute and then stop that, please", HE), "stop that, please");
        assert_eq!(without("and started the build", HE), "");
        assert_eq!(without("What does the menu look like?", HE), "What does the menu look like?");
    }
}
