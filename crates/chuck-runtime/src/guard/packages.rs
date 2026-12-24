//! A package nobody has heard of. AIs make up names, and somebody registers
//! what they make up, with a program in it that runs as it is installed. So
//! before a new one goes on the computer, its index is asked: is it there,
//! since when, and is it one letter off one that everybody uses?

use super::out::{bare, parts, words};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Index {
    PyPi,
    Npm,
    Crates,
    Gems,
}

impl Index {
    pub fn name(self) -> &'static str {
        match self { Index::PyPi => "PyPI", Index::Npm => "npm", Index::Crates => "crates.io", Index::Gems => "RubyGems" }
    }
}

/// What an install is about: names given, or the list in a file.
#[derive(Debug, Default, PartialEq)]
pub struct Wanted {
    pub named: BTreeSet<(Index, String)>,
    /// Manifests it installs from.
    pub lists: BTreeSet<(Index, String)>,
}

/// A name on that index, if it is one (`./x`, `git+https://…`, `user/repo` aren't).
fn on(i: Index, w: &str) -> Option<String> {
    let w = w.trim_matches(|c| matches!(c, '\'' | '"' | ',')).trim();
    if w.is_empty() || w.starts_with(['.', '/', '~', '-', '$', '<', '>', '`']) || w.contains("://") || w.contains("+") && i != Index::Crates || w.contains('\\') || w.contains('$') {
        return None;
    }
    let n = match i {
        Index::PyPi => {
            let n = w.split(['=', '<', '>', '~', '!', ';', '[', '@', ' ', '(']).next()?;
            if n.ends_with(".whl") || n.ends_with(".gz") || n.ends_with(".zip") || n.contains('/') {
                return None;
            }
            // (`Foo.Bar_baz` and `foo-bar-baz` are one)
            n.to_lowercase().replace(['_', '.'], "-")
        }
        Index::Npm => {
            let (at, rest) = if let Some(r) = w.strip_prefix('@') { ("@", r) } else { ("", w) };
            let mut it = rest.split('@');
            let n = it.next()?;
            // (`x@npm:y` is y)
            if let Some(v) = it.next() {
                if let Some(real) = v.strip_prefix("npm:") {
                    return on(i, &format!("{real}{}", it.map(|v| format!("@{v}")).collect::<String>()));
                }
                if v.contains(':') || v.contains('/') {
                    return None;
                }
            }
            if n.contains('/') != (at == "@") || n.ends_with(".tgz") {
                return None;
            }
            format!("{at}{n}")
        }
        Index::Crates => w.split(['@', '+']).next()?.split('/').next()?.to_string(),
        Index::Gems => w.split(':').next()?.to_string(),
    };
    (n.len() > 1 && n.len() < 120 && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.@/".contains(c)) && n.contains(|c: char| c.is_ascii_alphabetic())).then_some(n)
}

/// The words after a command that aren't its options; None: it asks somewhere else than the usual index.
fn plain<'w>(args: &'w [String], takes: &[&str], elsewhere: &[&str]) -> Option<Vec<&'w str>> {
    let mut v = vec![];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let name = a.split('=').next().unwrap_or(a);
        if a.starts_with('-') && elsewhere.contains(&name) {
            return None;
        }
        if a.starts_with(['>', '<', '&', '2']) && a.contains(['>', '<']) {
            if a.trim_start_matches(['>', '<', '&', '1', '2']).is_empty() {
                it.next();
            }
        } else if a.starts_with('-') {
            if takes.contains(&a.as_str()) {
                it.next();
            }
        } else {
            v.push(a.as_str());
        }
    }
    Some(v)
}

