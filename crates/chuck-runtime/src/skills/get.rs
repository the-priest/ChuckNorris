//! Skills from elsewhere: a project on GitHub, one file on the web, a folder
//! on this computer. What comes is looked through and shown first; nothing
//! of it runs, and nothing is written outside the skill's own folder.

use chuck_win::names::Real;
use super::{front, risk, valid, Skill};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// The most that is downloaded, unpacked, of one file, and of files in one skill.
const DOWNLOAD: u64 = 120 << 20;
const UNPACKED: u64 = if cfg!(test) { 60 << 20 } else { 600 << 20 };
const FILE: u64 = 8 << 20;
const FILES: usize = 400;
const SKILL: u64 = 40 << 20;

/// Where skills are, as people say it.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// GitHub: owner, project, branch or commit ("HEAD"), the part of it that is meant ("": all), one skill by name.
    Git { owner: String, repo: String, at: String, path: String, name: Option<String> },
    Url(String),
    Folder(PathBuf),
}

fn word(s: &str) -> bool {
    !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// "owner/project", "owner/project/skills/pdf", "owner/project@pdf", a GitHub or
/// skills.sh address, the address of a SKILL.md, a folder, or the whole
/// `npx skills add …` line that people pass around.
pub fn source(said: &str) -> Result<Source, String> {
    let mut only = None;
    let mut main = None;
    let mut ws = said.split_whitespace().peekable();
    while let Some(w) = ws.next() {
        match w {
            "npx" | "bunx" | "pnpm" | "yarn" | "dlx" | "bun" | "skills" | "skills@latest" | "add" | "install" | "i" | "chuck" | "$" => {}
            "--skill" | "-s" => only = ws.next().map(String::from),
            "-a" | "--agent" => { ws.next(); }
            w if w.starts_with("--skill=") => only = Some(w[8..].to_string()),
            w if w.starts_with('-') => {}
            w if main.is_none() => main = Some(w),
            w => return Err(format!("one place at a time: {} or {w}?", main.unwrap_or(""))),
        }
    }
    let Some(main) = main.map(|m| m.trim_matches(['"', '\'', '<', '>', '`'])) else { return Err("say where it is: owner/project on GitHub, an address, or a folder".into()) };
    let git = |parts: &[&str], at: &str| -> Result<Source, String> {
        let [owner, repo, rest @ ..] = parts else { return Err(format!("{main} isn't a project: owner/project")) };
        let (repo, name) = if rest.is_empty() { repo.split_once('@').map_or((*repo, None), |(r, n)| (r, Some(n.to_string()))) } else { (*repo, None) };
        let mut rest: Vec<&str> = rest.to_vec();
        let mut name = only.clone().or(name);
        if let Some((l, n)) = rest.last().and_then(|l| l.split_once('@')) {
            name = name.or(Some(n.to_string()));
            *rest.last_mut().unwrap() = l;
        }
        if rest.last().is_some_and(|l| l.eq_ignore_ascii_case("SKILL.md")) {
            rest.pop();
        }
        let repo = repo.trim_end_matches(".git");
        if !word(owner) || !word(repo) || !word(&at.replace('/', "-")) || rest.iter().any(|p| !word(p)) || name.as_deref().is_some_and(|n| !valid(n)) {
            return Err(format!("{main} isn't a place on GitHub"));
        }
        Ok(Source::Git { owner: owner.to_string(), repo: repo.to_string(), at: at.into(), path: rest.join("/"), name })
    };
    if let Some(p) = main.strip_prefix("file://").or_else(|| (main.starts_with(['/', '.', '~'])).then_some(main)) {
        let p = match p.strip_prefix("~/") { Some(r) => chuck_sandbox::jail::home().join(r), None if p == "~" => chuck_sandbox::jail::home(), None => PathBuf::from(p) };
        return Ok(Source::Folder(p));
    }
    let bare = main.strip_prefix("git@github.com:").map(|r| format!("https://github.com/{r}"));
    let main_ = bare.as_deref().unwrap_or(main);
    if let Some((scheme, rest)) = main_.split_once("://") {
        if scheme != "https" {
            return Err(format!("{main}: only from https:// addresses, so that nobody on the way can change it"));
        }
        let rest = rest.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
        let parts: Vec<&str> = rest.split('/').collect();
        return match parts[..] {
            ["github.com" | "www.github.com", owner, repo, "tree" | "blob", at, ref path @ ..] => git(&[&[owner, repo], path].concat(), at),
            ["github.com" | "www.github.com", owner, repo] => git(&[owner, repo], "HEAD"),
            ["raw.githubusercontent.com", owner, repo, "refs", "heads", at, ref path @ ..] | ["raw.githubusercontent.com", owner, repo, at, ref path @ ..] => git(&[&[owner, repo], path].concat(), at),
            ["skills.sh" | "www.skills.sh", owner, repo, name] => match git(&[owner, repo], "HEAD")? {
                Source::Git { owner, repo, at, path, .. } => Ok(Source::Git { owner, repo, at, path, name: Some(name.into()) }),
                s => Ok(s),
            },
            ["skills.sh" | "www.skills.sh", owner, repo] => git(&[owner, repo], "HEAD"),
            [_, .., last] if last.to_lowercase().ends_with(".md") => Ok(Source::Url(main_.to_string())),
            _ => Err(format!("{main}: a project on GitHub, or the address of a SKILL.md")),
        };
    }
    let parts: Vec<&str> = main.trim_end_matches('/').split('/').collect();
    if parts.len() < 2 && Path::new(main).is_dir() {
        return Ok(Source::Folder(main.into()));
    }
    git(&parts, "HEAD")
}

/// A skill that was found there, not let in yet.
#[derive(Clone, Debug)]
pub struct Found {
    pub name: String,
    pub title: String,
    pub about: String,
    pub license: String,
    /// Its files, by their place in its folder.
    pub files: BTreeMap<String, Vec<u8>>,
    pub risks: Vec<risk::Risk>,
    /// Where exactly it came from.
    pub from: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(180))).http_status_as_error(false).max_redirects(0)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(chuck_model::roots()).build())
        .build().new_agent()
}

