//! Files with a password on them, opened with the one the user gave: Office's
//! (the two ways it has locked since 2007), LibreOffice's and PDFs. What comes
//! out is the file as it would be without. [`shut`] locks one.

use crate::xml::{attr, bits, local, Bit};
use crate::zip::Entry;
use aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use base64::Engine;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};

/// What is said of a file that can't be read without its password.
pub const LOCKED: &str = "it is locked with a password";
pub const WRONG: &str = "that password doesn't open it";

/// What the old container of Office starts with; a locked new file is in one.
pub const OLD: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];

/// The same file without its password.
pub fn open(b: &[u8], password: &str) -> Result<Vec<u8>, String> {
    if b.starts_with(&OLD) {
        let info = stream(b, "EncryptionInfo").ok_or("it is in the old Office format, whose passwords can't be opened here: LibreOffice's window can")?;
        let data = stream(b, "EncryptedPackage").ok_or("a part of it is missing")?;
        return office(&info, &data, password);
    }
    if b.starts_with(b"PK") {
        return open_document(crate::zip::unpack(b)?, password);
    }
    crate::pdf::Pdf::read_with(b.to_vec(), Some(password)).map(|p| p.save())
}

/// Which files [`shut`] locks.
pub fn can(ext: &str) -> bool {
    matches!(ext, "docx" | "docm" | "dotx" | "xlsx" | "xlsm" | "xltx" | "pptx" | "pptm" | "ppsx" | "pdf")
}

/// Is it one that asks for a password?
pub fn is(b: &[u8]) -> bool {
    if b.starts_with(&OLD) {
        return stream(b, "EncryptionInfo").is_some();
    }
    if b.starts_with(b"PK") {
        // (only LibreOffice's have a manifest, and those that aren't locked are seldom unpacked twice for it)
        return crate::zip::list(b).is_ok_and(|l| l.iter().any(|f| f.0 == "META-INF/manifest.xml"))
            && crate::zip::unpack(b).is_ok_and(|f| manifest(&f).is_some_and(|m| m.contains("encryption-data")));
    }
    if !b.starts_with(b"%PDF") {
        return false;
    }
    crate::pdf::Pdf::read(b.to_vec()).err().is_some_and(|e| e == LOCKED)
}

// ── the old container ────────────────────────────────────────────────────

fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// The sectors after `from`, one after the other.
fn chain(from: u32, table: &[u32], piece: impl Fn(u32) -> Option<Vec<u8>>) -> Vec<u8> {
    let (mut at, mut o, mut n) = (from, Vec::new(), 0);
    while at < 0xffff_fffa && n <= table.len() {
        let Some(p) = piece(at) else { break };
        o.extend(p);
        at = table.get(at as usize).copied().unwrap_or(u32::MAX);
        n += 1;
    }
    o
}

/// A file's streams: (name, its bytes).
fn streams(b: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let size = 1usize << u16_at(b, 30)?.clamp(7, 16);
    let mini = 1usize << u16_at(b, 32)?.clamp(4, 12);
    let sector = |n: u32| {
        let i = (n as usize).checked_add(1)?.checked_mul(size)?;
        // (the last one may be cut short)
        b.get(i..(i + size).min(b.len())).filter(|s| !s.is_empty()).map(|s| s.to_vec())
    };
    let words = |v: Vec<u8>| v.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<u32>>();
    let mut fats: Vec<u32> = (0..109).filter_map(|i| u32_at(b, 76 + 4 * i)).collect();
    let (mut more, mut turns) = (u32_at(b, 68)?, 0);
    while more < 0xffff_fffa && turns < 10_000 {
        let mut w = words(sector(more)?);
        more = w.pop()?;
        fats.extend(w);
        turns += 1;
    }
    let table: Vec<u32> = fats.into_iter().filter(|n| *n < 0xffff_fffa).filter_map(sector).flat_map(words).collect();
    let dir = chain(u32_at(b, 48)?, &table, sector);
    let small = words(chain(u32_at(b, 60)?, &table, sector));
    let entries: Vec<(String, u8, u32, usize)> = dir.as_chunks::<128>().0.iter().filter_map(|e| {
        let n = u16_at(e, 64)?.min(64);
        let name = String::from_utf16_lossy(&e[..n.saturating_sub(2)].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
        Some((name, e[66], u32_at(e, 116)?, u32_at(e, 120)? as usize))
    }).collect();
    let root = entries.iter().find(|e| e.1 == 5)?;
    let inside = chain(root.2, &table, sector);
    Some(entries.iter().filter(|e| e.1 == 2).map(|(name, _, from, long)| {
        let mut d = if *long < u32_at(b, 56).unwrap_or(4096) as usize {
            chain(*from, &small, |n| { let i = n as usize * mini; inside.get(i..(i + mini).min(inside.len())).filter(|s| !s.is_empty()).map(|s| s.to_vec()) })
        } else { chain(*from, &table, sector) };
        d.truncate(*long);
        (name.clone(), d)
    }).collect())
}

fn stream(b: &[u8], name: &str) -> Option<Vec<u8>> {
    streams(b)?.into_iter().find(|s| s.0 == name).map(|s| s.1)
}

/// What an old Office file really is, whatever it is called.
pub fn old_kind(b: &[u8]) -> Option<&'static str> {
    let names: Vec<String> = streams(b)?.into_iter().map(|s| s.0).collect();
    let has = |n: &str| names.iter().any(|x| x == n);
    Some(if has("Workbook") || has("Book") { "xls" } else if has("WordDocument") { "doc" } else if has("PowerPoint Document") { "ppt" } else { return None })
}