/// What a script would install.
pub fn wanted(script: &str) -> Wanted {
    let mut w = Wanted::default();
    for (p, _) in parts(script) {
        let ws = bare(words(&p));
        let Some(first) = ws.first() else { continue };
        let prog = first.rsplit('/').next().unwrap_or("");
        let at = |i: usize| ws.get(i).map(String::as_str).unwrap_or("");
        let pip = |from: usize, w: &mut Wanted| {
            let rest = &ws[from.min(ws.len())..];
            let takes = ["-r", "--requirement", "-c", "--constraint", "-e", "--editable", "-t", "--target", "--prefix", "--root", "--python", "-p", "--platform", "--cache-dir", "--timeout", "--retries", "--proxy", "--group", "--extra", "--optional", "--package", "--python-version", "--report"];
            let Some(names) = plain(rest, &takes, &["-i", "--index-url", "--extra-index-url", "-f", "--find-links", "--no-index", "--index", "--default-index"]) else { return };
            w.named.extend(names.iter().filter_map(|n| on(Index::PyPi, n)).map(|n| (Index::PyPi, n)));
            let mut it = rest.iter();
            while let Some(a) = it.next() {
                if matches!(a.as_str(), "-r" | "--requirement") {
                    w.lists.extend(it.next().map(|f| (Index::PyPi, f.clone())));
                } else if let Some(f) = a.strip_prefix("--requirement=").or_else(|| a.strip_prefix("-r").filter(|f| !f.is_empty())) {
                    w.lists.insert((Index::PyPi, f.to_string()));
                }
            }
        };
        let npm_takes = ["--prefix", "-w", "--workspace", "-C", "--dir", "--cwd", "--filter", "-F", "--tag", "--cache", "--omit", "--include", "-p", "--package", "-c", "--call"];
        let npm = |from: usize, w: &mut Wanted, only_first: bool| {
            let Some(names) = plain(&ws[from.min(ws.len())..], &npm_takes, &["--registry"]) else { return false };
            let v: Vec<(Index, String)> = names.iter().take(if only_first { 1 } else { 99 }).filter_map(|n| on(Index::Npm, n)).map(|n| (Index::Npm, n)).collect();
            let any = !names.is_empty();
            w.named.extend(v);
            any
        };
        // (`npx -p x y`: x)
        let extra = |w: &mut Wanted| {
            let mut it = ws.iter();
            while let Some(a) = it.next() {
                if matches!(a.as_str(), "-p" | "--package") {
                    w.named.extend(it.next().and_then(|n| on(Index::Npm, n)).map(|n| (Index::Npm, n)));
                }
            }
        };
        match prog {
            "pip" | "pip3" | "pipx" if at(1) == "install" || prog == "pipx" && matches!(at(1), "run" | "inject") => {
                if prog == "pipx" && at(1) == "run" {
                    w.named.extend(plain(&ws[2..], &["--python", "--pip-args"], &["--spec", "--index-url"]).and_then(|v| on(Index::PyPi, v.first()?)).map(|n| (Index::PyPi, n)));
                } else {
                    pip(2, &mut w);
                }
            }
            p if p.starts_with("python") && at(1) == "-m" && at(2) == "pip" && at(3) == "install" => pip(4, &mut w),
            "uv" => match (at(1), at(2)) {
                ("add", _) => pip(2, &mut w),
                ("pip" | "tool", "install") | ("tool", "run") => pip(3, &mut w),
                ("sync" | "run" | "lock", _) => {
                    w.lists.insert((Index::PyPi, "pyproject.toml".into()));
                    let mut it = ws.iter();
                    while let Some(a) = it.next() {
                        if a == "--with" {
                            w.named.extend(it.next().into_iter().flat_map(|n| n.split(',')).filter_map(|n| on(Index::PyPi, n)).map(|n| (Index::PyPi, n)));
                        }
                    }
                }
                _ => {}
            },
            "uvx" => w.named.extend(plain(&ws[1..], &["--python", "-p", "--with"], &["--from", "--index-url", "--index"]).and_then(|v| on(Index::PyPi, v.first()?)).map(|n| (Index::PyPi, n))),
            "poetry" | "pdm" | "pipenv" if at(1) == "add" || prog == "pipenv" && at(1) == "install" => pip(2, &mut w),
            "poetry" | "pdm" if matches!(at(1), "install" | "lock" | "sync") => {
                w.lists.insert((Index::PyPi, "pyproject.toml".into()));
            }
            "npm" | "pnpm" | "yarn" | "bun" => {
                let list = match at(1) {
                    "i" | "install" | "add" | "in" | "ins" => !npm(2, &mut w, false),
                    "" => prog == "yarn",
                    "ci" => true,
                    "exec" | "x" | "dlx" => {
                        npm(2, &mut w, true);
                        extra(&mut w);
                        false
                    }
                    "create" | "init" | "innit" => {
                        // (`npm create vite` runs create-vite)
                        if let Some(n) = plain(&ws[2..], &[], &["--registry"]).and_then(|v| on(Index::Npm, v.first()?)) {
                            let n = match n.strip_prefix('@') {
                                Some(s) => match s.split_once('/') { Some((s, n)) => format!("@{s}/create-{n}"), None => format!("@{s}/create") },
                                None => format!("create-{n}"),
                            };
                            w.named.insert((Index::Npm, n));
                        }
                        false
                    }
                    _ => false,
                };
                if list {
                    w.lists.insert((Index::Npm, "package.json".into()));
                }
            }
            "npx" | "bunx" | "pnpx" => {
                if ws.iter().any(|a| matches!(a.as_str(), "-p" | "--package")) {
                    extra(&mut w);
                } else {
                    npm(1, &mut w, true);
                }
            }
            "cargo" => {
                let v: Vec<String> = ws[1..].iter().filter(|a| !a.starts_with('+')).cloned().collect();
                match v.first().map(String::as_str) {
                    Some("add" | "install") => {
                        let takes = ["--features", "-F", "--package", "-p", "--rename", "--version", "--vers", "--target", "--root", "--bin", "--example", "--profile", "-j", "--jobs", "--manifest-path", "--target-dir"];
                        if let Some(names) = plain(&v[1..], &takes, &["--git", "--path", "--registry", "--index"]) {
                            w.named.extend(names.iter().filter_map(|n| on(Index::Crates, n)).map(|n| (Index::Crates, n)));
                        }
                    }
                    Some("build" | "b" | "check" | "c" | "run" | "r" | "test" | "t" | "clippy" | "fetch" | "bench" | "doc" | "update") => {
                        w.lists.insert((Index::Crates, "Cargo.toml".into()));
                    }
                    _ => {}
                }
            }
            "gem" | "bundle" | "bundler" if at(1) == "install" && prog == "gem" || at(1) == "add" => {
                if let Some(names) = plain(&ws[2..], &["-v", "--version", "-i", "--install-dir", "-n", "--group"], &["-s", "--source", "--clear-sources", "-g", "--git", "--github", "--path"]) {
                    w.named.extend(names.iter().filter_map(|n| on(Index::Gems, n)).map(|n| (Index::Gems, n)));
                }
            }
            _ => {}
        }
    }
    w
}

