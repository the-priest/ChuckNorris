//! Setting the voice up: Kokoro (speaking) and the model that listens, both
//! in one private Python environment with their models next to it. Safe to
//! run again: what is already here and whole is never downloaded twice, a
//! cut-off download is never kept, and Kokoro's files are checked against
//! their published checksums.

use crate::speak::{data_dir, kokoro_files, voice_dir, which};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{sync_channel, RecvTimeoutError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const KOKORO_BASE: &str = "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/";
/// (file, size, sha256): the release assets are immutable, so a file that
/// matches is whole and one that doesn't is damaged.
const KOKORO_SUMS: &[(&str, u64, &str)] = &[
    ("kokoro-v1.0.onnx", 325_505_369, "beb0d1848dee9a49da392cc3df26958d46cfa35d321edf434f52949153f0df3a"),
    ("voices-v1.0.bin", 28_214_398, "bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d"),
];
const VAD_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx";

const VOICES_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/wespeaker_en_voxceleb_resnet34_LM.onnx";

/// One install at a time: they share the environment.
static LOCK: Mutex<()> = Mutex::new(());

pub fn venv() -> PathBuf {
    data_dir().join("voice")
}

fn mb(n: u64) -> String {
    if n >= 1 << 20 { format!("{} MB", n >> 20) } else { format!("{} KB", n >> 10) }
}

/// A program that helps to set the voice up. It ends with Chuck, and so does what it started itself (Python's own pip,
/// what unpacks for tar): a window that closes halfway leaves nothing working, and nothing half in the place for
/// temporary files. (The next set-up starts over.)
fn helper(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[cfg(windows)]
    use chuck_win::process::CommandExt;
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(program);
    chuck_tools::tag(&mut c);
    if let Ok(d) = chuck_tools::scratch::place() {
        c.env("TMPDIR", d);
    }
    c.stdin(Stdio::null());
    #[cfg(windows)]
    c.unseen();
    // SAFETY: a call that may be made between fork and exec
    #[cfg(unix)]
    unsafe {
        c.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    c
}

/// The environment at `venv` with `packages` in it (checked by importing
/// `module`): made if missing (or made without pip), else just checked.
pub fn ensure_venv(venv: &Path, packages: &[&str], module: &str, say: &dyn Fn(&str)) -> Result<(), String> {
    make_venv(venv, packages, module, say).map_err(|e| or_no_room(e, venv))
}

/// Why it went wrong. On a full disk that is the reason, whatever Python, pip or tar make of it.
fn or_no_room(why: String, at: &Path) -> String {
    match chuck_tools::path::room(at) {
        Some(left) if left < 64 << 20 || why.contains("No space left") => {
            format!("the disk is full: {} free in {}. Delete something you don't need (Chuck can look for it), then try again", mb(left), at.parent().unwrap_or(at).display())
        }
        _ => why,
    }
}

fn make_venv(venv: &Path, packages: &[&str], module: &str, say: &dyn Fn(&str)) -> Result<(), String> {
    let py = chuck_win::names::in_venv(venv, "python");
    let imports = || helper(&py).args(["-c", &format!("import {module}")])
        .stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if py.exists() && imports() {
        return Ok(());
    }
    let its = chuck_win::names::in_venv(venv, "pip");
    let pip = || its.exists() && helper(&its).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    // (one that was cut short as it was made may be there without a pip, or with half of one)
    if !py.exists() || !pip() {
        say("creating the voice's own Python environment");
        let base = python(say)?;
        let o = helper(base).args(["-m", "venv", "--clear"]).arg(venv).output()
            .map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err(format!("couldn't create a Python environment{}: {}", if chuck_tools::packages::manager() == Some("apt-get") { " (is python3-venv installed? `sudo apt install python3-venv`)" } else { "" },
                               tail(&o.stderr, &o.stdout, 200)));
        }
    }
    if !packages.is_empty() {
        // (a package that was half written when the power went is "already there" for pip: then all of it once more)
        for again in [&[][..], &["--force-reinstall"]] {
            say(&if again.is_empty() { format!("installing {} (pip)", packages.join(", ")) } else { format!("{module} is damaged: installing it again") });
            let o = helper(&its).args(["install", "-q", "-U"]).args(again).args(packages)
                .env("PIP_NO_INPUT", "1").output().map_err(|e| e.to_string())?;
            if !o.status.success() {
                return Err(format!("pip install {} failed: {}", packages.join(" "), tail(&o.stderr, &o.stdout, 300)));
            }
            if imports() {
                return Ok(());
            }
        }
    }
    if imports() { Ok(()) } else { Err(format!("{module} was installed but doesn't load")) }
}

#[cfg(not(windows))]
fn python(_: &dyn Fn(&str)) -> Result<PathBuf, String> {
    which("python3").ok_or_else(|| format!("python3 is missing: {}", chuck_tools::packages::how("python3")))
}

/// A Python that the voice's packages are made for. Windows has none (its `python3` only opens the Store): then Chuck gets himself
/// one, which nobody else sees.
#[cfg(windows)]
fn python(say: &dyn Fn(&str)) -> Result<PathBuf, String> {
    let own = data_dir().join("python");
    let fits = |p: &Path| helper(p).args(["-c", "import sys, venv, ensurepip; sys.exit(not (3, 10) <= sys.version_info[:2] <= (3, 13))"]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let there = |n: &str| std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|d| !d.ends_with("WindowsApps")).map(|d| d.join(n)).find(|p| p.is_file());
    for p in ["python.exe", "python3.exe"].iter().filter_map(|n| there(n)).chain([own.join("python.exe")]).filter(|p| p.is_file()) {
        if fits(&p) { return Ok(p) }
    }
    say("getting a Python for the voice (about 20 MB)");
    let dir = data_dir().join("uv");
    let _ = std::fs::create_dir_all(&dir);
    let zip = data_dir().join("uv.zip");
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
    download(&format!("https://github.com/astral-sh/uv/releases/latest/download/uv-{arch}-pc-windows-msvc.zip"), &zip, "uv, which gets the Python", say, &|| false)?;
    // (Windows' own tar unpacks a zip; Git's doesn't)
    let tar = std::env::var_os("SystemRoot").map_or_else(|| "tar.exe".into(), |r| PathBuf::from(r).join("System32").join("tar.exe"));
    let ok = helper(tar).args(["-xf"]).arg(&zip).arg("-C").arg(&dir).status().is_ok_and(|s| s.success());
    let _ = std::fs::remove_file(&zip);
    if !ok { return Err("what gets the Python couldn't be unpacked".into()) }
    let _ = std::fs::remove_dir_all(&own);
    let all = data_dir().join("pythons");
    let o = helper(dir.join("uv.exe")).args(["python", "install", "3.12", "--no-bin", "--install-dir"]).arg(&all).env("UV_PYTHON_PREFERENCE", "only-managed").output().map_err(|e| e.to_string())?;
    let new = std::fs::read_dir(&all).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.join("python.exe").is_file() && !p.is_symlink());
    let Some(new) = new else { return Err(format!("no Python came for the voice: {}", tail(&o.stderr, &o.stdout, 200))) };
    std::fs::rename(&new, &own).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&all);
    let _ = std::fs::remove_dir_all(&dir);
    if fits(&own.join("python.exe")) { Ok(own.join("python.exe")) } else { Err("the Python that came doesn't start on this computer".into()) }
}