/// Streams of 4 KB and more in a container of their own.
fn container(parts: &[(&str, &[u8])]) -> Vec<u8> {
    const END: u32 = 0xffff_fffe;
    const FREE: u32 = u32::MAX;
    // (both are too long for the sectors within sectors)
    let parts: Vec<(&str, usize, Vec<u8>)> = parts.iter().map(|(n, d)| {
        let mut v = d.to_vec();
        v.resize(d.len().next_multiple_of(512), 0);
        (*n, d.len(), v)
    }).collect();
    let data: usize = parts.iter().map(|p| p.2.len() / 512).sum();
    // the folder comes first, then the parts, then the table and the table's table
    let mut fat = 1;
    let mut difat = 0;
    while fat * 128 < 1 + data + fat + difat {
        fat += 1;
        difat = fat.saturating_sub(109).div_ceil(127);
    }
    let mut table: Vec<u32> = vec![END];
    let mut dir = Vec::new();
    let mut entry = |name: &str, kind: u8, child: u32, right: u32, from: u32, long: u64| {
        let mut e = vec![0u8; 128];
        let w: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        e[..w.len()].copy_from_slice(&w);
        e[64..66].copy_from_slice(&(w.len() as u16).to_le_bytes());
        e[66] = kind;
        e[67] = u8::from(child != FREE || right != FREE);
        e[68..72].copy_from_slice(&FREE.to_le_bytes());
        e[72..76].copy_from_slice(&right.to_le_bytes());
        e[76..80].copy_from_slice(&child.to_le_bytes());
        e[116..120].copy_from_slice(&from.to_le_bytes());
        e[120..128].copy_from_slice(&long.to_le_bytes());
        dir.extend(e);
    };
    entry("Root Entry", 5, 1, FREE, END, 0);
    for (i, (name, long, d)) in parts.iter().enumerate() {
        let from = table.len() as u32;
        let n = (d.len() / 512) as u32;
        table.extend((1..n).map(|k| from + k).chain([END]));
        entry(name, 2, FREE, if i + 1 < parts.len() { i as u32 + 2 } else { FREE }, from, *long as u64);
    }
    dir.resize(512, 0);
    let at = table.len() as u32;
    table.extend(std::iter::repeat_n(0xffff_fffd, fat).chain(std::iter::repeat_n(0xffff_fffc, difat)));
    table.resize(fat * 128, FREE);
    let mut o = OLD.to_vec();
    o.resize(24, 0);
    for v in [0x3eu16, 3, 0xfffe, 9, 6, 0, 0, 0] {
        o.extend(v.to_le_bytes());
    }
    for v in [0, fat as u32, 0, 0, 4096, END, 0, if difat > 0 { at + fat as u32 } else { END }, difat as u32] {
        o.extend(v.to_le_bytes());
    }
    let fats: Vec<u32> = (0..fat as u32).map(|i| at + i).collect();
    (0..109).for_each(|i| o.extend(fats.get(i).copied().unwrap_or(FREE).to_le_bytes()));
    o.extend(dir);
    parts.iter().for_each(|p| o.extend(&p.2));
    table.iter().for_each(|v| o.extend(v.to_le_bytes()));
    for (i, c) in fats.get(109..).unwrap_or(&[]).chunks(127).enumerate() {
        let next = if i + 1 < difat { at + (fat + i + 1) as u32 } else { END };
        (0..127).for_each(|k| o.extend(c.get(k).copied().unwrap_or(FREE).to_le_bytes()));
        o.extend(next.to_le_bytes());
    }
    o
}

