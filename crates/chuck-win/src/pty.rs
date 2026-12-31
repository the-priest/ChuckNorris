//! A terminal of its own for a program that wants one: one that asks for a password, a game drawn in letters. Chuck's own program
//! makes it, called with another word, and what goes in and out of that one is what goes in and out of the terminal:
//!
//!   chuck.exe win-terminal 100x30 python game.py
//!
//! Within, it is called once more (`win-within`), as nobody else can say to that terminal that what is typed isn't to be repeated.

use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Console as C;
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading as T;

/// One word of a command line, as programs on Windows take it apart again.
fn word(out: &mut String, w: &str) {
    if !out.is_empty() {
        out.push(' ');
    }
    if !w.is_empty() && !w.contains([' ', '\t', '\n', '"']) {
        return out.push_str(w);
    }
    out.push('"');
    let mut strokes = 0;
    for c in w.chars() {
        match c {
            '\\' => strokes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', strokes + 1));
                strokes = 0;
            }
            _ => strokes = 0,
        }
        out.push(c);
    }
    out.extend(std::iter::repeat_n('\\', strokes));
    out.push('"');
}

fn pipe() -> std::io::Result<(File, File)> {
    let (mut r, mut w): (HANDLE, HANDLE) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: makes two ends that are ours from here on, and nobody inherits them
    unsafe {
        if CreatePipe(&mut r, &mut w, std::ptr::null(), 0) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok((File::from_raw_handle(r), File::from_raw_handle(w)))
    }
}

fn carry(mut from: impl Read, mut to: impl Write) {
    let mut b = [0u8; 8192];
    while let Ok(n @ 1..) = from.read(&mut b) {
        if to.write_all(&b[..n]).and_then(|()| to.flush()).is_err() {
            break;
        }
    }
}

/// What is typed, on its way in. (A line ends with a newline for whoever sends it. The Return key there is the other sign, and a
/// program that asks for a line waits for that one.)
struct Typed<R>(R);

impl<R: Read> Read for Typed<R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(b)?;
        b[..n].iter_mut().filter(|c| **c == b'\n').for_each(|c| *c = b'\r');
        Ok(n)
    }
}

/// `size`: columns x rows. -> how the program ended
fn terminal(size: &str, program: &[String]) -> std::io::Result<i32> {
    let (cols, rows) = size.split_once('x').and_then(|(c, r)| Some((c.parse().ok()?, r.parse().ok()?))).unwrap_or((100, 30));
    let ((its_in, our_in), (our_out, its_out)) = (pipe()?, pipe()?);
    let me = std::env::current_exe()?;
    let mut line = String::new();
    for w in [me.to_string_lossy().as_ref(), "win-within"].into_iter().chain(program.iter().map(String::as_str)) {
        word(&mut line, w);
    }
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    // SAFETY: as Microsoft's documentation has it: the list has the size it asked for and outlives the start, the handles are
    // ours, and the command line ends with a 0 and may be written to
    unsafe {
        let mut screen: C::HPCON = 0;
        let made = C::CreatePseudoConsole(C::COORD { X: cols, Y: rows }, its_in.as_raw_handle(), its_out.as_raw_handle(), 0, &mut screen);
        if made != 0 {
            return Err(std::io::Error::other(format!("Windows gives no terminal ({made:#x})")));
        }
        drop((its_in, its_out));
        let mut long = 0;
        T::InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut long);
        let mut list = vec![0usize; long.div_ceil(size_of::<usize>())];
        let mut how: T::STARTUPINFOEXW = std::mem::zeroed();
        how.StartupInfo.cb = size_of::<T::STARTUPINFOEXW>() as u32;
        // (else it gets what we read from and write to, and not the terminal)
        how.StartupInfo.dwFlags = T::STARTF_USESTDHANDLES;
        (how.StartupInfo.hStdInput, how.StartupInfo.hStdOutput, how.StartupInfo.hStdError) = (INVALID_HANDLE_VALUE, INVALID_HANDLE_VALUE, INVALID_HANDLE_VALUE);
        how.lpAttributeList = list.as_mut_ptr().cast();
        let mut is: T::PROCESS_INFORMATION = std::mem::zeroed();
        let begun = T::InitializeProcThreadAttributeList(how.lpAttributeList, 1, 0, &mut long) != 0
            && T::UpdateProcThreadAttribute(how.lpAttributeList, 0, T::PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize, screen as *const _, size_of::<C::HPCON>(), std::ptr::null_mut(), std::ptr::null()) != 0
            && T::CreateProcessW(std::ptr::null(), line.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, T::EXTENDED_STARTUPINFO_PRESENT, std::ptr::null(), std::ptr::null(), &how.StartupInfo, &mut is) != 0;
        if !begun {
            let e = std::io::Error::last_os_error();
            C::ClosePseudoConsole(screen);
            return Err(e);
        }
        let (child, _thread) = (OwnedHandle::from_raw_handle(is.hProcess), OwnedHandle::from_raw_handle(is.hThread));
        // (its end stays open to the last: a terminal whose keyboard is gone closes)
        let keys = our_in.try_clone();
        std::thread::spawn(move || { if let Ok(k) = keys { carry(Typed(std::io::stdin()), k) } });
        let out = std::thread::spawn(move || carry(our_out, std::io::stdout()));
        T::WaitForSingleObject(child.as_raw_handle(), T::INFINITE);
        let mut code = 0;
        T::GetExitCodeProcess(child.as_raw_handle(), &mut code);
        // (what is still on its way out comes first)
        C::ClosePseudoConsole(screen);
        let _ = out.join();
        drop(our_in);
        Ok(code as i32)
    }
}