fn tail(err: &[u8], out: &[u8], n: usize) -> String {
    let t = String::from_utf8_lossy(if err.iter().any(|b| !b.is_ascii_whitespace()) { err } else { out }).trim().to_string();
    let k = t.char_indices().rev().nth(n.saturating_sub(1)).map_or(0, |(i, _)| i);
    t[k..].to_string()
}

/// How often a download that breaks off is taken up again, and how long it may
/// stand still before that.
const TRIES: u32 = 6;
const STILL: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 45 });

/// `url` to `dest`, through `dest.part`. One that breaks off or stands still
/// goes on where it was; one that can't be finished is thrown away, never
/// kept as if it were whole.
pub fn download(url: &str, dest: &Path, label: &str, say: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60))).http_status_as_error(false).max_redirects(0)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(chuck_model::roots()).build())
        .build().into();
    let tmp = PathBuf::from(format!("{}.part", dest.display()));
    let res = (|| -> Result<(), String> {
        let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let (mut got, mut total, mut why) = (0u64, 0u64, String::new());
        for n in 0..TRIES {
            for _ in 0..n.min(4) * if cfg!(test) { 0 } else { 5 } {
                if stop() {
                    return Err("stopped".into());
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            match part(&agent, url, &mut f, &mut got, &mut total, label, say, stop) {
                Ok(()) if total == 0 || got == total => {
                    f.sync_all().map_err(|e| e.to_string())?;
                    return Ok(());
                }
                Ok(()) => why = format!("the download of {label} was cut off ({} of {})", mb(got), mb(total)),
                Err((true, e)) => why = format!("{label}: {e}"),
                Err((false, e)) => return Err(e),
            }
        }
        Err(why)
    })();
    res.and_then(|()| std::fs::rename(&tmp, dest).map_err(|e| e.to_string())).map_err(|e| {
        let e = or_no_room(e, &tmp);
        let _ = std::fs::remove_file(&tmp);
        e
    })
}

/// One go at it, from `got` on. Err: is it worth another, and what went wrong.
#[allow(clippy::too_many_arguments)]
fn part(agent: &ureq::Agent, url: &str, f: &mut std::fs::File, got: &mut u64, total: &mut u64, label: &str, say: &dyn Fn(&str), stop: &dyn Fn() -> bool)
        -> Result<(), (bool, String)> {
    let from = *got;
    let r = chuck_model::follow(url, |u| {
        let r = agent.get(u).header("User-Agent", "chuck");
        if from > 0 { r.header("Range", format!("bytes={from}-")) } else { r }.call()
    }).map_err(|e| (true, e.to_string()))?;
    let code = r.status().as_u16();
    if !r.status().is_success() {
        return Err((matches!(code, 408 | 429 | 500..), format!("{label}: the server answered {}", r.status())));
    }
    if *got > 0 && code != 206 {
        // it only gives the whole: from the start again
        f.set_len(0).and_then(|()| f.rewind()).map_err(|e| (false, e.to_string()))?;
        *got = 0;
    }
    let long: u64 = r.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(0);
    *total = if long > 0 { *got + long } else { 0 };
    // read on its own thread, so that one that stands still can be given up
    let (tx, rx) = sync_channel::<std::io::Result<Vec<u8>>>(4);
    std::thread::spawn(move || {
        let mut body = r.into_body().into_reader();
        loop {
            let mut buf = vec![0u8; 1 << 18];
            let n = body.read(&mut buf).map(|n| {
                buf.truncate(n);
                buf
            });
            let over = !matches!(&n, Ok(b) if !b.is_empty());
            if tx.send(n).is_err() || over {
                break;
            }
        }
    });
    let (mut last, mut moved) = (Instant::now() - Duration::from_secs(1), Instant::now());
    loop {
        if stop() {
            return Err((false, "stopped".into()));
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Ok(b)) if b.is_empty() => return Ok(()),
            Ok(Ok(b)) => {
                f.write_all(&b).map_err(|e| (false, format!("{label} couldn't be written: {e}")))?;
                *got += b.len() as u64;
                moved = Instant::now();
            }
            Ok(Err(e)) => return Err((true, e.to_string())),
            Err(RecvTimeoutError::Timeout) if moved.elapsed() < STILL => {}
            Err(_) => return Err((true, format!("nothing came for {} seconds", STILL.as_secs()))),
        }
        if last.elapsed() > Duration::from_millis(500) {
            last = Instant::now();
            say(&format!("Downloading {label}: {}{}", mb(*got), if *total > 0 { format!(" of {}", mb(*total)) } else { String::new() }));
        }
    }
}

