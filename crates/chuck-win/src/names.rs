//! The names of files, as people and an AI write them.

use std::path::{Path, PathBuf};

/// `canonicalize`, without the `\\\\?\\` that Windows puts before it and that hardly a program understands.
pub trait Real {
    fn real(&self) -> std::io::Result<PathBuf>;
}

impl Real for Path {
    fn real(&self) -> std::io::Result<PathBuf> {
        self.canonicalize().map(plain)
    }
}

/// The same as a function: the real place of something, as every program here has to write it, or two ways to write one place
/// would be two places (and what is hidden under the one would be there under the other).
pub fn real(p: impl AsRef<Path>) -> std::io::Result<PathBuf> {
    p.as_ref().real()
}

/// The same place, as it is usually written.
pub fn plain(p: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return p;
    }
    match p.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        // (a folder of another computer)
        Some(s) if s.starts_with(r"UNC\") => format!(r"\\{}", &s[4..]).into(),
        // (a very long one is understood only with it)
        Some(s) if s.len() < 250 => s.into(),
        _ => p,
    }
}

/// Written with `/`, as commands, code and an AI have it. (Windows takes it as well as its own `\`; elsewhere a `\` is a letter.)
pub fn slashed(p: impl AsRef<Path>) -> String {
    let s = p.as_ref().to_string_lossy();
    if cfg!(windows) { s.replace('\\', "/") } else { s.into_owned() }
}

/// The programs a word may mean in a folder: on Windows `node` is `node.exe`, and `npm` is `npm.cmd`.
pub fn programs(dir: &Path, word: &str) -> Vec<PathBuf> {
    let as_it_is = dir.join(word);
    if !cfg!(windows) || as_it_is.extension().is_some_and(|e| ["exe", "cmd", "bat", "com"].iter().any(|x| e.eq_ignore_ascii_case(x))) {
        return vec![as_it_is];
    }
    ["exe", "cmd", "bat", "com"].iter().map(|e| dir.join(format!("{word}.{e}"))).collect()
}

/// A program of a Python environment: `bin/pip`, and on Windows `Scripts/pip.exe`.
pub fn in_venv(venv: &Path, program: &str) -> PathBuf {
    if cfg!(windows) { venv.join("Scripts").join(format!("{program}.exe")) } else { venv.join("bin").join(program) }
}

/// May it be started? (On Windows that is a matter of its name, see [`programs`].)
pub fn starts(p: &Path) -> bool {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    #[cfg(unix)]
    return p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    #[cfg(not(unix))]
    p.is_file()
}

/// A name that leads to another, as this system makes one.
pub fn symlink(to: impl AsRef<Path>, at: impl AsRef<Path>) -> std::io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(to, at);
    #[cfg(windows)]
    return crate::fs::symlink(to, at);
    #[cfg(not(any(unix, windows)))]
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Done, and tried again for a moment where another program has the file open right now: on Windows nobody may delete or replace it
/// then, and there is always one that looks at what was just written (the search, the virus scanner).
pub fn patiently<T>(mut what: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    #[cfg(windows)]
    for wait in [2, 5, 10, 20, 40, 80] {
        match what() {
            // (no access: also what it says of one that is about to go; in use; a part of it is; not empty yet)
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33 | 145)) => std::thread::sleep(std::time::Duration::from_millis(wait)),
            r => return r,
        }
    }
    what()
}

/// A file goes, or a link (never what that leads to). On Windows one that may not be written may not be deleted either, and a
/// link to a folder goes as a folder does.
pub fn unlink(p: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        writable(p);
        if p.symlink_metadata().is_ok_and(|m| std::os::windows::fs::FileTypeExt::is_symlink_dir(&m.file_type())) {
            return patiently(|| std::fs::remove_dir(p));
        }
    }
    patiently(|| std::fs::remove_file(p))
}

/// An empty folder goes. (One can be marked as not to be written in on Windows, which means nothing there but that it can't go.)
pub fn rmdir(p: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    if let Some(mut r) = p.symlink_metadata().ok().filter(|m| m.is_dir()).map(|m| m.permissions()).filter(|r| r.readonly()) {
        r.set_readonly(false);
        let _ = std::fs::set_permissions(p, r);
    }
    #[cfg(windows)]
    if p.read_dir().is_ok_and(|mut d| d.next().is_some()) {
        return std::fs::remove_dir(p);
    }
    patiently(|| std::fs::remove_dir(p))
}