/// The names in a manifest.
pub fn listed(i: Index, file: &str, text: &str) -> BTreeSet<String> {
    let mut v = BTreeSet::new();
    match i {
        Index::Npm => {
            let Ok(j) = serde_json::from_str::<serde_json::Value>(text) else { return v };
            for k in ["dependencies", "devDependencies", "optionalDependencies", "peerDependencies"] {
                for (n, at) in j[k].as_object().into_iter().flatten() {
                    v.extend(on(i, &format!("{n}@{}", at.as_str().unwrap_or(""))));
                }
            }
        }
        Index::PyPi if !file.ends_with(".toml") => {
            // (a list that names another index is that one's)
            if text.lines().any(|l| ["-i ", "--index-url", "--extra-index-url", "--find-links", "-f "].iter().any(|o| l.trim_start().starts_with(o))) {
                return v;
            }
            v.extend(text.lines().map(|l| l.split(" #").next().unwrap_or("").trim()).filter(|l| !l.starts_with('#') && !l.contains(" @ ")).filter_map(|l| on(i, l)));
        }
        _ => {
            let (mut table, mut array, mut own) = (String::new(), false, None::<String>);
            for l in text.lines() {
                let l = l.split(" #").next().unwrap_or("").trim();
                if l.starts_with('[') && l.ends_with(']') && !array {
                    table = l.trim_matches(['[', ']']).to_string();
                    // ([dependencies.serde])
                    if let Some((_, n)) = table.split_once("dependencies.").filter(|(_, n)| i == Index::Crates && !n.contains('.')) {
                        v.extend(on(i, n));
                        own = Some(n.to_string());
                    } else {
                        own = None;
                    }
                    continue;
                }
                let key = l.split_once('=').map(|(k, x)| (k.trim().trim_matches('"'), x.trim()));
                if i == Index::Crates {
                    // ([dependencies.mine] path = "../mine")
                    if let (Some(n), Some((k, x))) = (&own, key) {
                        match k {
                            "path" | "git" | "workspace" | "registry" => _ = v.remove(n),
                            "package" => {
                                v.remove(n);
                                v.extend(on(i, x));
                            }
                            _ => {}
                        }
                    }
                    if let Some((k, x)) = key.filter(|_| table.ends_with("dependencies")) {
                        if !x.contains("path") && !x.contains("git") && !x.contains("workspace") && ![".workspace", ".path", ".git"].iter().any(|e| k.ends_with(e)) {
                            // (`x = { package = "y" }`: y)
                            let real = x.split_once("package").and_then(|(_, r)| r.split('"').nth(1));
                            v.extend(on(i, real.unwrap_or(k.split('.').next().unwrap_or(k))));
                        }
                    }
                    continue;
                }
                // (uv: where a name comes from, if not from the index)
                if let Some((k, _)) = key.filter(|(_, x)| table == "tool.uv.sources" && !x.contains("index")) {
                    v.extend(on(i, k).map(|n| format!("!{n}")));
                    continue;
                }
                let starts = key.is_some_and(|(k, x)| x.starts_with('[') && (table == "project" && k == "dependencies" || table == "project.optional-dependencies" || table == "dependency-groups" || table == "build-system" && k == "requires"));
                if starts || array {
                    let inside = if starts { &l[l.find('[').map_or(0, |n| n + 1)..] } else { l };
                    let mut q = inside.split('"').skip(1).step_by(2).chain(inside.split('\'').skip(1).step_by(2)).filter(|n| !n.contains(" @ ")).collect::<Vec<_>>();
                    q.dedup();
                    v.extend(q.into_iter().filter_map(|n| on(i, n)));
                    let open = inside.replace(|c: char| c != '[' && c != ']', "");
                    array = !l.ends_with(']') && !l.ends_with("],") || open.ends_with("[");
                } else if let Some((k, x)) = key.filter(|_| table == "tool.poetry.dependencies" || table.starts_with("tool.poetry.group.") || table == "tool.poetry.dev-dependencies") {
                    if k != "python" && !x.contains("path") && !x.contains("git") && !x.contains("url") {
                        v.extend(on(i, k));
                    }
                }
            }
            let elsewhere: Vec<String> = v.iter().filter_map(|n| n.strip_prefix('!')).map(String::from).collect();
            v.retain(|n| !n.starts_with('!') && !elsewhere.contains(n));
        }
    }
    v
}