fn download(url: &str) -> Result<impl Read, String> {
    let a = agent();
    let r = chuck_model::follow(url, |u| a.get(u).header("User-Agent", "chuck").call()).map_err(|e| format!("{url} can't be reached: {e}"))?;
    match r.status().as_u16() {
        200 => Ok(r.into_body().into_with_config().limit(DOWNLOAD).reader()),
        404 => Err(format!("there is nothing at {url} (or it is private)")),
        n => Err(format!("{url} answered {n}")),
    }
}

/// Everything that is there, looked through.
pub fn look(s: &Source) -> Result<Vec<Found>, String> {
    let v = match s {
        Source::Git { owner, repo, at, path, name } => {
            let t = unpack(flate2::read::GzDecoder::new(download(&format!("https://codeload.github.com/{owner}/{repo}/tar.gz/{at}"))?))?;
            let commit = t.commit.as_deref().map(|c| &c[..c.len().min(12)]).unwrap_or(at.as_str());
            // (GitHub puts everything into one folder)
            let files: BTreeMap<String, Vec<u8>> = t.files.into_iter().filter_map(|(p, b)| Some((p.split_once('/')?.1.to_string(), b))).collect();
            let mut v = skills_in(&files, path, repo, |p| format!("github.com/{owner}/{repo}{}{p}@{commit}", if p.is_empty() { "" } else { "/" }));
            if let Some(n) = name {
                let all: Vec<String> = v.iter().map(|f| f.name.clone()).collect();
                v.retain(|f| f.name == *n || f.from.contains(&format!("/{n}@")));
                if v.is_empty() {
                    return Err(format!("{owner}/{repo} has no skill called {n}.{}", if all.is_empty() { String::new() } else { format!(" It has: {}", all.join(", ")) }));
                }
            }
            v
        }
        Source::Url(u) => {
            let mut b = vec![];
            download(u)?.take(FILE).read_to_end(&mut b).map_err(|e| e.to_string())?;
            let name = u.rsplit('/').find(|p| !p.to_lowercase().ends_with(".md")).unwrap_or("skill").to_string();
            skills_in(&BTreeMap::from([("SKILL.md".to_string(), b)]), "", &name, |_| u.clone())
        }
        Source::Folder(d) => {
            let d = d.real().map_err(|e| format!("{}: {e}", d.display()))?;
            if d.is_file() {
                let b = std::fs::read(&d).map_err(|e| e.to_string())?;
                let name = d.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                return some(skills_in(&BTreeMap::from([("SKILL.md".to_string(), b)]), "", &name, |_| d.display().to_string()), &d.display().to_string());
            }
            let mut files = BTreeMap::new();
            let mut room = UNPACKED;
            gather(&d, &d, 0, &mut files, &mut room)?;
            skills_in(&files, "", &d.file_name().unwrap_or_default().to_string_lossy(), |p| d.join(p).display().to_string())
        }
    };
    some(v, &match s {
        Source::Git { owner, repo, path, .. } => format!("{owner}/{repo}{}{path}", if path.is_empty() { "" } else { "/" }),
        Source::Url(u) => u.clone(),
        Source::Folder(d) => d.display().to_string(),
    })
}

