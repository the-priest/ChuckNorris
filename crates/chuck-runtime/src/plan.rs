//! "Plan it first": Chuck looks at everything the job needs and says how it would do it, and nothing is changed until
//! the user says yes. That nothing is changed isn't left to the AI: while it plans, a job runs as in "Look only".

/// What goes with the request while it is only planned.
pub(crate) const NOTE: &str = "(Only the plan for now: the user reads it, changes it or says yes, and then it is done. So look at everything this touches (the files, how it \
    is built and tested, what is installed, what the web says where you aren't sure) and change nothing. No ```criteria``` and no ```done``` yet. Whatever you run is kept from \
    changing anything while you plan: a refusal that says \"look only\" is that, and no setting the user would have to change.\n\
    A choice that is really theirs: ```ask``` it first. Then answer with the plan and nothing else: in one or two sentences what you found and what you'd do; then the \
    steps, numbered, in order, each with the files or programs it changes and what comes of it; then how it will be checked; and last what can go wrong or can't be undone, if anything. \
    Concrete and short: a line or two for each step, code only where a line of it decides something. If what they say needs no plan, just answer it.)";

/// What the job is told when the user has said yes to `plan`. `ask`: what was asked for at first; `said`: how they said yes.
pub fn go(ask: &str, plan: &str, said: &str) -> String {
    let of = if ask.trim().is_empty() { String::new() } else { format!("{}\n\n", ask.trim()) };
    format!("{of}[This was planned first. The user has read the plan below and says: \"{}\". Do all of it now, in its order. Where something in it turns out not to work, do what serves its \
        purpose, and say so at the end.]\n\nThe plan:\n{}", said.trim(), plan.trim())
}

/// Does `text`, said to a plan, mean "do it"? (Only if there is no doubt: anything else is about the plan, and changes nothing.)
pub fn approved(text: &str) -> bool {
    if text.contains('?') {
        return false;
    }
    let t: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let t = t.split_whitespace().filter(|w| !matches!(*w, "please" | "pls" | "just" | "now" | "then" | "ok" | "okay" | "yes" | "yeah" | "yep" | "yup" | "sure" | "great" | "perfect" | "good" | "nice" | "cool" | "and" | "so"
        | "chuck" | "bro" | "man" | "the" | "looks" | "sounds" | "that" | "it" | "this" | "all" | "of" | "plan" | "as" | "planned" | "to" | "me" | "s" | "work" | "job")).collect::<Vec<_>>().join(" ");
    matches!(t.as_str(), "" | "go" | "go on" | "go ahead" | "go for" | "do" | "start" | "begin" | "build" | "make" | "make happen" | "run" | "execute" | "implement" | "proceed" | "continue" | "carry on" | "carry out"
        | "keep going" | "approved" | "approve" | "accept" | "accepted" | "agreed" | "lgtm" | "fine" | "fine by" | "y" | "ship" | "get on with" | "let go" | "lets go" | "let do" | "lets do" | "ja" | "da" | "si" | "oui" | "može" | "moze" | "kreni" | "napravi")
        && text.chars().any(char::is_alphanumeric)
}

/// Is `text` a plan (and not an answer to something said meanwhile)? One has steps.
pub fn is_one(text: &str) -> bool {
    let step = |l: &&str| {
        let t = l.trim_start().trim_start_matches(['#', '*', ' ']);
        let n = t.chars().take_while(char::is_ascii_digit).count();
        n > 0 && n < 3 && t[n..].starts_with(['.', ')', ':']) || t.to_lowercase().starts_with("step ") && t[5..].starts_with(|c: char| c.is_ascii_digit())
    };
    let bullets = |l: &&str| ["- ", "* ", "+ ", "• "].iter().any(|b| l.trim_start().starts_with(b));
    let lines: Vec<&str> = text.lines().collect();
    lines.iter().filter(|l| step(l)).count() >= 2 || lines.iter().filter(|l| bullets(l)).count() >= 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yes_is_a_yes_and_nothing_else_is() {
        for yes in ["do it", "Do it!", "yes", "ok go", "go ahead", "Yes, do it please", "looks good", "great, go for it", "do that", "build it", "yeah man do it", "LGTM", "start", "ok", "perfect, make it", "let's go", "carry out the plan",
                    "do it as planned", "do all of it", "Approved."] {
            assert!(approved(yes), "{yes}");
        }
        for no in ["", "?!", "do it?", "yes but with sqlite", "do it differently", "don't", "no", "not yet", "make it blue", "do step 1 first", "why?", "go through step 3 again", "is that all", "start with the parser", "build it in rust",
                   "do it without the database", "ok, and what about tests"] {
            assert!(!approved(no), "{no}");
        }
    }

    #[test]
    fn a_plan_has_steps() {
        assert!(is_one("I'd split it.\n\n1. `a.py`: move x\n2. `b.py`: use it\n\nChecked with pytest.") && is_one("## Step 1: look\nx\n## Step 2: do\ny") && is_one("1) a\n2) b") && is_one("**1. Parser**\nx\n\n**2. Tests**"));
        assert!(is_one("- a\n- b\n- c") && !is_one("Yes: SQLite is there already, in 3.45.") && !is_one("2026 was good.\n1984 too.") && !is_one("- one\n- two"));
        let g = go("add a login", "1. a\n2. b", "yes");
        assert!(g.starts_with("add a login\n\n[This was planned") && g.ends_with("The plan:\n1. a\n2. b"));
    }
}
