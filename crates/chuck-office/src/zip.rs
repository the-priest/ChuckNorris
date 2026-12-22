//! The container Office files are: a zip, read and written. Only what these
//! files use (stored and deflated entries, no encryption, no zip64).

use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression, Crc};
use std::io::{Read, Write};

/// More than this unpacked is refused: a small file can claim to hold
/// anything.
const MOST: u64 = 400 << 20;

pub struct Entry {
    pub name: String,
    pub data: Vec<u8>,
}

/// What is in it: names and sizes, nothing unpacked.
pub fn list(b: &[u8]) -> Result<Vec<(String, u64)>, String> {
    Ok(directory(b)?.into_iter().map(|e| (e.name, e.size as u64)).collect())
}

struct Found {
    name: String,
    method: u16,
    packed: usize,
    size: usize,
    at: usize,
}

fn n16(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn n32(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn directory(b: &[u8]) -> Result<Vec<Found>, String> {
    let bad = || "the file is damaged (its list of contents can't be read)".to_string();
    // the end record is in the last 64 KB (a comment may follow it)
    let from = b.len().saturating_sub(66_000);
    let end = (from..b.len().saturating_sub(21)).rev().find(|&i| b[i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let (count, mut at) = (n16(b, end + 10).ok_or_else(bad)?, n32(b, end + 16).ok_or_else(bad)?);
    let mut out = Vec::new();
    for _ in 0..count {
        if !b.get(at..).is_some_and(|r| r.starts_with(b"PK\x01\x02")) {
            return Err(bad());
        }
        let f = |o| n16(b, at + o).ok_or_else(bad);
        let (method, name, extra, note) = (f(10)?, f(28)?, f(30)?, f(32)?);
        let raw = b.get(at + 46..at + 46 + name).ok_or_else(bad)?;
        out.push(Found { name: String::from_utf8_lossy(raw).into_owned(), method: method as u16,
                         packed: n32(b, at + 20).ok_or_else(bad)?, size: n32(b, at + 24).ok_or_else(bad)?, at: n32(b, at + 42).ok_or_else(bad)? });
        at += 46 + name + extra + note;
    }
    Ok(out)
}

/// Unpack all of it.
pub fn unpack(b: &[u8]) -> Result<Vec<Entry>, String> {
    let mut total = 0u64;
    let mut out = Vec::new();
    for f in directory(b)? {
        let bad = || format!("the file is damaged ({} can't be read)", f.name);
        let start = f.at + 30 + n16(b, f.at + 26).ok_or_else(bad)? + n16(b, f.at + 28).ok_or_else(bad)?;
        let raw = b.get(start..start + f.packed).ok_or_else(bad)?;
        let data = match f.method {
            0 => raw.to_vec(),
            8 => {
                let mut d = Vec::with_capacity(f.size.min(1 << 24));
                DeflateDecoder::new(raw).take(MOST - total.min(MOST) + 1).read_to_end(&mut d).map_err(|_| bad())?;
                d
            }
            _ => return Err(format!("{} is packed in a way this can't read", f.name)),
        };
        total += data.len() as u64;
        if total > MOST {
            return Err("it unpacks to more than 400 MB: refused".into());
        }
        out.push(Entry { name: f.name, data });
    }
    Ok(out)
}

/// Pack `entries`, in order. The same contents give the same bytes.
pub fn pack(entries: &[Entry]) -> Vec<u8> {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    for e in entries {
        let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
        let _ = z.write_all(&e.data);
        let packed = z.finish().unwrap_or_default();
        let (method, body): (u16, &[u8]) = if packed.len() < e.data.len() { (8, &packed) } else { (0, &e.data) };
        let mut crc = Crc::new();
        crc.update(&e.data);
        let at = out.len() as u32;
        // version, flags (names are UTF-8), method, time and date (1980-01-01), sums and sizes, name
        let mut head = Vec::new();
        for n in [20u16, 0x0800, method, 0, 0x0021] {
            head.extend(n.to_le_bytes());
        }
        for n in [crc.sum(), body.len() as u32, e.data.len() as u32] {
            head.extend(n.to_le_bytes());
        }
        head.extend((e.name.len() as u16).to_le_bytes());
        head.extend(0u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(e.name.as_bytes());
        out.extend(body);
        dir.extend(b"PK\x01\x02");
        dir.extend(20u16.to_le_bytes());
        dir.extend(&head);
        dir.extend([0u8; 10]); // note, disk, attributes
        dir.extend(at.to_le_bytes());
        dir.extend(e.name.as_bytes());
    }
    let at = out.len() as u32;
    out.extend(&dir);
    out.extend(b"PK\x05\x06");
    for n in [0u16, 0, entries.len() as u16, entries.len() as u16] {
        out.extend(n.to_le_bytes());
    }
    out.extend((dir.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// A file made anew in one step: never half of it, whatever happens.
pub fn replace(path: &std::path::Path, b: &[u8]) -> Result<(), String> {
    let path = std::fs::canonicalize(path).unwrap_or(path.to_path_buf());
    let tmp = path.with_file_name(format!(".{}.chuck", path.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
    let done = std::fs::write(&tmp, b).and_then(|_| {
        if let Ok(m) = std::fs::metadata(&path) {
            std::fs::set_permissions(&tmp, m.permissions())?;
        }
        std::fs::rename(&tmp, &path)
    });
    done.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("couldn't write {}: {e}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_in_comes_out() {
        let e = vec![Entry { name: "a/é.xml".into(), data: "<x>".repeat(900).into_bytes() }, Entry { name: "b".into(), data: vec![1, 2] },
                     Entry { name: "empty".into(), data: vec![] }];
        let z = pack(&e);
        let back = unpack(&z).unwrap();
        assert_eq!(back.iter().map(|e| (&e.name, &e.data)).collect::<Vec<_>>(), e.iter().map(|e| (&e.name, &e.data)).collect::<Vec<_>>());
        assert_eq!(list(&z).unwrap()[0], ("a/é.xml".to_string(), 2700));
        // cut or scrambled: an error, never a crash
        for n in 0..z.len() {
            let _ = unpack(&z[..n]);
            let mut y = z.clone();
            y[n] ^= 0xff;
            let _ = unpack(&y);
        }
    }
}