/// Those among files that are at hand already.
pub fn among(files: &BTreeMap<String, Vec<u8>>, from: &str) -> Vec<Found> {
    skills_in(files, "", "skill", |_| from.to_string())
}

fn some(v: Vec<Found>, place: &str) -> Result<Vec<Found>, String> {
    if v.is_empty() { Err(format!("there is no skill in {place}: a skill is a folder with a SKILL.md that says what it is for")) } else { Ok(v) }
}

fn gather(base: &Path, d: &Path, depth: usize, out: &mut BTreeMap<String, Vec<u8>>, room: &mut u64) -> Result<(), String> {
    for e in std::fs::read_dir(d).map_err(|e| format!("{}: {e}", d.display()))?.flatten() {
        let p = e.path();
        let n = e.file_name().to_string_lossy().into_owned();
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        if m.is_dir() && depth < 8 && n != ".git" && n != "node_modules" {
            gather(base, &p, depth + 1, out, room)?;
        } else if m.is_file() && m.len() <= FILE {
            *room = room.checked_sub(m.len()).ok_or("that is too much for skills: name the skill's own folder")?;
            if let Ok(b) = std::fs::read(&p) {
                out.insert(p.strip_prefix(base).unwrap_or(&p).to_string_lossy().into_owned(), b);
            }
        }
    }
    Ok(())
}

struct Unpacked {
    files: BTreeMap<String, Vec<u8>>,
    commit: Option<String>,
}

/// A place inside an archive, if it is one: no way up, no root, nothing odd.
fn inside(p: &str) -> Option<String> {
    let parts: Option<Vec<String>> = Path::new(p).components().filter(|c| *c != Component::CurDir).map(|c| match c {
        Component::Normal(n) => n.to_str().filter(|n| !n.chars().any(char::is_control)).map(String::from),
        _ => None,
    }).collect();
    parts.filter(|v| !v.is_empty()).map(|v| v.join("/"))
}

/// A tar archive's plain files. Links, devices and ways out are left where they are.
fn unpack(mut r: impl Read) -> Result<Unpacked, String> {
    let bad = |e: std::io::Error| format!("the download is broken: {e}");
    let mut out = Unpacked { files: BTreeMap::new(), commit: None };
    let (mut long, mut size_is): (Option<String>, Option<u64>) = (None, None);
    let mut total = 0u64;
    let mut head = [0u8; 512];
    loop {
        if let Err(e) = r.read_exact(&mut head) {
            return if out.files.is_empty() { Err(bad(e)) } else { Err("the download ended too early".into()) };
        }
        if head.iter().all(|b| *b == 0) {
            return Ok(out);
        }
        let sum: u64 = head.iter().enumerate().map(|(i, b)| if (148..156).contains(&i) { 32 } else { u64::from(*b) }).sum();
        let field = |a: usize, b: usize| String::from_utf8_lossy(head[a..b].split(|c| *c == 0).next().unwrap_or(&[])).into_owned();
        let octal = |a: usize, b: usize| u64::from_str_radix(field(a, b).trim(), 8).ok();
        if octal(148, 156) != Some(sum) {
            return Err("the download is broken".into());
        }
        let said = octal(124, 136).ok_or("the download is broken")?;
        let kind = head[156];
        let size = if matches!(kind, b'x' | b'g' | b'L' | b'K') { said } else { size_is.take().unwrap_or(said) };
        total = total.saturating_add(size);
        if total > UNPACKED || out.files.len() > 60_000 {
            return Err("that is far too much for skills: name the skill's own project".into());
        }
        let pad = (512 - size % 512) % 512;
        let mut body = vec![];
        let keep = matches!(kind, b'0' | 0 | b'x' | b'g' | b'L') && size <= FILE;
        let mut part = r.by_ref().take(size + pad);
        if keep { part.read_to_end(&mut body).map_err(bad)?; } else { std::io::copy(&mut part, &mut std::io::sink()).map_err(bad)?; }
        if keep && (body.len() as u64) < size {
            return Err("the download ended too early".into());
        }
        body.truncate(size as usize);
        match kind {
            b'x' | b'g' => {
                for (k, v) in pax(&body) {
                    match (kind, k.as_str()) {
                        (b'x', "path") => long = Some(v),
                        (b'x', "size") => size_is = v.parse().ok(),
                        (b'g', "comment") if v.len() == 40 && v.chars().all(|c| c.is_ascii_hexdigit()) => out.commit = Some(v),
                        _ => {}
                    }
                }
            }
            b'L' => long = Some(String::from_utf8_lossy(body.split(|c| *c == 0).next().unwrap_or(&[])).into_owned()),
            _ => {
                let short = || match field(345, 500) { p if p.is_empty() || &head[257..262] != b"ustar" => field(0, 100), p => format!("{p}/{}", field(0, 100)) };
                let name = long.take().unwrap_or_else(short);
                if let Some(p) = inside(&name).filter(|_| keep && !name.ends_with('/')) {
                    out.files.insert(p, body);
                }
            }
        }
    }
}