/// Set the Veteran up (about 500 MB): his model, and what runs it, which is Kokoro's.
pub fn veteran(say: &dyn Fn(&str)) -> Result<String, String> {
    use crate::veteran::{dir, kept, BASE, FILES};
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // (the same packages as Kokoro's: whichever comes first, the other finds them there)
    ensure_venv(&venv(), &["kokoro-onnx"], "kokoro_onnx, onnxruntime, numpy", say)?;
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    for own in ["language_model_quick.onnx", "language_model_quick.pace"] {
        let _ = std::fs::remove_file(dir().join(own)); // (he makes these himself, out of what is fetched)
    }
    let there = |p: &Path, size: u64| p.metadata().is_ok_and(|m| m.len() == size);
    let missing: u64 = FILES.iter().filter(|f| !there(&kept(f.0), f.1)).map(|f| f.1).sum();
    if let Some(left) = chuck_tools::path::room(&dir()).filter(|left| *left < missing + (100 << 20)) {
        return Err(format!("the Veteran takes {} on the disk, and {} are free there", mb(missing), mb(left)));
    }
    for (n, (file, size, sum)) in FILES.iter().enumerate() {
        let dest = kept(file);
        // (one that lies there is looked at closely: this is how a damaged one is repaired)
        if there(&dest, *size) && sha256(&dest).is_some_and(|h| h == *sum) {
            continue;
        }
        let _ = std::fs::remove_file(&dest);
        // (it gets its name only once it is whole)
        let new = dest.with_file_name(format!("new-{}", dest.file_name().unwrap_or_default().to_string_lossy()));
        download(&format!("{BASE}{file}"), &new, &format!("the Veteran's voice ({} of {})", n + 1, FILES.len()), say, &|| false)?;
        if !there(&new, *size) || sha256(&new).is_none_or(|h| h != *sum) {
            let _ = std::fs::remove_file(&new);
            return Err("the Veteran's voice arrived damaged (checksum mismatch): try again".into());
        }
        std::fs::rename(&new, &dest).map_err(|e| e.to_string())?;
    }
    Ok("the Veteran is ready: choose him in Settings › Voice".into())
}