/// In the new terminal: the program itself, with what is typed not said once more.
fn within(program: &[String]) -> std::io::Result<i32> {
    unsafe extern "system" fn not_ours(_: u32) -> i32 {
        1
    }
    // SAFETY: a function that is always there. (Ctrl-C is for the program: this one goes on, to say how that ended)
    unsafe { C::SetConsoleCtrlHandler(Some(not_ours), 1) };
    if let Some(m) = crate::term::mode() {
        crate::term::set(crate::term::unseen(m));
    }
    crate::term::colours();
    let (first, rest) = program.split_first().ok_or_else(|| std::io::Error::other("which program?"))?;
    Ok(std::process::Command::new(first).args(rest).status()?.code().unwrap_or(-1))
}

/// Chuck called as one of these? -> how it ended
pub fn called(args: &[String]) -> Option<i32> {
    let r = match args.first()?.as_str() {
        "win-terminal" => terminal(args.get(1)?, &args[2..]),
        "win-within" => within(&args[1..]),
        _ => return None,
    };
    Some(r.unwrap_or_else(|e| { eprintln!("{e}"); 127 }))
}

/// The program that is to be called so: Chuck's, for the terminal. (A test says which.)
pub fn who() -> Option<std::path::PathBuf> {
    std::env::var_os("CHUCK_SELF").map(Into::into).or_else(|| crate::for_the_terminal().ok()
        .filter(|p| p.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("chuck") || n.eq_ignore_ascii_case("chuckw"))))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_that_is_sent_ends_with_the_return_key() {
        let mut o = String::new();
        std::io::Read::read_to_string(&mut super::Typed("Ada\ny\n".as_bytes()), &mut o).unwrap();
        assert_eq!(o, "Ada\ry\r");
    }

    #[test]
    fn a_line_comes_apart_as_it_was_put_together() {
        let line = |w: &[&str]| { let mut o = String::new(); w.iter().for_each(|w| super::word(&mut o, w)); o };
        assert_eq!(line(&["a", "b c", "", "d"]), r#"a "b c" "" d"#);
        assert_eq!(line(&[r#"say "hi""#, r"C:\a b\", r"C:\x\"]), r#""say \"hi\"" "C:\a b\\" C:\x\"#);
        assert_eq!(line(&[r#"a\" b"#]), r#""a\\\" b""#);
    }
}
