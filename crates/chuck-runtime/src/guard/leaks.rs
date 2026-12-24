//! Keys and passwords on their way into a commit, where everybody who gets
//! the project can read them, for ever.

use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

/// What was found: where, what kind, and how it begins.
#[derive(Debug, Clone, PartialEq)]
pub struct Leak {
    pub file: String,
    pub line: usize,
    pub kind: &'static str,
    /// `ghp_…3f9a`: enough to find it, too little to use it.
    pub shown: String,
    /// Surely one that opens something (others only look like it).
    pub sure: bool,
}

/// The kinds whose form gives them away; `sure`: nobody publishes one on purpose.
fn kinds() -> &'static [(Regex, &'static str, bool)] {
    static R: OnceLock<Vec<(Regex, &'static str, bool)>> = OnceLock::new();
    R.get_or_init(|| {
        [
            (r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |ENCRYPTED |PGP )?PRIVATE KEY(?: BLOCK)?-----", "a private key", true),
            (r"\bgh[pousr]_[A-Za-z0-9]{36,}\b|\bgithub_pat_[A-Za-z0-9_]{60,}\b", "a GitHub token", true),
            (r"\bglpat-[A-Za-z0-9_-]{20,}", "a GitLab token", true),
            (r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b", "an AWS key", true),
            (r"\bsk-ant-[A-Za-z0-9_-]{30,}", "an Anthropic key", true),
            (r"\bsk-(?:proj-|svcacct-|admin-)?[A-Za-z0-9_-]{32,}", "an AI service's key", true),
            (r"\bxox[abeposr]-[A-Za-z0-9-]{20,}|\bxapp-\d-[A-Za-z0-9-]{20,}", "a Slack token", true),
            (r"https://hooks\.slack\.com/services/T[A-Za-z0-9]+/B[A-Za-z0-9]+/[A-Za-z0-9]{20,}", "a Slack webhook", true),
            (r"https://(?:\w+\.)?discord(?:app)?\.com/api/webhooks/\d{15,}/[A-Za-z0-9_-]{50,}", "a Discord webhook", true),
            (r"\b[MNO][A-Za-z\d_-]{23,25}\.[\w-]{6}\.[\w-]{27,}\b", "a Discord bot's token", true),
            (r"\b\d{8,10}:AA[A-Za-z0-9_-]{33}\b", "a Telegram bot's token", true),
            (r"\b[sr]k_live_[A-Za-z0-9]{20,}|\bwhsec_[A-Za-z0-9+/=]{30,}", "a Stripe key", true),
            (r"\bnpm_[A-Za-z0-9]{36}\b", "an npm token", true),
            (r"\bpypi-AgE[A-Za-z0-9_-]{50,}", "a PyPI token", true),
            (r"\bhf_[A-Za-z0-9]{30,}\b", "a Hugging Face token", true),
            (r"\bSG\.[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{40,}", "a SendGrid key", true),
            (r"\bdop_v1_[a-f0-9]{64}\b", "a DigitalOcean token", true),
            (r"\bshp(?:at|ca|pa|ss)_[a-fA-F0-9]{32}\b", "a Shopify token", true),
            (r"\bya29\.[A-Za-z0-9_-]{40,}|\bGOCSPX-[A-Za-z0-9_-]{28}\b", "a Google login", true),
            // (in a web app Google's own keys are meant to be seen)
            (r"\bAIza[0-9A-Za-z_-]{35}\b", "a Google key", false),
        ].into_iter().map(|(r, k, s)| (Regex::new(r).expect("a kind of key"), k, s)).collect()
    })
}

/// How evenly its characters are spread: a made-up one is `xxxx` or `1234`.
fn random(s: &str) -> f64 {
    let mut n = [0u32; 256];
    s.bytes().for_each(|b| n[b as usize] += 1);
    let all = s.len().max(1) as f64;
    n.iter().filter(|c| **c > 0).map(|c| { let p = f64::from(*c) / all; -p * p.log2() }).sum()
}

/// An example, not a key.
fn made_up(s: &str) -> bool {
    let l = s.to_lowercase();
    ["example", "xxxx", "your", "changeme", "change_me", "dummy", "fake", "placeholder", "redacted", "sample", "1234567890", "abcdef", "00000000", "insert", "replace", "todo", "...", "****", "test_", "notreal", "invalid"]
        .iter().any(|w| l.contains(w))
}

/// Is there one in it, whatever it is?
pub fn key(text: &str) -> bool {
    kinds().iter().any(|(r, _, sure)| *sure && r.find_iter(text).any(|m| real(m.as_str())))
}

fn real(m: &str) -> bool {
    // (`sk-spinner-wave-container-of-things` is words)
    let (digit, upper) = (m.bytes().any(|b| b.is_ascii_digit()), m.bytes().any(|b| b.is_ascii_uppercase()));
    let long = m.split(['-', '_', '.', '/']).any(|p| p.len() >= 16);
    m.starts_with("-----") || digit && (upper || long) && !made_up(m) && random(m) > 3.2
}

fn shown(s: &str) -> String {
    if s.starts_with("-----") {
        return "-----BEGIN …".into();
    }
    let (a, z): (String, String) = (s.chars().take(6).collect(), s.chars().skip(s.chars().count().saturating_sub(3)).collect());
    format!("{a}…{z}")
}

/// Files that are nothing but secrets, by their name.
fn whole(path: &str) -> Option<&'static str> {
    let n = Path::new(path).file_name()?.to_str()?.to_lowercase();
    let model = ["example", "sample", "template", "dist", "defaults", "test", "ci"].iter().any(|w| n.contains(w));
    match n.as_str() {
        _ if model => None,
        ".env" | ".envrc" => Some("a file for secrets"),
        _ if n.starts_with(".env.") => Some("a file for secrets"),
        "id_rsa" | "id_ed25519" | "id_ecdsa" | "id_dsa" => Some("a private SSH key"),
        ".netrc" | ".pgpass" | ".git-credentials" | ".htpasswd" | "credentials.json" | "client_secret.json" | "service-account.json" => Some("a file with logins"),
        _ if n.ends_with(".kdbx") => Some("a password safe"),
        _ => None,
    }
}

/// Places where keys are made up on purpose.
fn for_show(path: &str) -> bool {
    let p = path.to_lowercase();
    ["test", "spec", "fixture", "mock", "example", "sample", "snapshot", "__snap", "docs/", "doc/"].iter().any(|w| p.contains(w))
        || [".md", ".lock", ".sum", ".svg", ".map", ".min.js", ".rst", ".txt", "-lock.json", "-lock.yaml"].iter().any(|e| p.ends_with(e))
}

/// What a diff (`git diff -U0`) adds. `known`: secrets that are the user's for certain, with their names.
pub fn added(diff: &str, known: &[(String, String)]) -> Vec<Leak> {
    static AT: OnceLock<Regex> = OnceLock::new();
    static ANY: OnceLock<Regex> = OnceLock::new();
    let at = AT.get_or_init(|| Regex::new(r"^@@ -\S+ \+(\d+)").expect("valid regex"));
    let any = ANY.get_or_init(|| Regex::new(r#"(?i)[\w.-]*(?:api[_-]?key|secret|token|passw(?:or)?d|private[_-]?key|access[_-]?key)[\w.-]*['"]?\s*(?::|=>|:?=)\s*['"]([^'"\s]{16,200})['"]"#).expect("valid regex"));
    let mut v: Vec<Leak> = vec![];
    let (mut file, mut line, mut head, mut new) = (String::new(), 0usize, true, 0usize);
    for l in diff.lines() {
        if l.starts_with("diff --git ") {
            (head, new) = (true, 0);
        } else if head && l.starts_with("+++ ") {
            file = l[4..].strip_prefix("b/").unwrap_or(&l[4..]).trim_matches('"').to_string();
            new = 1;
        } else if let Some(c) = at.captures(l) {
            (line, head) = (c[1].parse().unwrap_or(0), false);
        } else if let Some(t) = l.strip_prefix('+').filter(|_| !head) {
            if new == 1 {
                new = 2;
                if let Some(kind) = whole(&file).filter(|_| t.contains('=') || t.contains(':') || !file.contains(".env")) {
                    v.push(Leak { file: file.clone(), line, kind, shown: String::new(), sure: true });
                }
            }
            // (a file for secrets is one find, not twenty)
            if v.last().is_some_and(|x| x.file == file && x.shown.is_empty()) {
                line += 1;
                continue;
            }
            let own = known.iter().find(|(_, s)| s.len() >= 8 && t.contains(s.as_str()));
            if let Some((_, s)) = own {
                v.push(Leak { file: file.clone(), line, kind: "a secret of yours", shown: shown(s), sure: true });
            } else if let Some((m, kind, sure)) = kinds().iter().find_map(|(r, k, s)| r.find_iter(t).find(|m| real(m.as_str())).map(|m| (m, *k, *s))) {
                v.push(Leak { file: file.clone(), line, kind, shown: shown(m.as_str()), sure: sure && !(for_show(&file) && !m.as_str().starts_with("-----")) && !(for_show(&file) && file.to_lowercase().contains("test")) });
            } else if let Some(c) = any.captures(t).filter(|_| !for_show(&file)) {
                let s = &c[1];
                let mixed = s.bytes().any(|b| b.is_ascii_digit()) && s.bytes().any(|b| b.is_ascii_alphabetic());
                if mixed && random(s) > 3.6 && !made_up(s) && !s.contains(['$', '{', '(', '<', '/', '%']) {
                    v.push(Leak { file: file.clone(), line, kind: "what looks like a secret", shown: shown(s), sure: false });
                }
            }
            line += 1;
        }
    }
    // (the same one in many places: once)
    let mut seen = std::collections::HashSet::new();
    v.retain(|l| l.shown.is_empty() || seen.insert((l.shown.clone(), l.file.clone())));
    v
}

/// "config.py line 3 (a GitHub token, ghp_ab…f9a)"
pub fn told(v: &[Leak]) -> String {
    let mut t: Vec<String> = v.iter().take(4).map(|l| if l.shown.is_empty() { format!("{} ({})", l.file, l.kind) } else { format!("{} line {} ({}, {})", l.file, l.line, l.kind, l.shown) }).collect();
    if v.len() > 4 {
        t.push(format!("{} more", v.len() - 4));
    }
    t.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diff(file: &str, lines: &[&str]) -> String {
        format!("diff --git a/{file} b/{file}\nnew file mode 100644\n--- /dev/null\n+++ b/{file}\n@@ -0,0 +1,{} @@\n{}\n", lines.len(), lines.iter().map(|l| format!("+{l}")).collect::<Vec<_>>().join("\n"))
    }

    // (put together here, so that no scanner takes this file for a leak)
    fn gh() -> String {
        format!("ghp{}", "_9fKq2LxVb7TzR4mNc8WsYd3HgJp6QaEu1Xo5B")
    }

    #[test]
    fn what_opens_something_is_found_with_its_line() {
        let k = gh();
        let v = added(&diff("src/config.py", &["import os", "", &format!("TOKEN = '{k}'")]), &[]);
        assert_eq!((v.len(), v[0].file.as_str(), v[0].line, v[0].kind, v[0].sure), (1, "src/config.py", 3, "a GitHub token", true), "{v:?}");
        assert!(!told(&v).contains(&k) && told(&v).contains("ghp_9f…"), "{}", told(&v));
        for (t, kind) in [
            (format!("AKIA{}", "Q3EGRZ7XWLP2MV5N"), "an AWS key"), (format!("sk-ant-{}", "api03-Kq8zL2xWv7RtYb4NmC9sDf6GhJ1pQaEu3XoZ5Bi"), "an Anthropic key"),
            (format!("sk_live{}", "_4eC39HqLyjWDarjtT1zdp7dcKq"), "a Stripe key"), (format!("-----BEGIN OPENSSH PRIVATE{}", " KEY-----"), "a private key"),
            (format!("https://hooks.slack.com/services/T0{}", "4KQ2Z8L/B07RMX3W1/kP9vLq2XzT7bNc4WmRy8Hd3s"), "a Slack webhook"),
        ] {
            let v = added(&diff("app.js", &[&format!("const k = \"{t}\";")]), &[]);
            assert_eq!(v.iter().map(|l| (l.kind, l.sure)).collect::<Vec<_>>(), [(kind, true)], "{t}");
        }
        let v = added(&diff("config/prod.yml", &["db:", "  password: \"q7Zt9kLw2XvB4mRc8N\""]), &[]);
        assert_eq!((v.len(), v[0].sure, v[0].line), (1, false, 2));
        // one the user gave to the job is known whatever it looks like
        let v = added(&diff("notes.md", &["use hunter-two-forty to get in"]), &[("PW".into(), "hunter-two-forty".into())]);
        assert_eq!((v.len(), v[0].kind, v[0].sure), (1, "a secret of yours", true));
    }

    #[test]
    fn a_file_for_secrets_is_one_find() {
        let v = added(&diff(".env", &["A=1", &format!("B={}", gh()), "C=3"]), &[]);
        assert_eq!(v.iter().map(|l| l.kind).collect::<Vec<_>>(), ["a file for secrets"]);
        assert_eq!(told(&v), ".env (a file for secrets)");
        assert!(added(&diff(".env.example", &["API_KEY=your-key-here"]), &[]).is_empty());
        assert!(added(&diff(".env", &[""]), &[]).is_empty(), "an empty one");
    }

    #[test]
    fn what_is_made_up_is_left_alone() {
        for (f, t) in [
            ("a.py", "KEY = 'AKIAIOSFODNN7EXAMPLE'"), ("a.py", "token = 'ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx'"), ("a.py", "api_key = \"your-api-key-goes-here-1\""),
            ("a.py", "password = os.environ['DB_PASSWORD_PRODUCTION_1']"), ("a.ts", "const token = `${process.env.TOKEN}`"), ("a.py", "secret = 'aaaaaaaaaaaaaaaaaaaa1'"),
            ("package-lock.json", "\"integrity-token\": \"sha512a8Zq9kLw2XvB4mRc8NpTy\""), ("a.rs", "let sk-learn = 1;"), ("t.css", ".task-list-item-checkbox-very-long-class-name-here { }"),
            ("a.html", "<div class=\"sk-spinner sk-spinner-wave-container-of-things\">"), ("tests/a.py", "PASSWORD = 'q7Zt9kLw2XvB4mRc8N'"), ("a.py", "token_url = 'https://auth.shop.io/o/token9'"),
            ("a.go", "PasswordResetTemplateName = \"password-reset-email\""),
        ] {
            assert_eq!(added(&diff(f, &[t]), &[]), [], "{f}: {t}");
        }
        // what is taken out is no leak, and neither is what was there
        let d = format!("diff --git a/a.py b/a.py\n--- a/a.py\n+++ b/a.py\n@@ -3 +3 @@\n-T = '{0}'\n+T = os.environ['T']\n", gh());
        assert!(added(&d, &[]).is_empty());
        // in a test it may well be real, but nobody is stopped for it
        assert_eq!(added(&diff("tests/test_a.py", &[&format!("T = '{}'", gh())]), &[]).iter().map(|l| l.sure).collect::<Vec<_>>(), [false]);
    }
}
