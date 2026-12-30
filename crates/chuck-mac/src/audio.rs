//! Sound on a Mac: raw sound (16 bits, one channel) from stdin to the loudspeaker, and from the microphone to stdout. The same
//! program does it, called with another word: a Mac has none of its own that does.

use std::ffi::c_void;
use std::io::{Read, Write};
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

#[repr(C)]
struct Format {
    rate: f64,
    id: u32,
    flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

#[repr(C)]
struct Buffer {
    capacity: u32,
    data: *mut c_void,
    size: u32,
    user: *mut c_void,
    packets_capacity: u32,
    packets: *mut c_void,
    packet_count: u32,
}

type Queue = *mut c_void;

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioQueueNewOutput(f: *const Format, done: extern "C" fn(*mut c_void, Queue, *mut Buffer), user: *mut c_void, run: *const c_void, mode: *const c_void, flags: u32, q: *mut Queue) -> i32;
    fn AudioQueueNewInput(f: *const Format, came: extern "C" fn(*mut c_void, Queue, *mut Buffer, *const c_void, u32, *const c_void), user: *mut c_void, run: *const c_void, mode: *const c_void, flags: u32, q: *mut Queue) -> i32;
    fn AudioQueueAllocateBuffer(q: Queue, size: u32, b: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(q: Queue, b: *mut Buffer, n: u32, d: *const c_void) -> i32;
    fn AudioQueueStart(q: Queue, at: *const c_void) -> i32;
    fn AudioQueueStop(q: Queue, now: u8) -> i32;
    fn AudioQueueDispose(q: Queue, now: u8) -> i32;
}

fn format(rate: u32) -> Format {
    // ('lpcm', whole numbers with a sign, packed)
    Format { rate: f64::from(rate), id: 0x6c70_636d, flags: 4 | 8, bytes_per_packet: 2, frames_per_packet: 1, bytes_per_frame: 2, channels: 1, bits: 16, reserved: 0 }
}

fn ok(what: &str, code: i32) -> Result<(), String> {
    if code == 0 { Ok(()) } else { Err(format!("{what}: macOS says {code}")) }
}

/// Where the player tells what is heard at the moment, for whoever takes it out of the microphone again.
fn told() -> PathBuf {
    // SAFETY: only asks
    std::env::temp_dir().join(format!("chuck-played-{}.sock", unsafe { libc::getuid() }))
}

struct Free(*mut Buffer);
// SAFETY: a buffer of the queue's, handed from its thread to ours and back, and never used by both
unsafe impl Send for Free {}

extern "C" fn done(user: *mut c_void, _: Queue, b: *mut Buffer) {
    // SAFETY: the sender lives as long as the queue
    let _ = unsafe { &*(user as *const Sender<Free>) }.send(Free(b));
}

/// Raw sound from stdin to the loudspeaker, to its end.
pub fn play(rate: u32) -> Result<(), String> {
    const PIECE: u32 = 40; // ms
    let size = rate * PIECE / 1000 * 2;
    let (to, free) = channel::<Free>();
    let to = Box::new(to);
    let ear = UnixDatagram::unbound().ok();
    if let Some(e) = &ear { let _ = e.set_nonblocking(true); }
    let mut input = std::io::stdin().lock();
    // SAFETY: as Apple's documentation has it: buffers are the queue's, each filled only when it was given back
    unsafe {
        let mut q: Queue = std::ptr::null_mut();
        ok("the loudspeaker", AudioQueueNewOutput(&format(rate), done, (&raw const *to).cast_mut().cast(), std::ptr::null(), std::ptr::null(), 0, &mut q))?;
        let mut out = 0;
        for _ in 0..4 {
            let mut b: *mut Buffer = std::ptr::null_mut();
            ok("a buffer", AudioQueueAllocateBuffer(q, size, &mut b))?;
            (*b).size = 0;
            let _ = to.send(Free(b));
        }
        let mut started = false;
        for Free(b) in free.iter() {
            // (what was in it was heard just now)
            if (*b).size > 0 {
                out -= 1;
                if let Some(e) = &ear {
                    let _ = e.send_to(&to_16k(std::slice::from_raw_parts((*b).data.cast::<u8>(), (*b).size as usize), rate), told());
                }
            }
            let room = std::slice::from_raw_parts_mut((*b).data.cast::<u8>(), size as usize);
            let mut n = 0;
            while n < room.len() {
                match input.read(&mut room[n..]) { Ok(0) | Err(_) => break, Ok(m) => n += m }
            }
            (*b).size = (n & !1) as u32;
            if (*b).size == 0 {
                if out == 0 { break }
                if !started { started = true; ok("the loudspeaker", AudioQueueStart(q, std::ptr::null()))? }
                continue;
            }
            ok("the loudspeaker", AudioQueueEnqueueBuffer(q, b, 0, std::ptr::null()))?;
            out += 1;
            if !started && out >= 2 { started = true; ok("the loudspeaker", AudioQueueStart(q, std::ptr::null()))? }
        }
        AudioQueueStop(q, 0);
        std::thread::sleep(Duration::from_millis(60)); // (the last of it is still on its way out)
        AudioQueueDispose(q, 1);
    }
    Ok(())
}

/// The same sound at 16,000 a second.
fn to_16k(b: &[u8], rate: u32) -> Vec<u8> {
    let x: Vec<f32> = b.chunks_exact(2).map(|p| f32::from(i16::from_le_bytes([p[0], p[1]]))).collect();
    if x.is_empty() || rate == 16_000 { return b.to_vec() }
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

extern "C" fn came(user: *mut c_void, q: Queue, b: *mut Buffer, _: *const c_void, _: u32, _: *const c_void) {
    // SAFETY: as in `play`; the sound is copied out before the buffer goes back
    unsafe {
        let s = std::slice::from_raw_parts((*b).data.cast::<u8>(), (*b).size as usize).to_vec();
        let _ = (*(user as *const Sender<Vec<u8>>)).send(s);
        AudioQueueEnqueueBuffer(q, b, 0, std::ptr::null());
    }
}

/// The microphone to stdout, until nobody reads any more.
pub fn record(rate: u32) -> Result<(), String> {
    let (to, from) = channel::<Vec<u8>>();
    let to = Box::new(to);
    // SAFETY: as in `play`
    unsafe {
        let mut q: Queue = std::ptr::null_mut();
        ok("the microphone", AudioQueueNewInput(&format(rate), came, (&raw const *to).cast_mut().cast(), std::ptr::null(), std::ptr::null(), 0, &mut q))?;
        for _ in 0..4 {
            let mut b: *mut Buffer = std::ptr::null_mut();
            ok("a buffer", AudioQueueAllocateBuffer(q, rate / 50 * 2, &mut b))?;
            ok("a buffer", AudioQueueEnqueueBuffer(q, b, 0, std::ptr::null()))?;
        }
        ok("the microphone", AudioQueueStart(q, std::ptr::null()))?;
        let mut out = std::io::stdout().lock();
        for s in from.iter() {
            if out.write_all(&s).and_then(|()| out.flush()).is_err() { break }
        }
        AudioQueueDispose(q, 1);
    }
    Ok(())
}

/// What the loudspeaker plays of Chuck's, to stdout, 16,000 a second and without a gap: silence where he says nothing.
pub fn played() -> Result<(), String> {
    let at = told();
    let _ = std::fs::remove_file(&at);
    let s = UnixDatagram::bind(&at).map_err(|e| e.to_string())?;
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
        let mut piece = Vec::with_capacity(((due - n) * 2) as usize);
        for _ in 0..(due - n) * 2 { piece.push(waits.pop_front().unwrap_or(0)) }
        n = due;
        if out.write_all(&piece).and_then(|()| out.flush()).is_err() { break }
    }
    let _ = std::fs::remove_file(&at);
    Ok(())
}

/// Chuck called as one of these? -> how it ended
pub fn called(args: &[String]) -> Option<i32> {
    let rate = || args.get(1).and_then(|r| r.parse().ok()).unwrap_or(16_000);
    let r = match args.first()?.as_str() { "mac-play" => play(rate()), "mac-record" => record(rate()), "mac-played" => played(),
        // (for whoever wants to know whether a window came)
        "mac-windows" => { for w in crate::desk::windows() { println!("{} {} {} {} {} {}: {}", w.pid, w.at.x, w.at.y, w.at.w, w.at.h, w.program, w.title) } Ok(()) }
        _ => return None };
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