// ── the ciphers ──────────────────────────────────────────────────────────

/// One block after the other through AES. `back`: from the locked to the open.
fn blocks(key: &[u8], d: &mut [u8], back: bool, mut each: impl FnMut(&mut [u8], &dyn Fn(&mut [u8]))) {
    macro_rules! with { ($c:ty) => {{
        let c = <$c>::new(GenericArray::from_slice(key));
        let one = move |b: &mut [u8]| if back { c.decrypt_block(GenericArray::from_mut_slice(b)) } else { c.encrypt_block(GenericArray::from_mut_slice(b)) };
        d.chunks_exact_mut(16).for_each(|b| each(b, &one));
    }} }
    match key.len() {
        16 => with!(aes::Aes128),
        24 => with!(aes::Aes192),
        32 => with!(aes::Aes256),
        _ => {}
    }
}

/// Whole blocks, each mixed with the one before.
pub(crate) fn cbc(key: &[u8], iv: &[u8], d: &[u8]) -> Vec<u8> {
    let mut o = d[..d.len() / 16 * 16].to_vec();
    let mut before = iv.to_vec();
    blocks(key, &mut o, true, |b, one| {
        let was = b.to_vec();
        one(b);
        b.iter_mut().zip(&before).for_each(|(x, y)| *x ^= y);
        before = was;
    });
    o
}

/// The way there.
pub(crate) fn cbc_shut(key: &[u8], iv: &[u8], d: &[u8]) -> Vec<u8> {
    let mut o = d.to_vec();
    o.resize(d.len().next_multiple_of(16), 0);
    let mut before = iv.to_vec();
    blocks(key, &mut o, false, |b, one| {
        b.iter_mut().zip(&before).for_each(|(x, y)| *x ^= y);
        one(b);
        before = b.to_vec();
    });
    o
}

/// GCM without its seal: a wrong key shows by itself.
fn counted(key: &[u8], iv: &[u8], d: &[u8]) -> Vec<u8> {
    let mut mask = vec![0u8; d.len().next_multiple_of(16)];
    let mut n = 1u32;
    blocks(key, &mut mask, false, |b, one| {
        n = n.wrapping_add(1);
        b[..12].copy_from_slice(&iv[..12]);
        b[12..].copy_from_slice(&n.to_be_bytes());
        one(b);
    });
    d.iter().zip(mask).map(|(a, b)| a ^ b).collect()
}

fn hash(how: &str, parts: &[&[u8]]) -> Vec<u8> {
    fn of<D: Digest>(parts: &[&[u8]]) -> Vec<u8> {
        parts.iter().fold(D::new(), |h, p| h.chain_update(p)).finalize().to_vec()
    }
    match how {
        "SHA1" | "SHA-1" => of::<Sha1>(parts),
        "SHA256" | "SHA-256" => of::<Sha256>(parts),
        "SHA384" | "SHA-384" => of::<Sha384>(parts),
        _ => of::<Sha512>(parts),
    }
}

// ── Word, Excel, PowerPoint ──────────────────────────────────────────────

const ASK: [u8; 8] = [0xfe, 0xa7, 0xd2, 0x76, 0x3b, 0x4b, 0x9e, 0x79];
const ANSWER: [u8; 8] = [0xd7, 0xaa, 0x0f, 0x6d, 0x30, 0x61, 0x34, 0x4e];
const KEY: [u8; 8] = [0x14, 0x6e, 0x0b, 0xe7, 0xab, 0xac, 0xd0, 0xd6];
const SEAL: [u8; 8] = [0x5f, 0xb2, 0xad, 0x01, 0x0c, 0xb9, 0xe1, 0xf6];
const SEALED: [u8; 8] = [0xa0, 0x67, 0x7f, 0x02, 0xb2, 0x2c, 0x84, 0x33];