/// The packages a project is made of itself: `"@me/ui": "*"` is the folder next door, not npm's.
pub fn members(root: &Path) -> BTreeSet<String> {
    let mut v = BTreeSet::new();
    let Some(top) = root.ancestors().take(4).filter(|a| std::fs::read_to_string(a.join("package.json")).is_ok_and(|t| t.contains("\"workspaces\"")) || a.join("pnpm-workspace.yaml").exists()).last() else { return v };
    let mut dirs = vec![(top.to_path_buf(), 0)];
    let mut seen = 0;
    while let Some((d, deep)) = dirs.pop() {
        if let Some(n) = std::fs::read_to_string(d.join("package.json")).ok().and_then(|t| Some(serde_json::from_str::<serde_json::Value>(&t).ok()?["name"].as_str()?.to_string())) {
            v.insert(n);
        }
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            seen += 1;
            if deep < 3 && seen < 5_000 && e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != "node_modules" && !e.file_name().to_string_lossy().starts_with('.') {
                dirs.push((e.path(), deep + 1));
            }
        }
    }
    v
}

/// What an index says of a name.
#[derive(Debug, Clone, PartialEq)]
pub enum Known {
    Missing,
    /// Days since it first came out (None: long, or not said), and is it one many use?
    There { days: Option<u64>, versions: usize, used: bool },
}

/// Days since 1970 of a date like `2026-12-05T…` or `Fri, 05 Dec 2026 …`.
fn day(t: &str) -> Option<i64> {
    let (y, m, d): (i64, i64, i64) = if t.as_bytes().get(4) == Some(&b'-') {
        (t.get(..4)?.parse().ok()?, t.get(5..7)?.parse().ok()?, t.get(8..10)?.parse().ok()?)
    } else {
        let w: Vec<&str> = t.split_whitespace().collect();
        let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| w.get(2) == Some(m))? as i64 + 1;
        (w.get(3)?.parse().ok()?, m, w.get(1)?.parse().ok()?)
    };
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