/// "30 path=a/b\n…": the lengths count themselves.
fn pax(b: &[u8]) -> Vec<(String, String)> {
    let mut v = vec![];
    let mut at = 0;
    while let Some(sp) = b[at..].iter().position(|c| *c == b' ') {
        let Some(n) = std::str::from_utf8(&b[at..at + sp]).ok().and_then(|n| n.parse::<usize>().ok()).filter(|n| *n > sp + 1 && at + n <= b.len()) else { break };
        let line = String::from_utf8_lossy(&b[at + sp + 1..at + n]).into_owned();
        if let Some((k, val)) = line.trim_end_matches('\n').split_once('=') {
            v.push((k.to_string(), val.to_string()));
        }
        at += n;
        if at >= b.len() {
            break;
        }
    }
    v
}

/// The skills among `files` (under `path`): each folder with a SKILL.md, with everything in it.
fn skills_in(files: &BTreeMap<String, Vec<u8>>, path: &str, whole: &str, from: impl Fn(&str) -> String) -> Vec<Found> {
    let under = |d: &str| path.is_empty() || d == path || d.starts_with(&format!("{path}/"));
    let homes: Vec<&str> = files.keys().filter_map(|p| match p.rsplit_once('/') {
        Some((d, f)) if f.eq_ignore_ascii_case("SKILL.md") => Some(d),
        None if p.eq_ignore_ascii_case("SKILL.md") => Some(""),
        _ => None,
    }).collect();
    let mut v: Vec<Found> = vec![];
    for h in homes.iter().filter(|d| under(d)) {
        let pre = if h.is_empty() { String::new() } else { format!("{h}/") };
        let mut own: BTreeMap<String, Vec<u8>> = files.iter().filter_map(|(p, b)| Some((p.strip_prefix(&pre)?.to_string(), b.clone()))).collect();
        // (a project that is one skill at its top, and has more below: those are others)
        own.retain(|p, _| !homes.iter().any(|o| *o != *h && o.starts_with(&pre) && format!("{pre}{p}").starts_with(&format!("{o}/")))
            && !p.split('/').any(|n| n.starts_with('.') || n == "node_modules" || n == "__pycache__"));
        let Some(key) = own.keys().find(|k| k.eq_ignore_ascii_case("SKILL.md")).cloned() else { continue };
        let text = String::from_utf8_lossy(&own.remove(&key).unwrap_or_default()).into_owned();
        let Ok(k) = Skill::made(h.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or(whole), &text, super::From::Yours, None) else { continue };
        let size: u64 = own.values().map(|b| b.len() as u64).sum();
        let mut risks = risk::of(&text);
        for (p, b) in own.iter().filter(|(_, b)| !b.contains(&0)) {
            for r in risk::of(&String::from_utf8_lossy(b)) {
                risks.push(risk::Risk { what: format!("{p}: {}", r.what), grave: r.grave });
            }
        }
        let scripts = own.keys().filter(|p| [".sh", ".py", ".js", ".mjs", ".ts", ".rb", ".pl", ".ps1"].iter().any(|e| p.ends_with(e))).count();
        if scripts > 0 {
            risks.push(risk::Risk { what: format!("it brings {scripts} program{} of its own, run only when a job uses {}", if scripts == 1 { "" } else { "s" }, if scripts == 1 { "it" } else { "them" }), grave: false });
        }
        if own.len() > FILES || size > SKILL {
            risks.push(risk::Risk { what: format!("it is very big: {} files", own.len()), grave: false });
            own.clear();
        }
        own.insert("SKILL.md".into(), risk::visible(&text).into_bytes());
        // (the same one, put there for several programs: the one with the most to it)
        if let Some(i) = v.iter().position(|f| f.name == k.name && f.files.get("SKILL.md") == own.get("SKILL.md")) {
            if v[i].files.len() >= own.len() {
                continue;
            }
            v.remove(i);
        }
        risks.sort_by_key(|r| !r.grave);
        let (top, _) = front::split(&text);
        let license = top.get("license").cloned().filter(|l| l.len() < 60 && !l.contains("LICENSE")).or_else(|| license(own.iter().chain(files.iter()))).unwrap_or_default();
        v.push(Found { name: k.name, title: k.title, about: k.about, license, files: own, risks, from: from(h) });
    }
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// What the licence beside it (or at the project's top) is.
fn license<'a>(files: impl Iterator<Item = (&'a String, &'a Vec<u8>)>) -> Option<String> {
    let t = files.filter(|(p, _)| !p.contains('/') && p.to_uppercase().starts_with("LICEN")).map(|(_, b)| String::from_utf8_lossy(b).into_owned()).next()?;
    let has = |w: &str| t.contains(w);
    Some(if has("Apache License") { "Apache-2.0" } else if has("Attribution-ShareAlike") { "CC-BY-SA" } else if has("Permission is hereby granted, free of charge") { "MIT" }
        else if has("GNU AFFERO") { "AGPL" } else if has("GNU GENERAL PUBLIC") { "GPL" } else if has("Redistribution and use in source and binary") { "BSD" } else if has("All rights reserved") { "all rights reserved" } else { return None }.into())
}

