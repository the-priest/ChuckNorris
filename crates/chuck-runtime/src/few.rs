//! "It answers 90 times more, then it is gone", "three tries, then the card is blocked": what there is only so much of is used up
//! by a loop before anybody has counted. Said once, at the beginning, with the way to keep count.

use regex::Regex;
use std::sync::LazyLock;

/// Is there only so much of something in what they ask? -> how many.
pub fn only(ask: &str) -> Option<u32> {
    static R: LazyLock<[Regex; 4]> = LazyLock::new(|| {
        let what = r"(?:times?|tries|try|attempts?|questions?|queries|requests?|calls?|guesses|presses|moves|keys|turns|shots|goes)";
        [
            // it can be asked 60 times; it answers 90 times more; it stands 240 presses in all
            format!(r"(?i)\b(?:can|may|will|could)\s+(?:only\s+)?(?:be\s+)?\w+\s+(?:only\s+|just\s+|at most\s+)?(\d+)\s+(?:more\s+)?{what}\b"),
            format!(r"(?i)\b(\d+)\s+(?:more\s+)?{what}\s+(?:more\b|in all\b|altogether\b|left\b|in total\b|, not one more|and (?:no|not one) more|only\b)"),
            // you have 30 questions; there are only 5 attempts; at most 100 requests
            format!(r"(?i)\b(?:(?:you|we|i)\s+(?:only\s+)?have|there\s+are)\s+(?:only\s+|just\s+)?(\d+)\s+{what}\b"),
            format!(r"(?i)\b(?:only|just|at most|no more than|not more than|a limit of|limited to|a maximum of|max(?:imum)?\.?)\s+(\d+)\s+(?:more\s+)?(?:free\s+)?(?:api\s+)?{what}\b"),
        ].map(|r| Regex::new(&r).unwrap())
    });
    // ("run it at most 3 times a day" is a schedule, "I have 20 questions for you" is a long list)
    static NOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(?:a|per|each|every)\s+(?:day|week|month|hour|minute|second)|^\s*(?:for you|about|on|to ask)\b").unwrap());
    R.iter().flat_map(|r| r.captures_iter(ask)).filter(|c| !NOT.is_match(&ask[c.get(0).unwrap().end()..]))
        .filter_map(|c| c[1].parse().ok()).find(|n| (2..=5000).contains(n))
}

/// What he hears about it, along with the job.
pub fn note(ask: &str) -> Option<String> {
    let n = only(ask)?;
    if n < 12 {
        return Some(format!("[There are only {n} of these, and none comes back. Each one counts, also one in a loop, in a check or in a script you try out. Know before each what it is for, \
            write down how many are left, and stop well before the last]"));
    }
    let keep = (n / 8).clamp(4, 15);
    Some(format!("[There are only {n} of these, and none comes back. Each one counts, also those in a loop, in a check or in a script you try out. So before the first one make a small \
        script that asks for you: it keeps every question with its answer in a file, gives an answer it has from there without asking again, counts, and refuses once {n} are used. Use it for \
        every single one. Plan each batch: what does it decide between? A limit is found by halving, from both sides, to the very number. Keep the last {keep} for the end, to hold what you \
        believe against cases where several rules meet at their limits; what comes out differently there shows the rule you have missed]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_there_is_only_so_much_of_is_heard() {
        for (t, n) in [("Nobody knows any more how it works, and it can be asked 60 times, then it is worn out.", 60), ("It answers 90 times more, then it is switched off for good.", 90),
                       ("says `ill` or `well`; there are 48 tries in all.", 48), ("You have 30 questions, not one more.", 30), ("It can't be set back, and it stands 240 presses in all.", 240),
                       ("There are 170 moves in all for everything", 170), ("The API allows at most 100 requests, so be careful", 100), ("we have only 5 attempts for the password", 5), ("there are 3 tries left", 3)] {
            assert_eq!(only(t), Some(n), "{t}");
        }
        for t in ["run the tests 10 times and tell me how often they fail", "I have 20 questions for you", "send it at most 3 times a day", "write a quiz with 12 questions", "ping the server 5 times",
                  "press the button twice", "make a memory game, 30 cards", "there are 200 letters in the folder", "I tried 4 times, it doesn't work", "the retry loop may run 5 times per minute"] {
            assert_eq!(only(t), None, "{t}");
        }
        assert!(note("it can be asked 60 times").unwrap().contains("refuses once 60") && note("three tries").is_none());
    }
}