fn wide(password: &str) -> Vec<u8> {
    password.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// The password, hashed over and over (that is what makes guessing slow).
fn stretched(how: &str, salt: &[u8], password: &str, turns: u32) -> Vec<u8> {
    (0..turns).fold(hash(how, &[salt, &wide(password)]), |h, i| hash(how, &[&i.to_le_bytes(), &h]))
}

fn long(mut v: Vec<u8>, n: usize) -> Vec<u8> {
    v.resize(n, 0x36);
    v
}

fn package(d: &[u8], open: Vec<u8>) -> Result<Vec<u8>, String> {
    let size = u32_at(d, 0).ok_or("it breaks off")? as usize;
    let mut o = open;
    o.truncate(size);
    if o.starts_with(b"PK") { Ok(o) } else { Err("what is in it is damaged".into()) }
}

fn office(info: &[u8], data: &[u8], password: &str) -> Result<Vec<u8>, String> {
    let odd = || "it is locked in a way that isn't known here".to_string();
    let body = data.get(8..).ok_or("it breaks off")?;
    if (u16_at(info, 0), u16_at(info, 2)) != (Some(4), Some(4)) {
        // as in 2007: AES in blocks that don't know each other
        let head = 12 + u32_at(info, 8).ok_or_else(odd)? as usize;
        let n = u32_at(info, 28).filter(|n| matches!(n, 128 | 192 | 256)).unwrap_or(128) as usize / 8;
        let v = info.get(head..).filter(|v| v.len() >= 72).ok_or_else(odd)?;
        let mut h = stretched("SHA1", &v[4..20], password, 50_000);
        h = hash("SHA1", &[&h, &[0; 4]]);
        let half = |fill: u8| hash("SHA1", &[&h.iter().copied().chain(std::iter::repeat(0)).take(64).map(|b| b ^ fill).collect::<Vec<_>>()]);
        let key = &[half(0x36), half(0x5c)].concat()[..n];
        let clear = |d: &[u8]| { let mut o = d[..d.len() / 16 * 16].to_vec(); blocks(key, &mut o, true, |b, one| one(b)); o };
        if !clear(&v[40..72]).starts_with(&hash("SHA1", &[&clear(&v[20..36])])) {
            return Err(WRONG.into());
        }
        return package(data, clear(body));
    }
    // since 2010: what it is locked with is written as XML
    let x = String::from_utf8_lossy(info.get(8..).ok_or_else(odd)?);
    let tag = |n: &str| bits(&x).find_map(|b| match b { Bit::Open { name, attrs, .. } if local(name) == n => Some(attrs.to_string()), _ => None });
    let (d, k) = (tag("keyData").ok_or_else(odd)?, tag("encryptedKey").ok_or_else(odd)?);
    let bytes = |a: &str, n: &str| attr(a, n).and_then(|v| base64::engine::general_purpose::STANDARD.decode(v).ok()).ok_or_else(odd);
    let how = attr(&k, "hashAlgorithm").unwrap_or_default();
    let n = attr(&k, "keyBits").and_then(|v| v.parse::<usize>().ok()).unwrap_or(256) / 8;
    let turns = attr(&k, "spinCount").and_then(|v| v.parse::<u32>().ok()).unwrap_or(100_000).min(10_000_000);
    if attr(&k, "cipherChaining").is_some_and(|c| c != "ChainingModeCBC") || attr(&k, "cipherAlgorithm").is_some_and(|c| c != "AES")
        || !how.starts_with("SHA") {
        return Err(odd());
    }
    let salt = bytes(&k, "saltValue")?;
    let h = stretched(&how, &salt, password, turns);
    let part = |block: &[u8], name: &str| Ok::<_, String>(cbc(&long(hash(&how, &[&h, block]), n), &long(salt.clone(), 16), &bytes(&k, name)?));
    let ask = part(&ASK, "encryptedVerifierHashInput")?;
    let sum = hash(&how, &[ask.get(..salt.len()).unwrap_or(&ask)]);
    if !part(&ANSWER, "encryptedVerifierHashValue")?.starts_with(&sum) {
        return Err(WRONG.into());
    }
    let key = part(&KEY, "encryptedKeyValue")?;
    let (how, salt) = (attr(&d, "hashAlgorithm").unwrap_or_default(), bytes(&d, "saltValue")?);
    let key = key.get(..attr(&d, "keyBits").and_then(|v| v.parse::<usize>().ok()).unwrap_or(256) / 8).ok_or_else(odd)?;
    let open = body.chunks(4096).enumerate().flat_map(|(i, c)| cbc(key, &long(hash(&how, &[&salt, &(i as u32).to_le_bytes()]), 16), c)).collect();
    package(data, open)
}

/// Random bytes from the system.
pub(crate) fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0; N];
    #[cfg(windows)]
    chuck_win::random(&mut b).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    use std::io::Read;
    #[cfg(unix)]
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(|e| e.to_string())?;
    Ok(b)
}

