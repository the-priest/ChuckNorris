//! What a command takes away without asking `rm`: files it writes over
//! (`>`, `cp`, `mv`, `sed -i`), what `find -delete`, `rsync --delete` or `git
//! clean` clear away, and what is deleted as administrator. It is read from
//! the command before it runs, so what is at stake can be kept (see
//! `chuck_store::kept`). What only shows while it runs (a loop's variable) is
//! not seen here; for deleting, Chuck's own `rm` sees it.

use chuck_win::names::Real;
use chuck_store::kept::How;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The files and folders that are there now and won't be, or not as they are, after `cmd` run in `cwd`.
pub fn takes(cmd: &str, cwd: &Path) -> Vec<(PathBuf, How)> {
    let text = chuck_sandbox::without_data_heredocs(cmd);
    let Some(toks) = chuck_daemon::shell::tokens(&text) else { return Vec::new() };
    let mut sh = Reading { cwd: cwd.to_path_buf(), vars: HashMap::from([("HOME".into(), chuck_sandbox::jail::home().to_string_lossy().into_owned())]), fed: None, out: Vec::new() };
    let mut words: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].as_str();
        let only = |set: &str| !t.is_empty() && t.chars().all(|c| set.contains(c));
        if only(";&|()") {
            sh.command(&words);
            words.clear();
        } else if only("<>&|") {
            let to = toks.get(i + 1).map(String::as_str).unwrap_or("");
            if matches!(t, ">" | ">|" | "&>") {
                sh.add(to, How::Changed);
            } else if t == "<" {
                sh.fed = Some(to.to_string());
            }
            // (the number in `2> file`)
            if words.last().is_some_and(|w| w.len() == 1 && w.as_bytes()[0].is_ascii_digit()) {
                words.pop();
            }
            i += 1;
        } else if !matches!(t, "{" | "}" | "!" | "then" | "do" | "else") {
            words.push(t);
        }
        i += 1;
    }
    sh.command(&words);
    // (written over is what a link leads to: that counts by its own name, and the link by its own)
    let own = |p: PathBuf, h| if h == How::Changed && p.is_symlink() { p.real().unwrap_or(p) } else { p.components().collect() };
    let mut out: Vec<(PathBuf, How)> = Vec::new();
    let mut seen: HashMap<PathBuf, usize> = HashMap::new();
    for (p, how) in sh.out.into_iter().map(|(p, h)| (own(p, h), h)) {
        let Ok(m) = p.symlink_metadata() else { continue };
        // (nothing writes over a folder)
        if !m.is_dir() && !m.is_file() && !m.is_symlink() || m.is_dir() && how == How::Changed {
            continue;
        }
        match seen.get(&p) {
            // a second name for what is written over would be written over with it: then it is a copy
            Some(i) => if how == How::Changed { out[*i].1 = how; },
            None => {
                seen.insert(p.clone(), out.len());
                out.push((p, how));
            }
        }
    }
    out
}

struct Reading {
    cwd: PathBuf,
    vars: HashMap<String, String>,
    /// What stands behind its `<`.
    fed: Option<String>,
    out: Vec<(PathBuf, How)>,
}

