//! Sound on Windows: raw sound (16 bits, one channel) from stdin to the loudspeaker, and from the microphone to stdout. The same
//! program does it, called with another word: Windows has none of its own that does.

use std::io::{Read, Write};
use std::net::UdpSocket;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Media::Audio as A;
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const HEADER: u32 = size_of::<A::WAVEHDR>() as u32;

fn format(rate: u32) -> A::WAVEFORMATEX {
    A::WAVEFORMATEX { wFormatTag: A::WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 }
}

fn ok(what: &str, code: u32) -> Result<(), String> {
    match code {
        0 => Ok(()),
        2 | 6 => Err(format!("{what}: this computer has none, or it is switched off in Windows' settings (Privacy & security, for the microphone)")),
        4 => Err(format!("{what}: another program keeps it for itself")),
        c => Err(format!("{what}: Windows says {c}")),
    }
}

/// Where the player tells what is heard at the moment, for whoever takes it out of the microphone again: the number of a
/// socket of this computer's own, in a file.
fn told() -> PathBuf {
    std::env::temp_dir().join("chuck-played.port")
}

/// A signal that something is ready.
struct Bell(HANDLE);

impl Bell {
    fn new() -> Bell {
        // SAFETY: one of our own, without a name
        Bell(unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) })
    }

    fn wait(&self, ms: u32) {
        // SAFETY: open as long as this is there
        unsafe { WaitForSingleObject(self.0, ms) };
    }
}

impl Drop for Bell {
    fn drop(&mut self) {
        // SAFETY: ours
        unsafe { CloseHandle(self.0) };
    }
}

/// Raw sound from stdin to the loudspeaker, to its end.
pub fn play(rate: u32) -> Result<(), String> {
    const PIECE: u32 = 40; // ms
    let size = (rate * PIECE / 1000 * 2) as usize;
    let bell = Bell::new();
    let ear = std::fs::read_to_string(told()).ok().and_then(|p| p.trim().parse::<u16>().ok()).and_then(|port| {
        let s = UdpSocket::bind("127.0.0.1:0").ok()?;
        s.connect(("127.0.0.1", port)).ok()?;
        let _ = s.set_nonblocking(true);
        Some(s)
    });
    let mut input = std::io::stdin().lock();
    let mut room = vec![vec![0u8; size]; 5];
    // SAFETY: the pieces and what describes them stay where they are until the loudspeaker is closed, and each is written to
    // only when it was given back
    unsafe {
        let mut out: A::HWAVEOUT = std::mem::zeroed();
        ok("the loudspeaker", A::waveOutOpen(&mut out, A::WAVE_MAPPER, &format(rate), bell.0 as usize, 0, A::CALLBACK_EVENT))?;
        let mut all: Vec<A::WAVEHDR> = room.iter_mut().map(|b| A::WAVEHDR { lpData: b.as_mut_ptr(), dwBufferLength: size as u32, ..std::mem::zeroed() }).collect();
        for h in &mut all {
            ok("the loudspeaker", A::waveOutPrepareHeader(out, h, HEADER))?;
        }
        let (mut at, mut over) = (0, false);
        let mut busy = vec![false; all.len()];
        while !over || busy.iter().any(|b| *b) {
            // (each in its turn: they are heard in this order)
            if busy[at] {
                if (&raw const all[at].dwFlags).read_volatile() & A::WHDR_DONE == 0 {
                    bell.wait(100);
                    continue;
                }
                busy[at] = false;
                if let Some(e) = &ear {
                    let _ = e.send(&to_16k(&room[at][..all[at].dwBufferLength as usize], rate));
                }
            }
            if !over {
                let mut n = 0;
                while n < size {
                    match input.read(&mut room[at][n..]) { Ok(0) | Err(_) => break, Ok(m) => n += m }
                }
                n &= !1;
                over = n < size;
                if n > 0 {
                    all[at].dwBufferLength = n as u32;
                    all[at].dwFlags &= !A::WHDR_DONE;
                    ok("the loudspeaker", A::waveOutWrite(out, &mut all[at], HEADER))?;
                    busy[at] = true;
                }
            }
            at = (at + 1) % all.len();
        }
        for h in &mut all {
            A::waveOutUnprepareHeader(out, h, HEADER);
        }
        A::waveOutClose(out);
    }
    Ok(())
}

/// The same sound at 16,000 a second.
fn to_16k(b: &[u8], rate: u32) -> Vec<u8> {
    let x: Vec<f32> = b.chunks_exact(2).map(|p| f32::from(i16::from_le_bytes([p[0], p[1]]))).collect();
    if x.is_empty() || rate == 16_000 {
        return b.to_vec();
    }
    let k = rate as f32 / 16_000.0;
    let n = (x.len() as f32 / k) as usize;
    (0..n).flat_map(|i| {
        // (each new one is the mean of those it is made of)
        let (a, z) = (i as f32 * k, (i + 1) as f32 * k);
        let (mut s, mut w, mut j) = (0.0, 0.0, a as usize);
        while (j as f32) < z && j < x.len() {
            let part = (z.min(j as f32 + 1.0) - a.max(j as f32)).max(0.0);
            (s, w, j) = (s + x[j] * part, w + part, j + 1);
        }
        ((s / w.max(1e-6)) as i16).to_le_bytes()
    }).collect()
}