fn since(t: Option<&str>) -> Option<u64> {
    let today = (chuck_sandbox::now_secs() / 86_400) as i64;
    t.and_then(day).map(|d| (today - d).max(0) as u64)
}

/// Asks its index (`base`: somewhere else, for the tests). None: it can't be reached, or says something odd.
pub fn ask(i: Index, name: &str, base: Option<&str>) -> Option<Known> {
    const MOST: u64 = 2 << 20;
    let at = |usual: &str| base.map_or(usual.to_string(), |b| format!("{b}/{}", i.name()));
    let url = match i {
        Index::PyPi => format!("{}/rss/project/{name}/releases.xml", at("https://pypi.org")),
        Index::Npm => format!("{}/{}", at("https://registry.npmjs.org"), name.replace('/', "%2f")),
        Index::Crates => format!("{}/api/v1/crates/{name}?include=", at("https://crates.io")),
        Index::Gems => format!("{}/api/v1/versions/{name}.json", at("https://rubygems.org")),
    };
    let a: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(4))).http_status_as_error(false).max_redirects(3)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(chuck_model::roots()).build()).build().new_agent();
    let mut r = a.get(&url).header("User-Agent", "chuck").call().ok()?;
    match r.status().as_u16() {
        404 => return Some(Known::Missing),
        200 => {}
        _ => return None,
    }
    let mut t = vec![];
    r.body_mut().as_reader().take(MOST).read_to_end(&mut t).ok()?;
    let there = |days: Option<u64>, versions: usize, used: bool| Some(Known::There { days, versions, used });
    if t.len() as u64 >= MOST {
        return there(None, 999, true); // (so many versions: not from yesterday)
    }
    let t = String::from_utf8_lossy(&t);
    match i {
        Index::PyPi => {
            let all: Vec<&str> = t.split("<item>").skip(1).filter_map(|x| Some(x.split_once("<pubDate>")?.1.split_once('<')?.0.trim())).collect();
            (!all.is_empty()).then_some(())?;
            let days = all.iter().filter_map(|d| since(Some(d))).max();
            there(days, all.len(), all.len() >= 40 && days.is_some_and(|d| d > 180))
        }
        _ => {
            let j: serde_json::Value = serde_json::from_str(&t).ok()?;
            match i {
                Index::Npm => there(since(j["time"]["created"].as_str()), j["versions"].as_object()?.len(), false),
                Index::Crates => there(since(j["crate"]["created_at"].as_str()), j["crate"]["num_versions"].as_u64().unwrap_or(0) as usize, j["crate"]["downloads"].as_u64()? > 50_000),
                _ => {
                    let v = j.as_array()?;
                    let n: u64 = v.iter().filter_map(|x| x["downloads_count"].as_u64()).sum();
                    there(v.iter().filter_map(|x| since(x["created_at"].as_str())).max(), v.len(), n > 50_000)
                }
            }
        }
    }
}

