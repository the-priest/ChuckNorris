//! A protected PDF: one that opens without a password (most official forms)
//! is read like any other, one that asks for it opens with it.

use super::{dict, get, Dict, Obj};
use crate::lock::{block_shut, cbc, cbc_shut, random, LOCKED, WRONG};
use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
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

/// How PDF 2.0 mixes a password with its salt.
fn mixed(password: &[u8], salt: &[u8], user: &[u8]) -> Vec<u8> {
    let mut k = Sha256::digest([password, salt, user].concat()).to_vec();
    let mut round = 0;
    loop {
        let one = [password, &k, user].concat().repeat(64);
        let c = aes::Aes128::new(GenericArray::from_slice(&k[..16]));
        let mut before = k[16..32].to_vec();
        let mut e = Vec::with_capacity(one.len());
        for b in one.as_chunks::<16>().0 {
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
    /// With this password, the one who opens it or its owner's; most need
    /// none. (`e`: what the file says of its protection)
    pub fn open(e: &Dict, id: &[u8], password: &str) -> Result<Key, String> {
        let locked = || if password.is_empty() { LOCKED } else { WRONG }.to_string();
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
            let pw = &password.as_bytes()[..password.len().min(127)];
            let mix = |salt: &[u8], user: &[u8]| if r >= 6 { mixed(pw, salt, user) } else { Sha256::digest([pw, salt, user].concat()).to_vec() };
            let done = |key: Vec<u8>| Ok(Key { key, each: false, strings, streams });
            if mix(check, &[]) == sum && ue.len() >= 32 {
                return done(cbc(&mix(salt, &[]), &[0; 16], &ue[..32]));
            }
            // (the owner's password is mixed with the other one's sums)
            let (oe, user) = (s("OE"), &u[..48]);
            return match (o.get(..32), o.get(32..40), o.get(40..48)) {
                (Some(sum), Some(check), Some(salt)) if oe.len() >= 32 && mix(check, user) == sum => done(cbc(&mix(salt, user), &[0; 16], &oe[..32])),
                _ => Err(locked()),
            };
        }
        let long = if r == 2 { 5 } else { (n("Length", if v == 4 { 128 } else { 40 }) / 8).clamp(5, 16) as usize };
        let plain = r >= 4 && get(e, "EncryptMetadata") == Some(&Obj::Bool(false));
        // (a letter is one byte here; what is missing to 32 is filled up)
        let filled = |p: &[u8]| p.iter().chain(&PAD).copied().take(32).collect::<Vec<u8>>();
        let given = filled(&password.chars().map(|c| u8::try_from(c as u32).unwrap_or(b'?')).collect::<Vec<_>>());
        let again = |mut k: Vec<u8>| { (0..if r >= 3 { 50 } else { 0 }).for_each(|_| k = md5(&[&k[..long]])); k.truncate(long); k };
        let turned = |k: &[u8], i: u8| k.iter().map(|b| b ^ i).collect::<Vec<_>>();
        let with = |given: &[u8]| {
            let key = again(md5(&[given, o.get(..32).unwrap_or(&o), &(n("P", 0) as i32).to_le_bytes(), id, if plain { &[255; 4] } else { &[] }]));
            let right = if r == 2 { rc4(&key, &PAD) == u.get(..32).unwrap_or(&u) } else {
                u.starts_with(&(0..20u8).fold(md5(&[&PAD, id]), |x, i| rc4(&turned(&key, i), &x)))
            };
            right.then_some(key)
        };
        // the owner's password opens the other one
        let owner = || {
            let k = again(md5(&[&given]));
            let kept = o.get(..32).unwrap_or(&o).to_vec();
            with(&if r == 2 { rc4(&k, &kept) } else { (0..20u8).rev().fold(kept, |x, i| rc4(&turned(&k, i), &x)) })
        };
        with(&given).or_else(owner).map(|key| Key { key, each: true, strings, streams }).ok_or_else(locked)
    }

    /// A new protection: AES-256, one password for reading and for everything
    /// else. (and what the file has to say of it)
    pub fn new(password: &str) -> Result<(Key, Dict), String> {
        let pw = &password.as_bytes()[..password.len().min(127)];
        let (key, salt) = (random::<32>()?, random::<36>()?);
        let (none, way) = ([0; 16], |n: usize| &salt[8 * n..8 * n + 8]);
        let user = [&mixed(pw, way(0), &[]), way(0), way(1)].concat();
        let owner = [&mixed(pw, way(2), &user), way(2), way(3)].concat();
        let (ue, oe) = (cbc_shut(&mixed(pw, way(1), &[]), &none, &key), cbc_shut(&mixed(pw, way(3), &user), &none, &key));
        // (what may be done with it: everything)
        let mut may = [&(-4i32).to_le_bytes()[..], &[255; 4], b"Tadb", &salt[32..]].concat();
        block_shut(&key, &mut may);
        let name = |n: &str| Obj::Name(n.into());
        let std = dict! { "CFM": name("AESV3"), "AuthEvent": name("DocOpen"), "Length": Obj::Int(32) };
        let e = dict! { "Filter": name("Standard"), "V": Obj::Int(5), "R": Obj::Int(6), "Length": Obj::Int(256), "P": Obj::Int(-4), "U": Obj::Str(user), "O": Obj::Str(owner),
            "UE": Obj::Str(ue), "OE": Obj::Str(oe), "Perms": Obj::Str(may), "CF": Obj::Dict(dict! { "StdCF": Obj::Dict(std) }), "StmF": name("StdCF"), "StrF": name("StdCF") };
        Ok((Key { key: key.to_vec(), each: false, strings: How::Aes, streams: How::Aes }, e))
    }

    /// A thing as it is kept under a key of [`Key::new`]. (`n`: how many went before)
    pub fn lock(&self, o: &mut Obj, n: &mut u64) {
        let mut shut = |d: &[u8]| {
            *n += 1;
            let iv = &Sha256::digest([&self.key[..], &n.to_le_bytes()].concat())[..16];
            let more = 16 - d.len() % 16;
            [iv, &cbc_shut(&self.key, iv, &[d, &vec![more as u8; more]].concat())].concat()
        };
        match o {
            Obj::Str(s) => *s = shut(s),
            Obj::Arr(a) => a.iter_mut().for_each(|o| self.lock(o, n)),
            Obj::Dict(d) => d.iter_mut().for_each(|(_, o)| self.lock(o, n)),
            Obj::Stream(d, raw) => {
                *raw = Rc::new(shut(raw));
                d.iter_mut().for_each(|(_, o)| self.lock(o, n));
            }
            _ => {}
        }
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