const ORIGIN: &str = ".from";

/// Where one that was let in came from.
pub fn origin(home: &Path) -> Option<String> {
    std::fs::read_to_string(home.join(ORIGIN)).ok().map(|s| s.lines().next().unwrap_or("").trim().to_string()).filter(|s| !s.is_empty())
}

/// Let it in: its folder appears whole or not at all; one that was there before goes to what is kept for a month.
pub fn put(dir: &Path, f: &Found) -> Result<PathBuf, String> {
    if !valid(&f.name) {
        return Err(format!("{} isn't a name", f.name));
    }
    let to = dir.join(&f.name);
    let half = dir.join(format!(".{}-{}", f.name, std::process::id()));
    let write = || -> std::io::Result<()> {
        let _ = std::fs::remove_dir_all(&half);
        std::fs::create_dir_all(&half)?;
        for (p, b) in &f.files {
            let Some(p) = inside(p) else { continue };
            let at = half.join(p);
            std::fs::create_dir_all(at.parent().unwrap_or(&half))?;
            std::fs::write(&at, b)?;
            #[cfg(unix)]
            if b.starts_with(b"#!") {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755))?;
            }
        }
        std::fs::write(half.join(ORIGIN), format!("{}\n", f.from))
    };
    let done = write().and_then(|()| {
        if to.symlink_metadata().is_ok() {
            out(&to)?;
        }
        std::fs::rename(&half, &to)
    });
    if let Err(e) = done {
        let _ = std::fs::remove_dir_all(&half);
        return Err(format!("{} can't be put in {}: {e}", f.name, dir.display()));
    }
    // (a loose file of the same name would stand beside it)
    let loose = dir.join(format!("{}.md", f.name));
    if loose.is_file() {
        let _ = out(&loose);
    }
    Ok(to)
}

/// Take one away. It is kept for a month, like anything else that Chuck deletes.
fn out(p: &Path) -> std::io::Result<()> {
    use chuck_store::kept::{How, Keeper};
    let never = std::time::SystemTime::now() + Duration::from_secs(86_400 * 365);
    let k = Keeper::new(&format!("remove the skill {}", p.file_stem().unwrap_or_default().to_string_lossy()), None, never);
    if let Some(Err(e)) = k.as_ref().map(|k| k.take(p, How::Gone)) {
        return Err(std::io::Error::other(format!("no copy of {} can be kept, so it stays", e.0.display())));
    }
    if p.symlink_metadata()?.is_dir() { std::fs::remove_dir_all(p)? } else { std::fs::remove_file(p)? }
    k.map(Keeper::settle);
    Ok(())
}

/// Remove one of the user's.
pub fn remove(k: &Skill) -> Result<(), String> {
    let p = match (k.from, &k.file) {
        (super::From::Yours, Some(f)) => k.home().unwrap_or(f).to_path_buf(),
        (super::From::Chuck, _) => return Err(format!("{} comes with Chuck: switch it off instead", k.name)),
        (from, f) => return Err(format!("{} is {}: {}", k.name, from.says(), f.as_ref().map(|f| f.display().to_string()).unwrap_or_default())),
    };
    out(&p).map_err(|e| format!("{} can't be removed: {e}", k.name))
}

#[cfg(test)]
#[path = "get_tests.rs"]
mod tests;