/// One block of 16 bytes.
pub(crate) fn block_shut(key: &[u8], d: &mut [u8]) {
    blocks(key, d, false, |b, one| one(b));
}

/// A file (its bytes) with a password on it: a PDF as PDF 2.0 has it, a Word,
/// Excel or PowerPoint file as Office locks it since 2010 (AES-256, the
/// password hashed 100,000 times).
pub fn shut(b: &[u8], password: &str) -> Result<Vec<u8>, String> {
    if b.starts_with(b"%PDF") && !password.is_empty() {
        return crate::pdf::Pdf::read(b.to_vec())?.save_locked(password);
    }
    const HOW: &str = "SHA512";
    const TURNS: u32 = 100_000;
    if password.is_empty() || !b.starts_with(b"PK") {
        return Err(if password.is_empty() { "the password is empty" } else { "only a Word, Excel or PowerPoint file or a PDF can be locked here" }.into());
    }
    let (salt, own, key, ask, seal) = (random::<16>()?, random::<16>()?, random::<32>()?, random::<16>()?, random::<64>()?);
    let iv = |block: &[u8]| long(hash(HOW, &[&salt, block]), 16);
    let mut data = (b.len() as u64).to_le_bytes().to_vec();
    for (i, c) in b.chunks(4096).enumerate() {
        data.extend(cbc_shut(&key, &iv(&(i as u32).to_le_bytes()), c));
    }
    data.resize(data.len().max(4096), 0);
    // (the seal that shows whether anything was changed)
    let mac = {
        let pad = |x: u8| { let mut k = seal.to_vec(); k.resize(128, 0); k.iter_mut().for_each(|b| *b ^= x); k };
        hash(HOW, &[&pad(0x5c), &hash(HOW, &[&pad(0x36), &data])])
    };
    let h = stretched(HOW, &own, password, TURNS);
    let part = |block: &[u8], d: &[u8]| base64::engine::general_purpose::STANDARD.encode(cbc_shut(&long(hash(HOW, &[&h, block]), 32), &own, d));
    let text = |d: &[u8]| base64::engine::general_purpose::STANDARD.encode(d);
    let what = r#"saltSize="16" blockSize="16" keyBits="256" hashSize="64" cipherAlgorithm="AES" cipherChaining="ChainingModeCBC" hashAlgorithm="SHA512""#;
    let x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<encryption xmlns=\"http://schemas.microsoft.com/office/2006/encryption\" \
        xmlns:p=\"http://schemas.microsoft.com/office/2006/keyEncryptor/password\" xmlns:c=\"http://schemas.microsoft.com/office/2006/keyEncryptor/certificate\">\
        <keyData {what} saltValue=\"{}\"/><dataIntegrity encryptedHmacKey=\"{}\" encryptedHmacValue=\"{}\"/><keyEncryptors>\
        <keyEncryptor uri=\"http://schemas.microsoft.com/office/2006/keyEncryptor/password\"><p:encryptedKey spinCount=\"{TURNS}\" {what} saltValue=\"{}\" \
        encryptedVerifierHashInput=\"{}\" encryptedVerifierHashValue=\"{}\" encryptedKeyValue=\"{}\"/></keyEncryptor></keyEncryptors></encryption>",
        text(&salt), text(&cbc_shut(&key, &iv(&SEAL), &seal)), text(&cbc_shut(&key, &iv(&SEALED), &mac)), text(&own),
        part(&ASK, &ask), part(&ANSWER, &hash(HOW, &[&ask])), part(&KEY, &key));
    let mut info = vec![4, 0, 4, 0, 0x40, 0, 0, 0];
    info.extend(x.as_bytes());
    info.resize(info.len().max(4096), b' ');
    Ok(container(&[("EncryptionInfo", &info), ("EncryptedPackage", &data)]))
}