/// `from` takes the place of `to`, whatever file or link is there, in one step (on Windows a link to a folder goes first).
pub fn put(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        writable(to);
        if to.symlink_metadata().is_ok_and(|m| std::os::windows::fs::FileTypeExt::is_symlink_dir(&m.file_type())) {
            patiently(|| std::fs::remove_dir(to))?;
        }
    }
    patiently(|| std::fs::rename(from, to))
}

#[cfg(windows)]
fn writable(p: &Path) {
    if let Some(mut r) = p.symlink_metadata().ok().filter(|m| m.is_file()).map(|m| m.permissions()).filter(|r| r.readonly()) {
        r.set_readonly(false);
        let _ = std::fs::set_permissions(p, r);
    }
}

/// Bytes nobody can guess, from the system.
pub fn random(b: &mut [u8]) -> std::io::Result<()> {
    #[cfg(windows)]
    return crate::random(b);
    #[cfg(not(windows))]
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, b)
}

/// The address of a file as a browser or an editor has it, not yet with its `%20`: `/home/kim/a b`, and `/C:/Users/Kim/a b`.
pub fn in_a_url(p: &Path) -> String {
    let s = slashed(p);
    if cfg!(windows) && !s.starts_with('/') { format!("/{s}") } else { s }
}

/// And back.
pub fn from_a_url(s: &str) -> PathBuf {
    match s.as_bytes() {
        [b'/', d, b':', ..] if cfg!(windows) && d.is_ascii_alphabetic() => s[1..].replace('/', "\\").into(),
        [d, b':', ..] if cfg!(windows) && d.is_ascii_alphabetic() => s.replace('/', "\\").into(),
        _ => s.into(),
    }
}

/// Which file it is: its disk, and its number there. (Of a link: the link itself.) Two names with the same are one file.
pub fn id_of(p: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    return p.symlink_metadata().ok().map(|m| (std::os::unix::fs::MetadataExt::dev(&m), std::os::unix::fs::MetadataExt::ino(&m)));
    #[cfg(windows)]
    return crate::fs::id_of(p);
    #[cfg(not(any(unix, windows)))]
    None
}

/// Has it more names than this one?
pub fn has_more_names(p: &Path) -> bool {
    #[cfg(unix)]
    return p.symlink_metadata().is_ok_and(|m| std::os::unix::fs::MetadataExt::nlink(&m) > 1);
    #[cfg(windows)]
    return crate::fs::links(p).is_some_and(|n| n > 1);
    #[cfg(not(any(unix, windows)))]
    false
}

/// A path as Git's bash has it: `C:\Users\Kim` is `/c/Users/Kim` there.
pub fn for_the_shell(p: &Path) -> String {
    let s = slashed(p);
    match s.as_bytes() {
        [d, b':', b'/', ..] if cfg!(windows) && d.is_ascii_alphabetic() => format!("/{}{}", d.to_ascii_lowercase() as char, &s[2..]),
        _ => s,
    }
}

/// And back.
pub fn from_the_shell(s: &str) -> PathBuf {
    match s.as_bytes() {
        [b'/', d] if cfg!(windows) && d.is_ascii_alphabetic() => format!("{}:\\", d.to_ascii_uppercase() as char).into(),
        [b'/', d, b'/', ..] if cfg!(windows) && d.is_ascii_alphabetic() => format!("{}:{}", d.to_ascii_uppercase() as char, s[2..].replace('/', "\\")).into(),
        _ => s.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_the_same_place_on_both_sides() {
        for (win, bash) in [(r"C:\Users\Kim\a b.txt", "/c/Users/Kim/a b.txt"), (r"D:\", "/d/")] {
            if cfg!(windows) {
                assert_eq!((for_the_shell(Path::new(win)).as_str(), from_the_shell(bash)), (bash, PathBuf::from(win)));
                assert_eq!(slashed(win), win.replace('\\', "/"));
            } else {
                assert_eq!((for_the_shell(Path::new(bash)).as_str(), from_the_shell(bash)), (bash, PathBuf::from(bash)));
            }
        }
        let here = std::env::current_dir().unwrap();
        assert!(here.real().unwrap().is_absolute() && !here.real().unwrap().to_string_lossy().starts_with(r"\\?\"));
        assert!(id_of(&here).is_some() && id_of(&here) != id_of(here.parent().unwrap()));
    }
}