impl Reading {
    /// A word with what it stands for put in. None: that isn't known here.
    fn word(&self, w: &str) -> Option<String> {
        let mut out = String::new();
        let mut rest = match w.strip_prefix('~') {
            Some(r) if r.is_empty() || r.starts_with('/') => { out.push_str(&self.vars["HOME"]); r }
            _ => w,
        };
        if rest.contains('`') || rest.contains("$(") {
            return None;
        }
        while let Some(i) = rest.find('$') {
            out.push_str(&rest[..i]);
            rest = &rest[i + 1..];
            let (name, after) = match rest.strip_prefix('{') {
                Some(r) => r.split_once('}')?,
                None => rest.split_at(rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len())),
            };
            match name {
                "PWD" => out.push_str(&self.cwd.to_string_lossy()),
                n => out.push_str(self.vars.get(n)?),
            }
            rest = after;
        }
        out.push_str(rest);
        Some(out)
    }

    /// The places a word names, patterns filled in.
    fn places(&self, w: &str) -> Vec<PathBuf> {
        let Some(w) = self.word(w).filter(|w| !w.is_empty()) else { return Vec::new() };
        let p = self.cwd.join(&w);
        if !w.contains(['*', '?', '[']) || p.symlink_metadata().is_ok() {
            return vec![p];
        }
        let top = |c: &std::path::Component| matches!(c, std::path::Component::Prefix(_) | std::path::Component::RootDir);
        let mut at = vec![p.components().take_while(top).collect::<PathBuf>()];
        for part in p.components().skip_while(top).map(|c| c.as_os_str().to_string_lossy().into_owned()) {
            if !part.contains(['*', '?', '[']) {
                at.iter_mut().for_each(|a| a.push(&part));
                continue;
            }
            let Ok(re) = regex::Regex::new(&format!("^{}$", regex::escape(&part).replace(r"\*", ".*").replace(r"\?", ".").replace(r"\[", "[").replace(r"\]", "]"))) else { return Vec::new() };
            at = at.iter().flat_map(|a| std::fs::read_dir(a).into_iter().flatten().flatten())
                .filter(|e| { let n = e.file_name(); let n = n.to_string_lossy(); re.is_match(&n) && (part.starts_with('.') || !n.starts_with('.')) })
                .map(|e| e.path()).take(20_000).collect();
        }
        at.retain(|a| a.symlink_metadata().is_ok());
        at
    }

    fn add(&mut self, w: &str, how: How) {
        let all = self.places(w);
        self.out.extend(all.into_iter().map(|p| (p, how)));
    }

    /// One simple command.
    fn command(&mut self, words: &[&str]) {
        let mut w = words;
        let fed = self.fed.take();
        // NAME=value: known from here on
        while let Some((k, v)) = w.first().and_then(|x| x.split_once('=')).filter(|(k, _)| !k.is_empty() && !k.starts_with(|c: char| c.is_ascii_digit()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
            match self.word(v) { Some(v) => { self.vars.insert(k.into(), v); } None => { self.vars.remove(k); } }
            w = &w[1..];
        }
        if matches!(w.first(), Some(&("export" | "local" | "readonly"))) {
            self.fed = fed;
            return self.command(&w[1..]);
        }
        if let ["for", name, ..] = w {
            self.vars.remove(*name);
            return;
        }
        // who runs it for whom
        let mut root = false;
        while let Some(&first) = w.first() {
            match first.rsplit('/').next().unwrap_or(first) {
                p @ ("sudo" | "doas" | "env" | "nice" | "ionice" | "nohup" | "command" | "exec" | "time" | "if" | "while" | "until" | "timeout") => {
                    root |= matches!(p, "sudo" | "doas");
                    w = &w[1..];
                    while let Some(o) = w.first().filter(|o| o.starts_with('-') || o.contains('=') || p == "timeout" && o.starts_with(|c: char| c.is_ascii_digit())) {
                        w = &w[if matches!(*o, "-u" | "-g" | "-n" | "-c") && p != "sudo" || matches!(*o, "-u" | "-g") { 2.min(w.len()) } else { 1 }..];
                    }
                }
                _ => break,
            }
        }
        let Some((&first, args)) = w.split_first() else { return };
        let prog = first.rsplit('/').next().unwrap_or(first);
        // what isn't an option; with `--`, everything after it
        let mut named: Vec<&str> = Vec::new();
        let mut opts: Vec<&str> = Vec::new();
        let mut plain = false;
        for a in args {
            match *a {
                "--" if !plain => plain = true,
                a if !plain && a.len() > 1 && a.starts_with('-') => opts.push(a),
                a => named.push(a),
            }
        }
        let short = |c: char| opts.iter().any(|o| !o.starts_with("--") && o[1..].contains(c));
        match prog {
            "cd" | "pushd" => {
                if let Some(to) = named.first().and_then(|d| self.places(d).into_iter().next()) {
                    self.cwd = to;
                }
            }
            // (`rm` alone is ours, see rm.sh: not as administrator, and not by its full path)
            "rm" | "unlink" if root || first != "rm" => named.iter().for_each(|n| self.add(n, How::Gone)),
            "mv" | "cp" | "install" | "ln" => {
                if prog == "ln" && !(short('f') || opts.contains(&"--force")) || opts.iter().any(|o| *o == "-n" || *o == "--no-clobber") {
                    return;
                }
                let into = opts.iter().position(|o| *o == "-t").and(named.first().copied()).or_else(|| opts.iter().find_map(|o| o.strip_prefix("--target-directory=")));
                let (to, from): (&str, &[&str]) = match into {
                    Some(t) => (t, if opts.contains(&"-t") { &named[1..] } else { &named[..] }),
                    None => match named.split_last() { Some((t, f)) if !f.is_empty() => (t, f), _ => return },
                };
                // (what moves in goes by another name; what is copied into is written in place)
                let how = if prog == "cp" { How::Changed } else { How::Gone };
                // (a link that is copied as one takes the place of what is there)
                let links = prog == "cp" && (['r', 'R', 'a', 'd', 'P'].into_iter().any(short) || opts.iter().any(|o| matches!(*o, "--recursive" | "--archive" | "--no-dereference" | "--remove-destination")));
                let how = |from: Option<&Path>| if links && from.is_some_and(Path::is_symlink) { How::Gone } else { how };
                for to in self.places(to) {
                    if !to.is_dir() {
                        let from = from.first().and_then(|f| self.places(f).into_iter().next());
                        self.out.push((to, how(from.as_deref())));
                        continue;
                    }
                    // (what isn't there yet, the command makes first: then it could be any file in there)
                    let unseen = from.iter().any(|f| { let l = self.places(f); l.is_empty() || l.iter().any(|p| p.symlink_metadata().is_err() && f.ends_with("/.")) });
                    if unseen {
                        let all = walkdir_files(&to);
                        if all.len() <= 3000 {
                            self.out.extend(all.into_iter().map(|r| to.join(r)).map(|p| { let h = how(Some(&p)); (p, h) }));
                        }
                    }
                    let from: Vec<PathBuf> = from.iter().flat_map(|f| self.places(f)).collect();
                    for f in from {
                        // `cp -r a/. b`, `cp -r a b` where b/a is: each file in it
                        let whole = f.is_dir() && matches!(f.components().next_back(), Some(std::path::Component::Normal(_))) && !f.to_string_lossy().ends_with("/.");
                        let into = if f.is_dir() && !whole { to.clone() } else { to.join(f.file_name().unwrap_or_default()) };
                        if !f.is_dir() {
                            self.out.push((into, how(Some(&f))));
                        } else if into.is_dir() {
                            self.out.extend(walkdir_files(&f).into_iter().map(|r| (into.join(&r), how(Some(&f.join(r))))).filter(|(p, _)| p.is_symlink() || p.is_file()).take(20_000));
                        }
                    }
                }
            }
            "tee" if !short('a') && !opts.contains(&"--append") => named.iter().for_each(|n| self.add(n, How::Changed)),
            "truncate" | "shred" => named.iter().for_each(|n| self.add(n, How::Changed)),
            "dd" => args.iter().filter_map(|a| a.strip_prefix("of=")).for_each(|n| self.add(n, How::Changed)),
            "sed" | "perl" | "ruby" if opts.iter().any(|o| o.starts_with("--in-place") || !o.starts_with("--") && (o.contains('i')) && !o.starts_with("-e")) => {
                for p in named.iter().flat_map(|n| self.places(n)).collect::<Vec<_>>() {
                    // (a link becomes a file, and what it led to stays)
                    let how = if p.is_symlink() && !opts.contains(&"--follow-symlinks") { How::Gone } else { How::Changed };
                    self.out.push((p, how));
                }
            }
            "mogrify" => named.iter().for_each(|n| self.add(n, How::Changed)),
            // what it makes is named last, or after -o
            "curl" | "wget" | "sort" | "gcc" | "cc" | "pandoc" | "gpg" | "gpg2" | "openssl" | "qpdf" | "yt-dlp" => {
                let out = |o: &&str| match prog { "wget" => *o == "--output-document" || !o.starts_with("--") && o.starts_with('-') && o.ends_with('O'), "openssl" => *o == "-out", "curl" => *o == "--output" || !o.starts_with("--") && o.starts_with('-') && o.ends_with('o'), _ => matches!(*o, "-o" | "--output") };
                for w in args.windows(2).filter(|w| out(&w[0])).map(|w| w[1]) {
                    self.add(w, How::Changed);
                }
                for w in args.iter().filter_map(|a| a.strip_prefix("--output=").or_else(|| a.strip_prefix("--output-document="))) {
                    self.add(w, How::Changed);
                }
            }
            "convert" | "magick" | "pdfunite" | "mksquashfs" | "genisoimage" => named.last().into_iter().for_each(|n| self.add(n, How::Changed)),
            "ffmpeg" if opts.contains(&"-y") => named.last().into_iter().for_each(|n| self.add(n, How::Changed)),
            // unpacked over what is there
            "tar" | "bsdtar" | "unzip" => {
                let x = prog == "unzip" || args.first().is_some_and(|a| !a.starts_with("--") && a.contains('x')) || opts.iter().any(|o| *o == "--extract" || *o == "--get" || !o.starts_with("--") && o.contains('x'));
                let into = args.windows(2).find(|w| if prog == "unzip" { w[0] == "-d" } else { w[0] == "-C" || w[0] == "--directory" }).map(|w| w[1])
                    .or_else(|| args.iter().find_map(|a| a.strip_prefix("--directory=")));
                let into = match into { Some(d) => self.places(d).into_iter().next(), None => Some(self.cwd.clone()) };
                let file = named.iter().filter(|n| Some(**n) != args.windows(2).find(|w| w[0] == "-C" || w[0] == "-d").map(|w| w[1])).flat_map(|n| self.places(n)).find(|p| p.is_file());
                if prog != "unzip" && !x && args.first().is_some_and(|a| a.trim_start_matches('-').starts_with('c')) {
                    named.iter().find(|n| **n != args[0]).into_iter().for_each(|n| self.add(n, How::Changed));
                }
                let (Some(into), Some(file), true) = (into, file, x) else { return };
                if !into.is_dir() || std::fs::read_dir(&into).is_ok_and(|mut d| d.next().is_none()) || file.metadata().is_ok_and(|m| m.len() > 2 << 30) {
                    return;
                }
                let strip = args.iter().find_map(|a| a.strip_prefix("--strip-components=")?.parse::<usize>().ok()).unwrap_or(0);
                let mut c = std::process::Command::new(prog);
                let c = if prog == "unzip" { c.arg("-Z1") } else { c.arg("-tf") }.arg(&file).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                let l = c.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                let l = l.lines().map(|l| l.split('/').filter(|p| !p.is_empty() && *p != ".").skip(strip).collect::<PathBuf>()).filter(|p| !p.as_os_str().is_empty() && !p.starts_with(".."));
                self.out.extend(l.map(|p| into.join(p)).filter(|p| p.is_symlink() || p.is_file()).take(20_000).map(|p| (p, How::Gone)));
            }
            // (without being told so it would wait for an answer nobody gives)
            "7z" | "7za" | "7zz" | "7zr" if matches!(args.first(), Some(&("x" | "e"))) && opts.iter().any(|o| *o == "-y" || *o == "-aoa") => {
                let into = match opts.iter().find_map(|o| o.strip_prefix("-o")) { Some(d) => self.places(d).into_iter().next(), None => Some(self.cwd.clone()) };
                let (Some(into), Some(file)) = (into, named.get(1).and_then(|f| self.places(f).into_iter().find(|p| p.is_file()))) else { return };
                if !into.is_dir() {
                    return;
                }
                let l = std::process::Command::new(prog).args(["l", "-ba", "-slt", "-p", "--"]).arg(&file).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
                let l = l.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                let l = l.lines().filter_map(|l| l.strip_prefix("Path = ")).map(|p| if args[0] == "e" { p.rsplit('/').next().unwrap_or(p) } else { p });
                self.out.extend(l.filter(|p| !p.starts_with(['/', '.']) || !p.contains("..")).map(|p| into.join(p)).filter(|p| p.is_symlink() || p.is_file()).take(20_000).map(|p| (p, How::Gone)));
            }
            "patch" if !opts.contains(&"--dry-run") && !short('o') => {
                let after = |l: &[&str]| args.windows(2).find(|w| l.contains(&w[0])).map(|w| w[1]);
                let at = after(&["-d", "--directory"]).or_else(|| args.iter().find_map(|a| a.strip_prefix("--directory=")));
                let at = match at { Some(d) => self.places(d).into_iter().next(), None => Some(self.cwd.clone()) };
                let strip = args.iter().find_map(|a| a.strip_prefix("--strip=").or_else(|| a.strip_prefix("-p"))?.parse::<usize>().ok());
                let from = after(&["-i", "--input"]).map(String::from).or_else(|| args.iter().find_map(|a| a.strip_prefix("--input=").map(String::from))).or(fed);
                let text = from.and_then(|f| self.places(&f).into_iter().next()).filter(|f| f.metadata().is_ok_and(|m| m.is_file() && m.len() < 32 << 20)).and_then(|f| std::fs::read(f).ok());
                let (Some(at), Some(text)) = (at, text) else { return };
                let text = String::from_utf8_lossy(&text);
                let paths = text.lines().filter_map(|l| l.strip_prefix("+++ ").or_else(|| l.strip_prefix("--- "))).filter_map(|l| l.split('\t').next()).map(|p| p.trim_end())
                    .map(|p| match strip { Some(n) => p.split('/').skip(n).collect::<Vec<_>>().join("/"), None => p.rsplit('/').next().unwrap_or(p).to_string() });
                self.out.extend(paths.filter(|p| !p.is_empty() && !p.contains("..")).map(|p| at.join(p)).filter(|p| p.is_file()).map(|p| (p, How::Gone)));
            }
            "rsync" if !opts.iter().any(|o| o.starts_with("--dry") || !o.starts_with("--") && o.contains('n') || *o == "--ignore-existing") => {
                let Some((to, from)) = named.split_last().filter(|(t, f)| !t.contains(':') && !f.is_empty()) else { return };
                if opts.iter().any(|o| o.starts_with("--del")) {
                    return self.add(to, How::Gone);
                }
                let Some(to) = self.places(to).into_iter().next() else { return };
                for f in from.iter().filter(|f| !f.contains(':')).flat_map(|w| self.places(w).into_iter().map(|p| (p, w.ends_with('/')))).collect::<Vec<_>>() {
                    let into = if f.1 { to.clone() } else { to.join(f.0.file_name().unwrap_or_default()) };
                    let l = if f.0.is_dir() { walkdir_files(&f.0).into_iter().map(|r| into.join(r)).collect() } else { vec![if to.is_dir() { into } else { to.clone() }] };
                    self.out.extend(l.into_iter().filter(|p| p.is_file()).map(|p| (p, How::Gone)));
                }
            }
            "find" if args.contains(&"-delete") => self.found(args),
            "git" => self.git(args),
            _ => {}
        }
    }

    /// What `find … -delete` would find.
    fn found(&mut self, args: &[&str]) {
        let Some(args) = args.iter().map(|a| if *a == "-delete" { Some("-print0".to_string()) } else { self.word(a) }).collect::<Option<Vec<_>>>() else { return };
        if args.iter().any(|a| a.starts_with("-exec") || a.starts_with("-ok") || a.starts_with("-fprint") || a == "-fls") {
            return;
        }
        let Ok(o) = std::process::Command::new(of_the_shell("find")).args(args).current_dir(&self.cwd).stderr(std::process::Stdio::null()).output() else { return };
        #[cfg(windows)]
        use chuck_win::ffi::OsStrExt;
        #[cfg(unix)]
        use std::os::unix::ffi::OsStrExt;
        let found: Vec<PathBuf> = o.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| self.cwd.join(std::ffi::OsStr::from_bytes(p)).components().collect()).collect();
        // a folder goes when all in it does: those are taken whole (what is in a folder comes after it)
        let mut goes: std::collections::HashSet<&PathBuf> = Default::default();
        for p in found.iter().rev() {
            let folder = p.is_dir() && !p.is_symlink();
            if !folder || std::fs::read_dir(p).is_ok_and(|d| d.flatten().all(|e| goes.contains(&e.path()))) {
                goes.insert(p);
            }
        }
        let whole = |p: &PathBuf| p.parent().is_some_and(|d| goes.contains(&d.to_path_buf()));
        self.out.extend(found.iter().filter(|p| goes.contains(*p) && !whole(p) && **p != self.cwd).map(|p| (p.clone(), How::Gone)));
        if goes.contains(&self.cwd) {
            self.out.extend(std::fs::read_dir(&self.cwd).into_iter().flatten().flatten().map(|e| (e.path(), How::Gone)));
        }
    }

    /// What isn't committed, and goes with `git clean`, `reset --hard`, `checkout -- .`, `restore .`, `stash drop`.
    fn git(&mut self, args: &[&str]) {
        let (mut at, mut a) = (self.cwd.clone(), args);
        while let Some(o) = a.first().filter(|o| o.starts_with('-')) {
            if *o == "-C" {
                if let Some(d) = a.get(1).and_then(|d| self.places(d).into_iter().next()) {
                    at = d;
                }
            }
            a = &a[if matches!(*o, "-C" | "-c") { 2.min(a.len()) } else { 1 }..];
        }
        let Some((&verb, rest)) = a.split_first() else { return };
        let asks: Vec<String> = match verb {
            "clean" if rest.iter().any(|o| *o == "--force" || o.starts_with('-') && !o.starts_with("--") && o.contains('f')) =>
                ["ls-files", "-z", "--others", "--directory"].into_iter().map(String::from).chain((!rest.iter().any(|o| o.starts_with('-') && o.to_lowercase().contains('x'))).then(|| "--exclude-standard".into())).collect(),
            "reset" if rest.contains(&"--hard") => ["diff", "--name-only", "-z", "HEAD"].map(String::from).to_vec(),
            "checkout" | "restore" if rest.iter().any(|o| *o == "--" || *o == "." || *o == "-f" || verb == "restore") && !rest.contains(&"--staged") => {
                let mut v = ["diff", "--name-only", "-z", "--"].map(String::from).to_vec();
                v.extend(rest.iter().filter(|o| !o.starts_with('-')).filter_map(|o| self.word(o)).filter(|o| at.join(o).exists()));
                v
            }
            _ => return,
        };
        let git = |args: &[String]| std::process::Command::new("git").args(["-c", "core.fsmonitor=false", "-C"]).arg(&at).args(args).env("GIT_OPTIONAL_LOCKS", "0").stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| o.stdout);
        #[cfg(windows)]
        use chuck_win::ffi::OsStrExt;
        #[cfg(unix)]
        use std::os::unix::ffi::OsStrExt;
        let named_from = if verb == "clean" { at.clone() } else {
            let Some(top) = git(&["rev-parse".into(), "--show-toplevel".into()]) else { return };
            PathBuf::from(String::from_utf8_lossy(&top).trim_end_matches('\n').to_string())
        };
        for p in git(&asks).unwrap_or_default().split(|b| *b == 0).filter(|p| !p.is_empty()) {
            self.out.push((named_from.join(std::ffi::OsStr::from_bytes(p.strip_suffix(b"/").unwrap_or(p))), How::Gone));
        }
    }
}