/// Is `p` the file `name` should be? Its size always; its checksum too with
/// `full` (about a second for the 310 MB model).
fn whole(p: &Path, name: &str, full: bool) -> bool {
    let Some(&(_, size, sum)) = KOKORO_SUMS.iter().find(|s| s.0 == name) else { return p.exists() };
    if !p.metadata().is_ok_and(|m| m.len() == size) {
        return false;
    }
    !full || sha256(p).is_some_and(|h| h == sum)
}

fn sha256(p: &Path) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Set up the natural voice (about 350 MB).
pub fn kokoro(say: &dyn Fn(&str)) -> Result<String, String> {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_venv(&venv(), &["kokoro-onnx"], "kokoro_onnx", say)?;
    // one from before it paused between sentences is brought up to date where it can be
    let _ = ensure_venv(&venv(), &["kokoro-onnx"],
        "kokoro_onnx, inspect; assert 'sentence_pause' in inspect.signature(kokoro_onnx.Kokoro.create).parameters", say);
    let (model, voices) = kokoro_files();
    std::fs::create_dir_all(model.parent().unwrap_or(&model)).map_err(|e| e.to_string())?;
    for (dest, label) in [(&voices, "the voices"), (&model, "the voice model")] {
        let name = dest.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if whole(dest, &name, false) {
            continue; // here and whole: never downloaded twice
        }
        download(&format!("{KOKORO_BASE}{name}"), dest, label, say, &|| false)?;
        say(&format!("checking {label}"));
        if !whole(dest, &name, true) {
            let _ = std::fs::remove_file(dest);
            return Err(format!("{label} arrived damaged (checksum mismatch): try again"));
        }
    }
    Ok("natural voice ready (Kokoro)".into())
}