/// The microphone to stdout, until nobody reads any more.
pub fn record(rate: u32) -> Result<(), String> {
    let bell = Bell::new();
    let size = (rate / 50 * 2) as usize;
    let mut room = vec![vec![0u8; size]; 16];
    // SAFETY: as in `play`
    unsafe {
        let mut from: A::HWAVEIN = std::mem::zeroed();
        ok("the microphone", A::waveInOpen(&mut from, A::WAVE_MAPPER, &format(rate), bell.0 as usize, 0, A::CALLBACK_EVENT))?;
        let mut all: Vec<A::WAVEHDR> = room.iter_mut().map(|b| A::WAVEHDR { lpData: b.as_mut_ptr(), dwBufferLength: size as u32, ..std::mem::zeroed() }).collect();
        for h in &mut all {
            ok("the microphone", A::waveInPrepareHeader(from, h, HEADER))?;
            ok("the microphone", A::waveInAddBuffer(from, h, HEADER))?;
        }
        ok("the microphone", A::waveInStart(from))?;
        let mut out = std::io::stdout().lock();
        let mut at = 0;
        loop {
            if (&raw const all[at].dwFlags).read_volatile() & A::WHDR_DONE == 0 {
                bell.wait(500);
                continue;
            }
            if out.write_all(&room[at][..all[at].dwBytesRecorded as usize]).and_then(|()| out.flush()).is_err() {
                break;
            }
            all[at].dwFlags &= !A::WHDR_DONE;
            ok("the microphone", A::waveInAddBuffer(from, &mut all[at], HEADER))?;
            at = (at + 1) % all.len();
        }
        A::waveInReset(from);
        A::waveInClose(from);
    }
    Ok(())
}

/// What the loudspeaker plays of Chuck's, to stdout, 16,000 a second and without a gap: silence where he says nothing.
pub fn played() -> Result<(), String> {
    let s = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = s.local_addr().map_err(|e| e.to_string())?.port();
    std::fs::write(told(), port.to_string()).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_millis(10))).map_err(|e| e.to_string())?;
    let mut out = std::io::stdout().lock();
    let (mut waits, mut b) = (std::collections::VecDeque::<u8>::new(), vec![0u8; 65536]);
    let (begun, mut n) = (Instant::now(), 0u64);
    loop {
        if let Ok(m) = s.recv(&mut b) {
            // (more than half a second behind: what is old is of no use)
            waits.extend(&b[..m]);
            while waits.len() > 16_000 { waits.pop_front(); }
        }
        let due = begun.elapsed().as_millis() as u64 * 16;
        if due < n + 320 { continue }
        let piece: Vec<u8> = (0..(due - n) * 2).map(|_| waits.pop_front().unwrap_or(0)).collect();
        n = due;
        if out.write_all(&piece).and_then(|()| out.flush()).is_err() { break }
    }
    // (another one may be listening by now)
    if std::fs::read_to_string(told()).is_ok_and(|p| p.trim() == port.to_string()) {
        let _ = std::fs::remove_file(told());
    }
    Ok(())
}

/// A sound file, to its end.
fn play_file(p: &str) -> Result<(), String> {
    // SAFETY: the name ends with a 0
    let ok = unsafe { A::PlaySoundW(crate::ffi::wide(p).as_ptr(), std::ptr::null_mut(), A::SND_FILENAME | A::SND_SYNC | A::SND_NODEFAULT) };
    if ok != 0 { Ok(()) } else { Err(format!("{p} can't be played")) }
}

/// Chuck called as one of these? -> how it ended
pub fn called(args: &[String]) -> Option<i32> {
    let rate = || args.get(1).and_then(|r| r.parse().ok()).unwrap_or(16_000);
    let r = match args.first()?.as_str() {
        "win-play" => play(rate()),
        "win-play-file" => play_file(args.get(1)?),
        "win-record" => record(rate()),
        "win-played" => played(),
        // (for whoever wants to know whether a window came)
        "win-windows" => {
            for w in crate::desk::windows() {
                println!("{} {} {} {} {} {}: {}", w.pid, w.at.x, w.at.y, w.at.w, w.at.h, w.program, w.title);
            }
            Ok(())
        }
        _ => return None,
    };
    Some(r.map_or_else(|e| { eprintln!("{e}"); 1 }, |()| 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_made_slower() {
        let tone: Vec<u8> = (0..2400).flat_map(|i| (((f64::from(i) * 0.05).sin() * 9000.0) as i16).to_le_bytes()).collect();
        let s = to_16k(&tone, 24_000);
        assert_eq!(s.len(), 3200);
        let loud = |b: &[u8]| b.chunks_exact(2).map(|p| f64::from(i16::from_le_bytes([p[0], p[1]])).powi(2)).sum::<f64>() / (b.len() / 2) as f64;
        assert!((loud(&s) / loud(&tone) - 1.0).abs() < 0.1);
    }
}
