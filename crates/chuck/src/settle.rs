//! `chuck settle PROGRAM LIB OUT`: the window that brings its own GTK (tools/portable.sh) is put in its place by the
//! installer. A program can't say "my libraries are beside me" to every kind of Linux, only where they are; so there
//! is room for that in it, and this writes it in. What comes out is one program like any other: it starts by its own
//! name, finds itself, and what it starts knows nothing of its libraries.

use chuck_win::names::Real;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const LOADERS: &[&str] = &["ld-linux-x86-64.so.2", "ld-linux-aarch64.so.1"];

pub fn cmd(args: &[String]) -> i32 {
    let r = match args {
        // (the entry in file managers' menus)
        [what, launch] if what == "menus" => crate::menus::put(launch).map(|_| ()).map_err(|e| e.to_string()),
        [program, lib, out] => settle(Path::new(program), Path::new(lib), Path::new(out)),
        _ => Err("chuck settle PROGRAM LIB OUT (install.sh does this)".into()),
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("chuck: {e}");
            1
        }
    }
}

fn find(bytes: &[u8], mark: &[u8]) -> Option<usize> {
    (0..bytes.len().saturating_sub(mark.len() - 1)).find(|i| bytes[*i] == mark[0] && bytes[*i..].starts_with(mark))
}

/// `what` where the room that begins with `mark` is, the rest of it empty. -> how often
fn write_in(bytes: &mut [u8], mark: &[u8], what: &[u8]) -> Result<usize, String> {
    let (mut at, mut n) = (0, 0);
    while let Some(i) = find(&bytes[at..], mark).map(|i| at + i) {
        at = i + mark.len();
        // (the mark is in this program's own words too, without any room behind it)
        let room = mark.len() + bytes[at..].iter().take_while(|b| **b == b'_').count();
        if room < mark.len() + 900 || bytes.get(i + room) != Some(&0) {
            continue;
        }
        if what.len() >= room {
            return Err(format!("the way to {} is too long", String::from_utf8_lossy(what)));
        }
        bytes[i..i + room].fill(0);
        bytes[i..i + what.len()].copy_from_slice(what);
        n += 1;
    }
    Ok(n)
}

fn settle(program: &Path, lib: &Path, out: &Path) -> Result<(), String> {
    let lib = lib.real().map_err(|e| format!("{}: {e}", lib.display()))?;
    // (a `:` parts one folder from the next in there, and `$` begins a word)
    if lib.as_os_str().as_bytes().iter().any(|b| b":;$\n\"\\".contains(b)) {
        return Err(format!("no program can be told of libraries in {}", lib.display()));
    }
    let ld = LOADERS.iter().map(|n| lib.join(n)).find(|p| p.is_file()).ok_or_else(|| format!("there is no loader in {}", lib.display()))?;
    let what = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let mut b = std::fs::read(program).map_err(|e| what(program, e))?;
    let n = (write_in(&mut b, b"/CHUCK-LOADER/", ld.as_os_str().as_bytes())?, write_in(&mut b, b"/CHUCK-LIBRARIES/", lib.as_os_str().as_bytes())?);
    if n.0 == 0 || n.1 == 0 {
        return Err(format!("{} isn't one that brings its own libraries", program.display()));
    }
    let list = lib.join("loaders.cache.in");
    let t = std::fs::read_to_string(&list).map_err(|e| what(&list, e))?.replace("@LIB@", &lib.to_string_lossy());
    let new = lib.join(".loaders.cache.new");
    std::fs::write(&new, t).and_then(|()| std::fs::rename(&new, lib.join("loaders.cache"))).map_err(|e| what(&new, e))?;
    std::fs::write(out, b).and_then(|()| std::fs::set_permissions(out, PermissionsExt::from_mode(0o755))).map_err(|e| what(out, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_is_written_where_there_is_room_for_it() {
        let room = |m: &str| [m.as_bytes(), &[b'_'; 1000], b"\0"].concat();
        let mut b = [[b"abc /CHUCK-LOADER/ in words".to_vec(), vec![b'w'; 3000], vec![0]].concat(), room("/CHUCK-LOADER/"), b"xyz".to_vec(), room("/CHUCK-LIBRARIES/")].concat();
        let len = b.len();
        assert_eq!(write_in(&mut b, b"/CHUCK-LOADER/", b"/home/a b/ld.so"), Ok(1));
        assert_eq!(b.len(), len);
        let s = String::from_utf8(b.clone()).unwrap();
        assert!(s.starts_with("abc /CHUCK-LOADER/ in words") && s.contains("www\0/home/a b/ld.so\0\0") && s.contains("\0xyz/CHUCK-LIBRARIES/___"), "{s}");
        assert!(write_in(&mut b, b"/CHUCK-LIBRARIES/", &[b'x'; 2000]).unwrap_err().contains("too long"));
        assert_eq!(write_in(&mut b, b"/CHUCK-LOADER/", b"x"), Ok(0));
    }
}
