//! A file closed with a password: Argon2id makes two keys of it, AES-256 in counter mode hides what is in the file, and
//! HMAC-SHA256 over all of it says whether it was opened with the right password and is still as it was written.

use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use sha2::{Digest, Sha256};
use std::io::Read;

const MARK: &[u8; 8] = b"CHUCKbx1";
const HEAD: usize = 8 + 16 + 16;
const SUM: usize = 32;

pub fn is_locked(b: &[u8]) -> bool {
    b.starts_with(MARK)
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 { k[..32].copy_from_slice(&Sha256::digest(key)) } else { k[..key.len()].copy_from_slice(key) }
    let mut inner = Sha256::new_with_prefix(k.map(|b| b ^ 0x36));
    parts.iter().for_each(|p| inner.update(p));
    Sha256::new_with_prefix(k.map(|b| b ^ 0x5c)).chain_update(inner.finalize()).finalize().into()
}

/// Counter mode: the same for hiding and for showing.
fn turned(key: &[u8; 32], from: &[u8; 16], b: &mut [u8]) {
    let aes = aes::Aes256::new(GenericArray::from_slice(key));
    let mut n = u128::from_be_bytes(*from);
    for part in b.chunks_mut(16) {
        let mut pad = GenericArray::from(n.to_be_bytes());
        aes.encrypt_block(&mut pad);
        part.iter_mut().zip(pad).for_each(|(b, p)| *b ^= p);
        n = n.wrapping_add(1);
    }
}

fn keys(password: &str, salt: &[u8]) -> Result<([u8; 32], [u8; 32]), String> {
    // (64 MB and three rounds: a guess costs whoever tries them all a good part of a second)
    let p = argon2::Params::new(if cfg!(test) { 64 } else { 65_536 }, 3, 1, Some(64)).map_err(|e| e.to_string())?;
    let mut k = [0u8; 64];
    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, p).hash_password_into(password.as_bytes(), salt, &mut k).map_err(|e| e.to_string())?;
    let (a, b) = k.split_at(32);
    Ok((a.try_into().unwrap_or([0; 32]), b.try_into().unwrap_or([0; 32])))
}

pub fn lock(mut inside: Vec<u8>, password: &str) -> Result<Vec<u8>, String> {
    let mut chance = [0u8; 32];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut chance)).map_err(|e| format!("/dev/urandom: {e}"))?;
    let (salt, from) = chance.split_at(16);
    let (hide, seal) = keys(password, salt)?;
    turned(&hide, from.try_into().unwrap_or(&[0; 16]), &mut inside);
    let mut out = Vec::with_capacity(HEAD + inside.len() + SUM);
    out.extend(MARK);
    out.extend(&chance);
    out.append(&mut inside);
    let sum = hmac(&seal, &[&out]);
    out.extend(sum);
    Ok(out)
}

/// None: another password, or the file isn't as it was written.
pub fn unlock(b: &[u8], password: &str) -> Option<Vec<u8>> {
    if !is_locked(b) || b.len() < HEAD + SUM {
        return None;
    }
    let (all, sum) = b.split_at(b.len() - SUM);
    let (hide, seal) = keys(password, &all[8..24]).ok()?;
    // (looked at to the end, wherever they differ first)
    if hmac(&seal, &[all]).iter().zip(sum).fold(0, |d, (a, b)| d | (a ^ b)) != 0 {
        return None;
    }
    let mut out = all[HEAD..].to_vec();
    turned(&hide, all[24..HEAD].try_into().ok()?, &mut out);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn the_parts_are_what_the_standards_say() {
        // RFC 4231, cases 2 and 6
        assert_eq!(hmac(b"Jefe", &[b"what do ya want ", b"for nothing?"]).to_vec(), hex("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"));
        assert_eq!(hmac(&[0xaa; 131], &[b"Test Using Larger Than Block-Size Key - Hash Key First"]).to_vec(), hex("60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"));
        // NIST SP 800-38A, F.5.5
        let key: [u8; 32] = hex("603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4").try_into().unwrap();
        let from: [u8; 16] = hex("f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff").try_into().unwrap();
        let mut b = hex("6bc1bee22e409f96e93d7e117393172aae2d8a571e03ac9c9eb76fac45af8e51");
        turned(&key, &from, &mut b);
        assert_eq!(b, hex("601ec313775789a5b7a7f504bbf3d228f443e3ca4d62b59aca84e990cacaf5c5"));
    }

    #[test]
    fn only_the_password_opens_it_and_only_as_it_was_written() {
        for n in [0, 1, 15, 16, 17, 5000] {
            let what: Vec<u8> = (0..n).map(|i| i as u8).collect();
            let b = lock(what.clone(), "pas sword é").unwrap();
            assert!(is_locked(&b) && (n < 16 || !b.windows(16).any(|w| w == &what[..16])));
            assert_eq!(unlock(&b, "pas sword é").as_ref(), Some(&what));
            assert_eq!(unlock(&b, "pas sword e"), None);
            assert_ne!(lock(what, "pas sword é").unwrap(), b, "no two are the same");
        }
        let b = lock(b"sk-secret".to_vec(), "x").unwrap();
        for i in 0..b.len() {
            let mut c = b.clone();
            c[i] ^= 1;
            assert_eq!(unlock(&c, "x"), None, "byte {i}");
            assert_eq!(unlock(&b[..i], "x"), None, "cut at {i}");
        }
    }
}