/// The voice of one more language (about 65 MB), once.
pub(crate) fn language(v: crate::voices::Own, say: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> Result<PathBuf, String> {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if v.here() {
        return Ok(v.model());
    }
    let (dir, label) = (v.dir(), format!("the {} voice", crate::tongue::name(v.lang)));
    std::fs::create_dir_all(dir.parent().unwrap_or(&dir)).map_err(|e| e.to_string())?;
    let arc = dir.with_extension("tar.bz2");
    download(&v.url(), &arc, &label, say, stop)?;
    if !arc.metadata().is_ok_and(|m| m.len() == v.size) || sha256(&arc).is_none_or(|h| h != v.sha) {
        let _ = std::fs::remove_file(&arc);
        return Err(format!("{label} arrived damaged (checksum mismatch)"));
    }
    say(&format!("unpacking {label}"));
    let files = v.files();
    let r = unpack(&arc, &dir, &[&files[0], &files[1]]);
    let _ = std::fs::remove_file(&arc);
    r.map(|()| v.model())
}

/// The voice for the language someone names, for `chuck voice install german`; or the Veteran, by his name.
pub fn a_language(name: &str, say: &dyn Fn(&str)) -> Result<String, String> {
    if name.eq_ignore_ascii_case(crate::veteran::VETERAN) {
        return veteran(say);
    }
    let Some(l) = crate::voices::called(name) else { return Err(format!("no voice is known for `{name}`")) };
    if !crate::speak::kokoro_ready() {
        kokoro(say)?;
    }
    if let Some(v) = crate::voices::Own::of(l) {
        language(v, say, &|| false)?;
    }
    Ok(format!("{} can be read aloud", crate::tongue::name(l)))
}

/// Set up voice input: sherpa-onnx, the speech detector and the model for
/// the language you speak.
pub fn listening(ear: &crate::listen::Ear, say: &dyn Fn(&str)) -> Result<String, String> {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_venv(&venv(), &["sherpa-onnx", "numpy"], "sherpa_onnx, numpy", say)?;
    let stt = voice_dir().join("stt");
    std::fs::create_dir_all(&stt).map_err(|e| e.to_string())?;
    let vad = stt.join("silero_vad.onnx");
    if !vad.exists() {
        download(VAD_URL, &vad, "the speech detector", say, &|| false)?;
    }
    model(&ear.dir(), ear.files(), ear.url(), "the speech model", say, &|| false)?;
    Ok(format!("voice input ready ({})", ear.hears()))
}

/// The model `files` in `dir`, out of the archive at `url` unless they are there.
fn model(dir: &Path, files: &[&str], url: &str, label: &str, say: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> Result<(), String> {
    if files.iter().all(|f| dir.join(f).exists()) {
        return Ok(());
    }
    let arc = dir.with_extension("tar.bz2");
    if !arc.exists() {
        download(url, &arc, label, say, stop)?;
    }
    say(&format!("unpacking {label}"));
    let r = unpack(&arc, dir, files);
    let _ = std::fs::remove_file(&arc); // only the model files are kept; a bad archive isn't reused
    r
}

/// What writing down a recording takes: the model for its language, the speech
/// detector, and to tell the speakers apart a small model more.
pub fn recordings(m: crate::hear::Model, speakers: bool, say: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> Result<(), String> {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if which("ffmpeg").is_some() {
        ensure_venv(&venv(), &["sherpa-onnx", "numpy"], "sherpa_onnx, numpy", say)?;
    } else {
        ensure_venv(&venv(), &["sherpa-onnx", "numpy", "av"], "sherpa_onnx, numpy, av", say)?;
    }
    let stt = voice_dir().join("stt");
    std::fs::create_dir_all(&stt).map_err(|e| e.to_string())?;
    let vad = stt.join("silero_vad.onnx");
    if !vad.exists() {
        download(VAD_URL, &vad, "the speech detector", say, stop)?;
    }
    model(&m.dir(), m.files(), m.url(), &format!("the speech model for {}", m.knows()), say, stop)?;
    if speakers {
        let voices = crate::hear::voices();
        if !voices.exists() {
            download(VOICES_URL, &voices, "the model that tells voices apart", say, stop)?;
        }
    }
    Ok(())
}

/// The files named `keep` out of the archive `arc`, wherever in it they
/// are, into `to`.
fn unpack(arc: &Path, to: &Path, keep: &[&str]) -> Result<(), String> {
    let tmp = to.with_extension("unpack");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut o = helper("tar").arg("-xaf").arg(arc).arg("-C").arg(&tmp).arg("--no-same-owner")
        .output().map_err(|e| format!("tar: {e}"))?;
    if !o.status.success() {
        // (tar needs bzip2 for it, which not every system has; Python brings its own)
        let py = "import sys, tarfile; tarfile.open(sys.argv[1]).extractall(sys.argv[2], filter='data')";
        if let Ok(p) = helper(crate::speak::voice_python().unwrap_or_else(|| "python3".into())).args(["-I", "-c", py]).arg(arc).arg(&tmp).output() {
            if p.status.success() {
                o = p;
            }
        }
    }
    let res = (|| {
        if !o.status.success() {
            return Err(format!("the speech model didn't unpack: {}", tail(&o.stderr, &o.stdout, 200)));
        }
        std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
        let mut stack = vec![tmp.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).map_err(|e| e.to_string())?.flatten() {
                let ft = e.file_type().map_err(|e| e.to_string())?;
                if ft.is_dir() {
                    stack.push(e.path());
                } else if ft.is_file() && keep.iter().any(|k| e.file_name() == **k) {
                    std::fs::rename(e.path(), to.join(e.file_name())).map_err(|e| e.to_string())?;
                }
            }
        }
        let missing: Vec<&str> = keep.iter().copied().filter(|f| !to.join(f).exists()).collect();
        if missing.is_empty() { Ok(()) } else { Err(format!("the speech model was incomplete: {}", missing.join(", "))) }
    })().map_err(|e| or_no_room(e, to));
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

/// Both, as the installer and Settings run it: what each came to.
pub fn all(ear: &crate::listen::Ear, say: &dyn Fn(&str)) -> Vec<Result<String, String>> {
    vec![kokoro(say), listening(ear, say)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A server that has `body` and gives at most `most` bytes of it at a time
    /// (`ranges`: from where it is asked to), then hangs up, or (`still`) says nothing more.
    fn serve(body: &'static [u8], most: usize, ranges: bool, still: bool) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for s in l.incoming() {
                let Ok(mut s) = s else { break };
                let mut req = [0u8; 1024];
                let n = s.read(&mut req).unwrap_or(0);
                let asked = String::from_utf8_lossy(&req[..n]).to_lowercase();
                let from = asked.split("bytes=").nth(1).and_then(|r| r.split('-').next()?.parse::<usize>().ok()).filter(|_| ranges);
                let rest = &body[from.unwrap_or(0)..];
                let _ = write!(s, "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if from.is_some() { "206 Partial Content" } else { "200 OK" }, rest.len());
                let _ = s.write_all(&rest[..rest.len().min(most)]);
                if still {
                    held.push(s);
                }
            }
        });
        format!("http://{at}/f")
    }

    #[test]
    fn a_download_is_kept_only_when_whole() {
        let d = std::env::temp_dir().join(format!("chuck-dl-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let dest = d.join("model.bin");
        let get = |url: &str| download(url, &dest, "a file", &|_| {}, &|| false).map(|()| {
            let b = std::fs::read(&dest).unwrap();
            std::fs::remove_file(&dest).unwrap();
            b
        });
        assert_eq!(get(&serve(b"0123456789", 99, false, false)).unwrap(), b"0123456789");
        // cut off three times, or standing still: it goes on where it was
        assert_eq!(get(&serve(b"0123456789", 3, true, false)).unwrap(), b"0123456789");
        assert_eq!(get(&serve(b"0123456789", 6, true, true)).unwrap(), b"0123456789");
        // a server that can't go on, and never gives the whole
        let e = get(&serve(b"0123456789", 5, false, false)).unwrap_err();
        assert!(!dest.exists() && !d.join("model.bin.part").exists() && !e.is_empty(), "{e}");
        let e = download(&serve(b"0123456789", 6, true, true), &dest, "a file", &|_| {}, &|| true).unwrap_err();
        assert!(e == "stopped" && !d.join("model.bin.part").exists(), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_damaged_model_is_told_apart() {
        let d = std::env::temp_dir().join(format!("chuck-sum-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("voices-v1.0.bin");
        std::fs::write(&p, b"short").unwrap();
        assert!(!whole(&p, "voices-v1.0.bin", false), "the wrong size");
        assert!(whole(&p, "anything-else", true), "a file without a checksum: there is enough");
        assert_eq!(sha256(&p).unwrap(), "f9b0078b5df596d2ea19010c001bbd009e651de2c57e8fb7e355f31eb9d3f739");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_model_files_come_out_of_the_archive_wherever_they_are() {
        let d = std::env::temp_dir().join(format!("chuck-tar-{}", std::process::id()));
        let src = d.join("src/sherpa-moonshine");
        std::fs::create_dir_all(&src).unwrap();
        for f in ["a.onnx", "tokens.txt", "README.md"] {
            std::fs::write(src.join(f), f).unwrap();
        }
        let arc = d.join("m.tar.bz2");
        if !Command::new("tar").arg("-cjf").arg(&arc).arg("-C").arg(d.join("src")).arg(".").status()
            .is_ok_and(|s| s.success()) {
            return; // no bzip2 here
        }
        let to = d.join("model");
        unpack(&arc, &to, &["a.onnx", "tokens.txt"]).unwrap();
        assert!(to.join("a.onnx").exists() && to.join("tokens.txt").exists() && !to.join("README.md").exists());
        assert!(unpack(&arc, &d.join("m2"), &["a.onnx", "missing.onnx"]).unwrap_err().contains("missing.onnx"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_full_disk_is_called_one() {
        let d = std::env::temp_dir();
        assert!(or_no_room("tar: x: Cannot write: No space left on device".into(), &d.join("a/b")).starts_with("the disk is full: "));
        if chuck_tools::path::room(&d).is_some_and(|r| r > 80 << 20) {
            assert_eq!(or_no_room("no such host".into(), &d), "no such host");
        }
    }

    #[test]
    fn an_environment_is_made_once_and_then_only_checked() {
        if which("python3").is_none() {
            return;
        }
        let v = std::env::temp_dir().join(format!("chuck-venv-{}", std::process::id()));
        let said = std::cell::RefCell::new(Vec::new());
        ensure_venv(&v, &[], "json", &|m| said.borrow_mut().push(m.to_string())).unwrap();
        if !chuck_win::names::in_venv(&v, "pip").exists() {
            let _ = std::fs::remove_dir_all(&v);
            return; // a Python without ensurepip (Debian without python3-venv)
        }
        assert_eq!(said.borrow().len(), 1);
        ensure_venv(&v, &[], "json", &|m| said.borrow_mut().push(m.to_string())).unwrap();
        assert_eq!(said.borrow().len(), 1, "already there: nothing done");
        assert!(ensure_venv(&v, &[], "no_such_module_here", &|_| {}).is_err());
        let _ = std::fs::remove_dir_all(&v);
    }
}