/// Names everybody uses: what a wrong one is likely to be mistaken for.
fn famous(i: Index) -> &'static str {
    match i {
        Index::PyPi => "requests numpy pandas scipy matplotlib flask django fastapi uvicorn pydantic sqlalchemy boto3 botocore urllib3 setuptools wheel certifi idna charset-normalizer click jinja2 pyyaml cryptography pillow \
            pytest selenium beautifulsoup4 lxml scrapy tensorflow torch torchvision transformers scikit-learn keras openai anthropic langchain tiktoken tqdm rich typer httpx aiohttp redis celery psycopg2 psycopg2-binary pymongo \
            pymysql paramiko fabric ansible black isort flake8 mypy ruff pylint poetry virtualenv pipenv colorama tabulate python-dateutil python-dotenv pytz six attrs packaging jsonschema protobuf grpcio opencv-python nltk spacy \
            gensim seaborn plotly streamlit gradio dash bokeh sympy networkx pyautogui playwright pyinstaller cython numba pyarrow openpyxl xlsxwriter reportlab pypdf discord-py python-telegram-bot tweepy stripe twilio web3 \
            gunicorn werkzeug alembic marshmallow passlib bcrypt pyjwt loguru coverage tox nose hypothesis docker kubernetes",
        Index::Npm => "react react-dom vue angular svelte next nuxt express koa fastify lodash underscore axios node-fetch cross-env cross-spawn chalk commander yargs inquirer dotenv typescript eslint prettier webpack vite rollup \
            esbuild babel jest mocha chai vitest cypress playwright puppeteer moment dayjs date-fns uuid nanoid ws socket.io redux mobx zustand rxjs jquery bootstrap tailwindcss postcss autoprefixer sass less styled-components \
            mongoose mongodb mysql mysql2 pg redis ioredis sequelize typeorm prisma knex sqlite3 better-sqlite3 body-parser cookie-parser cors helmet morgan multer passport jsonwebtoken bcrypt bcryptjs nodemailer stripe \
            openai discord.js electron nodemon concurrently rimraf glob minimist semver debug async bluebird request got superagent cheerio jsdom sharp three d3 chart.js zod yup joi formik ajv classnames colors ts-node tsx",
        Index::Crates => "serde serde_json serde_derive tokio rand regex clap log env_logger anyhow thiserror reqwest hyper axum actix-web rocket futures async-trait chrono time uuid lazy_static once_cell itertools rayon crossbeam \
            parking_lot libc bitflags num-traits syn quote proc-macro2 tracing tracing-subscriber bytes url base64 sha2 hex tempfile walkdir toml sqlx diesel rusqlite rustls openssl ring nom image gtk4 bevy wasm-bindgen",
        Index::Gems => "rails rake rack puma sinatra nokogiri devise rspec minitest bundler sidekiq redis pg mysql2 sqlite3 activerecord activesupport faraday httparty rubocop pry capybara jekyll fastlane cocoapods stripe",
    }
}

/// One slip of the finger apart: a letter more, less, other, or two swapped.
fn slip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (s, l) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    if l.len() - s.len() > 1 || s == l {
        return false;
    }
    let same = s.iter().zip(l.iter()).take_while(|(x, y)| x == y).count();
    if s.len() < l.len() {
        return s[same..] == l[same + 1..];
    }
    s[same + 1..] == l[same + 1..] || same + 1 < s.len() && s[same] == l[same + 1] && s[same + 1] == l[same] && s[same + 2..] == l[same + 2..]
}

/// One that everybody uses and that this could be meant to be.
pub fn meant(i: Index, name: &str) -> Option<&'static str> {
    let all = || famous(i).split_whitespace();
    if name.len() < 4 || all().any(|f| f == name) {
        return None;
    }
    let flat = |n: &str| n.replace(['-', '_', '.'], "");
    let own = flat(name);
    all().filter(|f| f.len() > 3).find(|f| slip(name, f) || own == flat(f) || ["python", "node"].iter().any(|p| own.strip_prefix(p) == Some(flat(f).as_str())))
}

/// What the user should hear before it is installed, if anything.
pub fn odd(i: Index, name: &str, k: &Known) -> Option<String> {
    let Known::There { days, versions, used } = k else { return None };
    if *used {
        return None;
    }
    let near = meant(i, name).filter(|_| days.is_none_or(|d| d < 365) || *versions <= 3);
    let young = days.filter(|d| *d < 60);
    if near.is_none() && young.is_none() {
        return None;
    }
    let age = match days { Some(0) => "came out today".to_string(), Some(1) => "came out yesterday".to_string(), Some(d) if *d < 60 => format!("came out {d} days ago"), Some(d) => format!("came out {} months ago", d / 30), None => "hardly anybody knows".to_string() };
    Some(format!("it installs `{name}` from {}, which {age}{}. Names like that are used to get a program onto computers: is it the one you want?", i.name(),
        near.map(|n| format!(" and is written almost like the well-known `{n}`")).unwrap_or_default()))
}