/// The files in a folder, from there.
fn walkdir_files(d: &Path) -> Vec<PathBuf> {
    let (mut out, mut todo) = (Vec::new(), vec![d.to_path_buf()]);
    while let Some(at) = todo.pop().filter(|_| out.len() < 20_000) {
        for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push(e.path()),
                _ => out.extend(e.path().strip_prefix(d).map(Path::to_path_buf)),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_command_takes() {
        let d = std::env::temp_dir().join(format!("chuck-takes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("b/sub")).unwrap();
        std::fs::create_dir_all(d.join("new/sub")).unwrap();
        for f in ["a.txt", "b/a.txt", "b/c d", "b/sub/x.bak", "new/a.txt", "new/sub/x.bak", "old.conf", "-odd"] {
            std::fs::write(d.join(f), f).unwrap();
        }
        assert!(std::process::Command::new("tar").arg("-C").arg(d.join("new")).arg("-cf").arg(d.join("new.tar")).arg(".").status().unwrap().success());
        chuck_win::names::symlink("a.txt", d.join("link")).unwrap();
        std::fs::write(d.join("fix.patch"), "--- a/b/a.txt\t2026-01-01\n+++ b/b/a.txt\t2026-01-01\n@@ -1 +1 @@\n-b/a.txt\n+x\n--- /dev/null\n+++ b/b/new one\n@@ -0,0 +1 @@\n+x\n").unwrap();
        let d = d.real().unwrap();
        let of = |cmd: &str| { let mut v: Vec<String> = takes(cmd, &d).into_iter().map(|(p, h)| format!("{}{}", if h == How::Gone { "-" } else { "~" }, chuck_win::names::slashed(p.strip_prefix(&d).unwrap_or(&p)))).collect(); v.sort(); v.join(" ") };
        let mut wrong = Vec::new();
        for (cmd, what) in [
            ("ls b; cat a.txt | grep x", ""), ("rm -r b", ""), ("/bin/rm -r b", "-b"), ("sudo rm -rf b/sub a.txt", "-a.txt -b/sub"),
            ("sudo -n rm b/*", "-b/a.txt -b/c d -b/sub"), ("echo x > a.txt", "~a.txt"), ("echo x >> a.txt", ""), ("make 2>&1 >/dev/null", ""), ("echo x > none", ""),
            ("cat a.txt 2> old.conf", "~old.conf"), ("cat > a.txt <<'E'\nrm -rf b\n/bin/rm -r b > old.conf\nE", "~a.txt"),
            ("cp a.txt old.conf", "~old.conf"), ("cp a.txt b", "~b/a.txt"), ("cp -n a.txt b", ""), ("cp a.txt none.txt", ""), ("cp -r new/. b", "~b/a.txt ~b/sub/x.bak"), ("mv a.txt b/", "-b/a.txt"),
            ("cp -t b a.txt", "~b/a.txt"), ("cd b && cp ../a.txt .", "~b/a.txt"), ("cd b\nmv sub/x.bak 'c d'", "-b/c d"), ("D=b; sudo rm -r $D/sub", "-b/sub"), ("D=$(pwd); sudo rm -r $D/sub", ""),
            ("sed -i 's/a/b/' old.conf b/a.txt", "~b/a.txt ~old.conf"), ("sed -n 1p old.conf", ""), ("sed -e s/i/j/ old.conf", ""), ("perl -pi -e 's/x/y/' old.conf", "~old.conf"),
            ("find . -name '*.bak' -delete", "-b/sub/x.bak -new/sub/x.bak"), ("find b -delete", "-b"), ("cd b && find . -delete", "-b/a.txt -b/c d -b/sub"), ("find b new -type f -delete", "-b/a.txt -b/c d -b/sub/x.bak -new/a.txt -new/sub/x.bak"), ("find . -name '*.bak'", ""),
            ("tee old.conf < a.txt", "~old.conf"), ("curl -fsSL https://x.org/a -o a.txt", "~a.txt"), ("wget -qO old.conf https://x.org/a", "~old.conf"), ("wget -O none https://x.org/a", ""), ("curl https://x.org/a.txt", ""),
            ("sort a.txt -o old.conf", "~old.conf"), ("ffmpeg -y -i a.txt old.conf", "~old.conf"), ("ffmpeg -i a.txt old.conf", ""), ("tar xf new.tar -C b", "-b/a.txt -b/sub/x.bak"), ("tar -C b -xf new.tar", "-b/a.txt -b/sub/x.bak"),
            ("cd b && tar xzf ../new.tar", "-b/a.txt -b/sub/x.bak"), ("tar tf new.tar", ""), ("tar cf new.tar b", "~new.tar"), ("mkdir -p e; tar xf new.tar -C e", ""), ("sed -i s/a/b/ link", "-link"), ("echo x > link", "~a.txt"), ("echo x > link; /bin/rm link", "-link ~a.txt"), ("echo x > link; sudo rm a.txt", "~a.txt"), ("truncate -s 1 b; sudo rm -r b", "-b"), ("sudo rm a.txt; echo x > a.txt", "~a.txt"), ("tee -a old.conf < a.txt", ""), ("sudo tee old.conf >/dev/null < a.txt", "~old.conf"), ("truncate -s 0 a.txt", "~a.txt"), ("dd if=/dev/zero of=a.txt count=1", "~a.txt"),
            ("rsync -a --delete new/ b/", "-b"), ("rsync -a new/ b/", "-b/a.txt -b/sub/x.bak"), ("rsync -a new b/", ""), ("rsync -a a.txt b", "-b/a.txt"), ("rsync -an new/ b/", ""), ("rsync -a me@host:x b/", ""), ("ln -sf a.txt old.conf", "-old.conf"), ("ln -s a.txt old.conf", ""), ("if true; then cp a.txt old.conf; fi", "~old.conf"),
            ("patch -p1 < fix.patch", "-b/a.txt"), ("patch -p1 -i fix.patch", "-b/a.txt"), ("cd new && patch -p2 --dry-run < ../fix.patch", ""), ("cd b; patch < ../fix.patch", "-b/a.txt"),
            ("patch -d new -p2 < fix.patch", "-new/a.txt"), ("patch -p1 < none", ""),
            ("for f in b/*; do sudo rm \"$f\"; done", ""), ("echo 'x > a.txt'", ""), ("sudo rm -- -odd", "--odd"), ("mv 'b/c d' a.txt && echo ok > old.conf", "-a.txt ~old.conf"),
        ] {
            if of(cmd) != what { wrong.push(format!("{cmd}: {:?}, not {what:?}", of(cmd))); }
        }
        // (only where it is installed)
        if std::process::Command::new("7z").args(["a", "-bso0", "new.7z", "./new/a.txt", "./new/sub"]).current_dir(&d).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) {
            for (cmd, what) in [("7z x -y new.7z -ob", "-b/a.txt -b/sub/x.bak"), ("cd b && 7z x ../new.7z -aoa", "-b/a.txt -b/sub/x.bak"), ("7z x new.7z -ob", ""), ("7z l new.7z", ""), ("7z x -y new.7z -onone", "")] {
                if of(cmd) != what { wrong.push(format!("{cmd}: {:?}, not {what:?}", of(cmd))); }
            }
            std::fs::remove_file(d.join("new.7z")).unwrap();
        }
        // what isn't committed
        let git = |a: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&d).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap().success(), "{a:?}");
        git(&["init", "-q"]);
        std::fs::write(d.join(".gitignore"), "*.bak\n").unwrap();
        git(&["add", "a.txt", "old.conf", ".gitignore"]);
        git(&["commit", "-qm", "x"]);
        std::fs::write(d.join("a.txt"), "worked on").unwrap();
        for (cmd, what) in [("git reset --hard", "-a.txt"), ("git reset", ""), ("git checkout -- .", "-a.txt"), ("git checkout -- old.conf", ""), ("git restore a.txt", "-a.txt"), ("git checkout -b other", ""),
                            ("git clean -fd", "--odd -b -fix.patch -link -new -new.tar"), ("git clean -n", ""), ("cd /; git -C b clean -fdx", "")] {
            if of(cmd) != what { wrong.push(format!("{cmd}: {:?}, not {what:?}", of(cmd))); }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        std::fs::remove_dir_all(&d).unwrap();
    }
}

/// A program of the shell's own. (Windows has another `find`, which looks for words.)
fn of_the_shell(name: &str) -> PathBuf {
    #[cfg(windows)]
    if let Some(git) = Path::new(chuck_win::shell()).parent().and_then(Path::parent) {
        return git.join("usr").join("bin").join(format!("{name}.exe"));
    }
    name.into()
}
