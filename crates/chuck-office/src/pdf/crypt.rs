//! A protected PDF that opens without a password (most official forms):
//! read like any other. One that asks for a password stays shut.

use super::{get, Dict, Obj};
use aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use md5::Md5;
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
enum How {
    Plain,
    Rc4,
    Aes,
}

pub struct Key {
    key: Vec<u8>,
    /// Every thing has a key of its own (up to PDF 1.7).
    each: bool,
    strings: How,
    streams: How,
}

const PAD: [u8; 32] = [0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08, 0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F,
                       0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A];

fn md5(parts: &[&[u8]]) -> Vec<u8> {
    let mut h = Md5::new();
    parts.iter().for_each(|p| h.update(p));
    h.finalize().to_vec()
}

fn rc4(key: &[u8], d: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return d.to_vec();
    }
    let mut s: Vec<u8> = (0..=255).collect();
    let mut j = 0usize;
    for i in 0..256 {
        j = (j + s[i] as usize + key[i % key.len()] as usize) & 255;
        s.swap(i, j);
    }
    let (mut i, mut j) = (0usize, 0usize);
    d.iter().map(|b| {
        i = (i + 1) & 255;
        j = (j + s[i] as usize) & 255;
        s.swap(i, j);
        b ^ s[(s[i] as usize + s[j] as usize) & 255]
    }).collect()
}

/// Whole blocks, each mixed with the one before.
fn cbc(key: &[u8], iv: &[u8], d: &[u8]) -> Vec<u8> {
    fn run(c: impl BlockDecrypt<BlockSize = aes::cipher::consts::U16>, iv: &[u8], d: &[u8]) -> Vec<u8> {
        let mut before = iv.to_vec();
        let mut o = Vec::with_capacity(d.len());
        for b in d.chunks_exact(16) {
            let mut x = *GenericArray::from_slice(b);
            c.decrypt_block(&mut x);
            o.extend(x.iter().zip(&before).map(|(a, b)| a ^ b));
            before = b.to_vec();
        }
        o
    }
    match key.len() {
        16 => run(aes::Aes128::new(GenericArray::from_slice(key)), iv, d),
        32 => run(aes::Aes256::new(GenericArray::from_slice(key)), iv, d),
        _ => vec![],
    }
}

/// How PDF 2.0 mixes a password with its salt.
fn mixed(salt: &[u8]) -> Vec<u8> {
    let mut k = Sha256::digest(salt).to_vec();
    let mut round = 0;
    loop {
        let one = k.repeat(64);
        let c = aes::Aes128::new(GenericArray::from_slice(&k[..16]));
        let mut before = k[16..32].to_vec();
        let mut e = Vec::with_capacity(one.len());
        for b in one.chunks_exact(16) {
            let mut x = GenericArray::clone_from_slice(&b.iter().zip(&before).map(|(a, b)| a ^ b).collect::<Vec<_>>());
            c.encrypt_block(&mut x);
            before = x.to_vec();
            e.extend_from_slice(&x);
        }
        k = match e[..16].iter().map(|b| *b as u32).sum::<u32>() % 3 {
            0 => Sha256::digest(&e).to_vec(),
            1 => Sha384::digest(&e).to_vec(),
            _ => Sha512::digest(&e).to_vec(),
        };
        round += 1;
        if round >= 64 && *e.last().unwrap_or(&0) as u32 <= round - 32 {
            k.truncate(32);
            return k;
        }
    }
}