/// Does this computer get its packages somewhere else?
pub fn own_index(i: Index, root: &Path) -> bool {
    let home = chuck_sandbox::jail::home();
    let says = |p: std::path::PathBuf, w: &str| std::fs::read_to_string(p).is_ok_and(|t| t.lines().any(|l| l.trim_start().starts_with(w)));
    match i {
        Index::PyPi => ["PIP_INDEX_URL", "PIP_EXTRA_INDEX_URL", "UV_INDEX_URL", "UV_DEFAULT_INDEX", "UV_INDEX"].iter().any(|v| std::env::var_os(v).is_some())
            || [home.join(".config/pip/pip.conf"), home.join(".pip/pip.conf"), "/etc/pip.conf".into()].into_iter().any(|p| says(p.clone(), "index-url") || says(p, "extra-index-url"))
            || says(root.join("pyproject.toml"), "[[tool.uv.index]]") || says(root.join("pyproject.toml"), "[[tool.poetry.source]]"),
        Index::Npm => std::env::var_os("npm_config_registry").is_some() || [home.join(".npmrc"), root.join(".npmrc"), "/etc/npmrc".into()].into_iter().any(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains("registry="))),
        Index::Crates => [home.join(".cargo/config.toml"), root.join(".cargo/config.toml")].into_iter().any(|p| says(p, "replace-with")),
        Index::Gems => home.join(".gemrc").exists(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What it would install: `p:` PyPI, `n:` npm, `c:` crates.io, `g:` RubyGems, `@` a list.
    fn told(cmd: &str) -> String {
        let w = wanted(cmd);
        let of = |i: &Index| match i { Index::PyPi => "p", Index::Npm => "n", Index::Crates => "c", Index::Gems => "g" };
        w.named.iter().map(|(i, n)| format!("{}:{n}", of(i))).chain(w.lists.iter().map(|(i, f)| format!("@{}:{f}", of(i)))).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_a_command_installs() {
        for (cmd, right) in [
            ("pip install requests", "p:requests"), ("pip install 'Flask>=2' Foo_Bar==1.0 uvicorn[standard]", "p:flask p:foo-bar p:uvicorn"), ("sudo pip3 install -U pip setuptools", "p:pip p:setuptools"),
            ("python3 -m pip install --user -q black", "p:black"), (".venv/bin/pip install rich", "p:rich"), ("pip install -r requirements.txt -c c.txt", "@p:requirements.txt"),
            ("pip install -e .", ""), ("pip install .", ""), ("pip install ./x.whl git+https://a.example/b", ""), ("pip install --index-url https://my.example/simple mine", ""),
            ("cd web && npm i left-pad@1 @types/node && npm test", "n:@types/node n:left-pad"), ("npm install", "@n:package.json"), ("npm ci", "@n:package.json"), ("npm install --save-dev vite", "n:vite"),
            ("npm install -g ./x.tgz user/repo", ""), ("npm i a@npm:real@2", "n:real"), ("yarn", "@n:package.json"), ("yarn add react", "n:react"), ("pnpm dlx create-foo x", "n:create-foo"), ("npx -y prettier --write .", "n:prettier"),
            ("npx -p typescript tsc", "n:typescript"), ("npm create vite@latest my-app", "n:create-vite"), ("npm create @me/app", "n:@me/create-app"), ("bun add zod", "n:zod"), ("npm run install-it", ""),
            ("cargo add serde -F derive tokio@1", "c:serde c:tokio"), ("cargo install ripgrep --locked", "c:ripgrep"), ("cargo add --path ../x x", ""), ("cargo build --release", "@c:Cargo.toml"), ("cargo +nightly fmt", ""),
            ("gem install rails -v 7", "g:rails"), ("bundle add puma", "g:puma"), ("uv add httpx 'rich>13'", "p:httpx p:rich"), ("uv pip install numpy", "p:numpy"), ("uvx ruff check", "p:ruff"), ("uv run --with pandas,rich x.py", "p:pandas p:rich @p:pyproject.toml"),
            ("pipx install poetry", "p:poetry"), ("pipx run cowsay hi", "p:cowsay"), ("poetry add django", "p:django"), ("poetry install", "@p:pyproject.toml"), ("pip install requests > log 2>&1", "p:requests"), ("pip install \"$P\"", ""),
            ("sudo apt-get install -y curl", ""), ("echo pip install evil", ""), ("pip list; pip show x", ""), ("grep 'npm install x' README.md", ""),
        ] {
            assert_eq!(told(cmd), right, "{cmd}");
        }
    }

    #[test]
    fn what_a_list_names() {
        let on = |i, f: &str, t: &str| listed(i, f, t).into_iter().collect::<Vec<_>>().join(" ");
        assert_eq!(on(Index::PyPi, "requirements.txt", "# x\nflask==2 # web\nFoo.Bar>=1; python_version<'3'\n-e .\nx @ https://a.example/x.whl\n\n./y"), "flask foo-bar");
        assert_eq!(on(Index::PyPi, "requirements.txt", "--index-url https://my.example\nmine"), "");
        assert_eq!(on(Index::PyPi, "pyproject.toml", "[project]\nname = \"x\"\ndependencies = [\n  \"httpx>=0.2\",\n  \"mine\", # ours\n  \"rich[all]\",\n]\n[tool.uv.sources]\nmine = { workspace = true }\n[project.scripts]\nx = \"x:main\"\n"), "httpx rich");
        assert_eq!(on(Index::PyPi, "pyproject.toml", "[tool.poetry.dependencies]\npython = \"^3.11\"\nflask = \"^2\"\nmine = { path = \"../mine\" }\n[tool.black]\nline-length = 99\n"), "flask");
        assert_eq!(on(Index::Npm, "package.json", r#"{"name":"x","dependencies":{"react":"^18","ours":"file:../ours","w":"workspace:*"},"devDependencies":{"vite":"5"}}"#), "react vite");
        assert_eq!(on(Index::Crates, "Cargo.toml", "[package]\nname = \"x\"\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }\nmine = { path = \"../mine\" }\nrt.workspace = true\ngui = { package = \"gtk4\", version = \"0.9\" }\n[dependencies.clap]\nversion = \"4\"\n[dependencies.next]\npath = \"../next\"\n[dev-dependencies]\ntempfile = \"3\"\n"), "clap gtk4 serde tempfile");
    }

    #[test]
    fn a_name_one_slip_away() {
        for (i, n, m) in [(Index::PyPi, "reqeusts", Some("requests")), (Index::PyPi, "request", Some("requests")), (Index::PyPi, "python-requests", Some("requests")), (Index::PyPi, "sklearn", None), (Index::PyPi, "requests", None),
            (Index::Npm, "crossenv", Some("cross-env")), (Index::Npm, "expres", Some("express")), (Index::Npm, "loadsh", Some("lodash")), (Index::Npm, "left-pad", None), (Index::Crates, "serde-json", Some("serde_json")), (Index::Gems, "rials", Some("rails"))] {
            assert_eq!(meant(i, n), m, "{n}");
        }
        let k = |days, versions, used| Known::There { days, versions, used };
        assert!(odd(Index::PyPi, "reqeusts", &k(Some(3), 1, false)).is_some_and(|w| w.contains("came out 3 days ago") && w.contains("well-known `requests`")));
        assert!(odd(Index::PyPi, "superjsonx", &k(Some(0), 1, false)).is_some_and(|w| w.contains("came out today")));
        for (n, x) in [("requests", k(Some(5000), 150, true)), ("some-old-thing", k(Some(900), 4, false)), ("preact", k(Some(3000), 300, false)), ("x-new-but-used", k(Some(20), 60, true))] {
            assert_eq!(odd(Index::Npm, n, &x), None, "{n}");
        }
        assert_eq!(day("2026-12-24T00:00:00Z").unwrap() - day("Fri, 25 Dec 2026 01:02:03 GMT").unwrap(), -1);
    }

    /// The real ones, to see that they still answer the way this reads them: `cargo test -p chuck-runtime --lib -- --ignored real_indexes`
    #[test]
    #[ignore = "asks PyPI, npm, crates.io and RubyGems"]
    fn real_indexes_answer_as_expected() {
        for (i, n) in [(Index::PyPi, "requests"), (Index::PyPi, "flask"), (Index::Npm, "react"), (Index::Npm, "@types/node"), (Index::Npm, "left-pad"), (Index::Crates, "serde"), (Index::Crates, "tokio"), (Index::Gems, "rails"), (Index::Gems, "puma")] {
            let k = ask(i, n, None).unwrap_or_else(|| panic!("{n}: no answer"));
            assert!(matches!(k, Known::There { days, versions, .. } if days.is_none_or(|d| d > 900) && versions > 5), "{n}: {k:?}");
            assert_eq!(odd(i, n, &k), None, "{n}");
        }
        for i in [Index::PyPi, Index::Npm, Index::Crates, Index::Gems] {
            assert_eq!(ask(i, "zz-nobody-would-call-it-that-9", None), Some(Known::Missing), "{i:?}");
        }
    }
}