// ── LibreOffice ──────────────────────────────────────────────────────────

fn manifest(f: &[Entry]) -> Option<String> {
    f.iter().find(|e| e.name == "META-INF/manifest.xml").map(|e| String::from_utf8_lossy(&e.data).into_owned())
}

/// PBKDF2 with SHA-1, as OpenDocument has it.
fn derived(password: &[u8], salt: &[u8], turns: u32, n: usize) -> Vec<u8> {
    // (what begins the two halves of each round is worked out once)
    let start = |x: u8| { let mut k = password.to_vec(); k.resize(64, 0); k.iter_mut().for_each(|b| *b ^= x); Sha1::new_with_prefix(&k) };
    let (inner, outer) = (start(0x36), start(0x5c));
    let mac = |d: &[u8]| outer.clone().chain_update(inner.clone().chain_update(d).finalize()).finalize();
    let mut o = Vec::new();
    for i in 1..=n.div_ceil(20) as u32 {
        let mut u = mac(&[salt, &i.to_be_bytes()].concat());
        let mut t = u;
        for _ in 1..turns {
            u = mac(&u);
            t.iter_mut().zip(&u).for_each(|(a, b)| *a ^= b);
        }
        o.extend(t);
    }
    o.truncate(n);
    o
}

/// An attribute of the manifest, whichever of its vocabularies it is from.
fn value(attrs: &str, name: &str) -> Option<String> {
    ["manifest", "loext"].iter().find_map(|p| attr(attrs, &format!("{p}:{name}")))
}

fn open_document(mut f: Vec<Entry>, password: &str) -> Result<Vec<u8>, String> {
    let m = manifest(&f).filter(|m| m.contains("encryption-data")).ok_or("it has no password")?;
    let odd = || "it is locked in a way that isn't known here".to_string();
    let bytes = |a: &str, n: &str| value(a, n).and_then(|v| base64::engine::general_purpose::STANDARD.decode(v).ok()).ok_or_else(odd);
    let number = |a: &str, n: &str, or: u32| value(a, n).and_then(|v| v.parse::<u32>().ok()).unwrap_or(or);
    // which file is locked how
    let (mut path, mut size, mut way) = (String::new(), 0, [const { String::new() }; 3]);
    let mut out = String::new();
    let mut from = 0;
    let mut all = bits(&m);
    while let Some(b) = all.next() {
        match b {
            Bit::Open { name: t, attrs: a, .. } if local(t) == "file-entry" => (path, size, way) = (value(a, "full-path").unwrap_or_default(), number(a, "size", 0), Default::default()),
            Bit::Open { name: t, attrs: a, .. } if local(t) == "encryption-data" => {
                out.push_str(&m[from..all.at]);
                way[0] = a.to_string();
            }
            Bit::Open { name: t, attrs: a, .. } if local(t) == "algorithm" => way[1] = a.to_string(),
            Bit::Open { name: t, attrs: a, .. } if local(t) == "key-derivation" => way[2] = a.to_string(),
            Bit::Close(t) if local(t) == "encryption-data" => {
                from = all.end;
                let Some(e) = f.iter_mut().find(|e| e.name == path) else { continue };
                let start = hash("SHA-256", &[password.as_bytes()]);
                let (salt, turns) = (bytes(&way[2], "salt")?, number(&way[2], "iteration-count", 100_000).min(10_000_000));
                let n = number(&way[2], "key-size", 32).min(64) as usize;
                let by = value(&way[2], "key-derivation-name").unwrap_or_default();
                let key = if by.ends_with("argon2id") {
                    let p = argon2::Params::new(number(&way[2], "argon2-memory", 65536).min(1 << 21), number(&way[2], "argon2-iterations", 3),
                                                number(&way[2], "argon2-lanes", 4), Some(n)).map_err(|_| odd())?;
                    let mut k = vec![0; n];
                    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, p).hash_password_into(&start, &salt, &mut k).map_err(|_| odd())?;
                    k
                } else if by.is_empty() || by.eq_ignore_ascii_case("pbkdf2") { derived(&start, &salt, turns, n) } else { return Err(odd()) };
                let iv = bytes(&way[1], "initialisation-vector")?;
                let open = match value(&way[1], "algorithm-name").unwrap_or_default().rsplit('#').next().unwrap_or("") {
                    "aes256-cbc" | "aes128-cbc" | "aes192-cbc" if iv.len() == 16 => cbc(&key, &iv, &e.data),
                    // (its iv stands before it once more, its seal behind it)
                    "aes256-gcm" if iv.len() == 12 => {
                        let d = e.data.strip_prefix(&iv[..]).unwrap_or(&e.data);
                        counted(&key, &iv, &d[..d.len().saturating_sub(16)])
                    }
                    _ => return Err("it is locked in an old way of LibreOffice's (Blowfish), which only LibreOffice opens".into()),
                };
                let open = inflated(&open, size as usize).ok_or(WRONG)?;
                if path == "encrypted-package" {
                    // the whole file is in it
                    return if open.starts_with(b"PK") { Ok(open) } else { Err(WRONG.into()) };
                }
                e.data = open;
            }
            _ => {}
        }
    }
    out.push_str(&m[from..]);
    if let Some(e) = f.iter_mut().find(|e| e.name == "META-INF/manifest.xml") {
        e.data = out.into_bytes();
    }
    Ok(crate::zip::pack(&f))
}