impl Key {
    /// With no password. (`e`: what the file says of its protection)
    pub fn open(e: &Dict, id: &[u8]) -> Result<Key, String> {
        let locked = || "it is locked with a password".to_string();
        let n = |k: &str, or: i64| get(e, k).and_then(Obj::int).unwrap_or(or);
        let s = |k: &str| match get(e, k) { Some(Obj::Str(s)) => s.clone(), _ => vec![] };
        if get(e, "Filter").and_then(Obj::name) != Some("Standard") {
            return Err("it is protected in a way only its own reader knows".into());
        }
        let (v, r) = (n("V", 0), n("R", 2));
        // how strings and streams are kept, each by the name of a way
        let way = |k: &str| {
            let f = get(e, k).and_then(Obj::name).unwrap_or("Identity");
            let m = get(e, "CF").and_then(Obj::dict).and_then(|c| get(c, f)).and_then(Obj::dict).and_then(|c| get(c, "CFM")).and_then(Obj::name);
            match m { Some("V2") => How::Rc4, Some("AESV2" | "AESV3") => How::Aes, _ => How::Plain }
        };
        let (strings, streams) = if v >= 4 { (way("StrF"), way("StmF")) } else { (How::Rc4, How::Rc4) };
        let (o, u) = (s("O"), s("U"));
        if v >= 5 {
            let (Some(sum), Some(check), Some(salt), ue) = (u.get(..32), u.get(32..40), u.get(40..48), s("UE")) else { return Err("its protection can't be read".into()) };
            let mix = |salt: &[u8]| if r >= 6 { mixed(salt) } else { Sha256::digest(salt).to_vec() };
            if mix(check) != sum || ue.len() < 32 {
                return Err(locked());
            }
            return Ok(Key { key: cbc(&mix(salt), &[0; 16], &ue[..32]), each: false, strings, streams });
        }
        let long = if r == 2 { 5 } else { (n("Length", if v == 4 { 128 } else { 40 }) / 8).clamp(5, 16) as usize };
        let plain = r >= 4 && get(e, "EncryptMetadata") == Some(&Obj::Bool(false));
        let mut key = md5(&[&PAD, o.get(..32).unwrap_or(&o), &(n("P", 0) as i32).to_le_bytes(), id, if plain { &[255; 4] } else { &[] }]);
        for _ in 0..if r >= 3 { 50 } else { 0 } {
            key = md5(&[&key[..long]]);
        }
        key.truncate(long);
        let right = if r == 2 { rc4(&key, &PAD) == u.get(..32).unwrap_or(&u) } else {
            let mut x = md5(&[&PAD, id]);
            for i in 0..20u8 {
                x = rc4(&key.iter().map(|b| b ^ i).collect::<Vec<_>>(), &x);
            }
            u.starts_with(&x)
        };
        if right { Ok(Key { key, each: true, strings, streams }) } else { Err(locked()) }
    }

    fn clear(&self, how: How, d: &[u8], n: u32, g: u16) -> Vec<u8> {
        if how == How::Plain {
            return d.to_vec();
        }
        let key = if self.each {
            let mut k = md5(&[&self.key, &n.to_le_bytes()[..3], &g.to_le_bytes(), if how == How::Aes { b"sAlT" } else { b"" }]);
            k.truncate((self.key.len() + 5).min(16));
            k
        } else { self.key.clone() };
        if how == How::Rc4 {
            return rc4(&key, d);
        }
        let Some((iv, d)) = d.split_at_checked(16) else { return vec![] };
        let mut o = cbc(&key, iv, d);
        let more = o.last().copied().unwrap_or(0) as usize;
        if (1..=16).contains(&more) && more <= o.len() {
            o.truncate(o.len() - more);
        }
        o
    }

    /// The thing with the number `n`, as it was before it was protected.
    pub fn unlock(&self, o: &mut Obj, n: u32, g: u16) {
        match o {
            Obj::Str(s) => *s = self.clear(self.strings, s, n, g),
            Obj::Arr(a) => a.iter_mut().for_each(|o| self.unlock(o, n, g)),
            Obj::Dict(d) => d.iter_mut().for_each(|(_, o)| self.unlock(o, n, g)),
            Obj::Stream(d, raw) => {
                let kind = get(d, "Type").and_then(Obj::name).unwrap_or("");
                let own = matches!(get(d, "Filter"), Some(f) if f.name() == Some("Crypt") || f.arr().is_some_and(|a| a.first().and_then(Obj::name) == Some("Crypt")));
                // (its table is never protected; one with a way of its own says so, and that is: none)
                if kind != "XRef" && !own {
                    *raw = Rc::new(self.clear(self.streams, raw, n, g));
                }
                d.iter_mut().for_each(|(_, o)| self.unlock(o, n, g));
            }
            _ => {}
        }
    }
}