/// What was packed before it was locked. None: it isn't that.
fn inflated(d: &[u8], size: usize) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut o = Vec::new();
    let r = flate2::read::DeflateDecoder::new(d).take(1 << 30).read_to_end(&mut o);
    // (what fills up the last block can follow it)
    (size == 0 || o.len() == size).then_some(o).filter(|_| r.is_ok() || size > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_locked_opens_with_its_password_only() {
        let d = std::env::temp_dir().join(format!("chuck-lock-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // (a small one, and one of some megabytes: its table has a table)
        crate::write(&d.join("a.xlsx"), "# A\nName,Euro\nAna,5\n").unwrap();
        let small = std::fs::read(d.join("a.xlsx")).unwrap();
        let mut x = 1u32;
        let noise: Vec<u8> = (0..9_000_000).map(|_| { x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (x >> 24) as u8 }).collect();
        let big = crate::zip::pack(&[Entry { name: "a".into(), data: noise }]);
        for f in [&small, &big] {
            let b = shut(f, "süß 1").unwrap();
            assert!(is(&b) && !is(f) && old_kind(&b).is_none());
            assert!(open(&b, "süß 1").unwrap() == **f);
            assert_eq!(open(&b, "suess 1").unwrap_err(), WRONG);
        }
        let _ = std::fs::remove_dir_all(&d);
        let pdf = b"%PDF-1.4\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n2 0 obj\n<</Type/Pages/Kids[3 0 R]/Count 1>>\nendobj\n\
            3 0 obj\n<</Type/Page/Parent 2 0 R/MediaBox[0 0 99 99]/Contents 4 0 R/Said(a \\(secret\\))>>\nendobj\n4 0 obj\n<</Length 9>>\nstream\n0 0 1 1 re\nendstream\nendobj\n\
            trailer\n<</Root 1 0 R/Size 5>>\n%%EOF\n";
        let b = shut(pdf, "süß 1").unwrap();
        assert!(is(&b) && !String::from_utf8_lossy(&b).contains("secret"));
        assert!(String::from_utf8_lossy(&open(&b, "süß 1").unwrap()).contains("secret"));
        assert_eq!(open(&b, "").unwrap_err(), LOCKED);
        assert_eq!(open(&b, "suess 1").unwrap_err(), WRONG);
    }

    #[test]
    fn the_ciphers_are_the_known_ones() {
        // RFC 6070, and the first test of GCM with something in it
        assert_eq!(derived(b"password", b"salt", 4096, 20), [0x4b, 0x00, 0x79, 0x01, 0xb7, 0x65, 0x48, 0x9a, 0xbe, 0xad, 0x49, 0xd9, 0x26, 0xf7, 0x21, 0xd0, 0x65, 0xa4, 0x29, 0xc1]);
        assert_eq!(counted(&[0; 16], &[0; 12], &[0; 16]), [0x03, 0x88, 0xda, 0xce, 0x60, 0xb6, 0xa3, 0x92, 0xf3, 0x28, 0xc2, 0xb9, 0x71, 0xb2, 0xfe, 0x78]);
        let (k, iv, d) = ([7; 32], [9; 16], [3; 48]);
        assert_eq!(cbc(&k, &iv, &cbc_shut(&k, &iv, &d)), d);
    }
}
