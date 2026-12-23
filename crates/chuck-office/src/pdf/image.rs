//! A photo or a scan in a PDF.

use super::{dict, name, Dict, Obj, Pdf};
use std::path::Path;
use std::rc::Rc;

/// A picture that is in the file now.
pub struct Picture {
    pub at: Obj,
    /// As it is to be seen (a photo may lie on its side).
    pub w: f64,
    pub h: f64,
    /// Quarter turns to the right until it is upright.
    pub turned: u8,
}

/// A JPEG's width, height, colours, and how a phone held it.
fn jpeg(b: &[u8]) -> Option<(usize, usize, usize, u8)> {
    let (mut i, mut turned) = (2, 0);
    loop {
        while *b.get(i)? != 0xff {
            i += 1;
        }
        while *b.get(i)? == 0xff {
            i += 1;
        }
        let kind = b[i];
        i += 1;
        if matches!(kind, 0x01 | 0xd0..=0xd8) {
            continue;
        }
        let long = u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize;
        let d = b.get(i + 2..i + long.max(2))?;
        match kind {
            0xe1 if d.starts_with(b"Exif\0\0") => turned = exif(&d[6..]).unwrap_or(turned),
            0xc0..=0xcf if !matches!(kind, 0xc4 | 0xc8 | 0xcc) => {
                let n = |i: usize| Some(u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]) as usize);
                return Some((n(3)?, n(1)?, *d.get(5)? as usize, turned));
            }
            0xda | 0xd9 => return None,
            _ => {}
        }
        i += long.max(2);
    }
}

/// How it was held: quarter turns to the right.
fn exif(t: &[u8]) -> Option<u8> {
    let big = t.starts_with(b"MM");
    let two = |i: usize| t.get(i..i + 2).map(|b| if big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) } as usize);
    let four = |i: usize| Some(if big { two(i)? << 16 | two(i + 2)? } else { two(i + 2)? << 16 | two(i)? });
    let at = four(4)?;
    (0..two(at)?).map(|k| at + 2 + k * 12).find(|e| two(*e) == Some(0x112)).and_then(|e| match two(e + 8)? { 3 | 4 => Some(2), 5 | 6 => Some(1), 7 | 8 => Some(3), _ => Some(0) })
}

/// A PNG's dots: width, height, red green blue, and how much each covers (when any lets something through).
fn png(b: &[u8]) -> Option<(usize, usize, Vec<u8>, Option<Vec<u8>>)> {
    let (mut i, mut z, mut colours, mut clear) = (8, Vec::new(), Vec::new(), Vec::new());
    let mut head = None;
    while let Some(h) = b.get(i..i + 8) {
        let long = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
        let d = b.get(i + 8..i.checked_add(8)?.checked_add(long)?)?;
        match &h[4..] {
            b"IHDR" => head = Some((u32::from_be_bytes(d.get(..4)?.try_into().ok()?) as usize, u32::from_be_bytes(d.get(4..8)?.try_into().ok()?) as usize, *d.get(8)? as usize, *d.get(9)?, *d.get(12)?)),
            b"PLTE" => colours = d.to_vec(),
            b"tRNS" => clear = d.to_vec(),
            b"IDAT" => z.extend_from_slice(d),
            b"IEND" => break,
            _ => {}
        }
        i += 12 + long;
    }
    let (w, h, bits, kind, laced) = head?;
    let parts = match kind { 0 | 3 => 1, 2 => 3, 4 => 2, 6 => 4, _ => return None };
    if laced != 0 || w == 0 || h == 0 || !matches!(bits, 1 | 2 | 4 | 8 | 16) || w.checked_mul(h)? > 100_000_000 {
        return None;
    }
    let row = (w * parts * bits).div_ceil(8);
    let rows = super::unfilter(&super::inflate(&z), row, (parts * bits).div_ceil(8));
    let (mut rgb, mut a) = (Vec::with_capacity(w * h * 3), Vec::with_capacity(w * h));
    let full = ((1u32 << bits.min(8)) - 1) as usize;
    for y in 0..h {
        let r = rows.get(y * row..(y + 1) * row)?;
        for x in 0..w {
            // (of 16 bits the first eight)
            let v = |p: usize| match bits {
                16 => r[(x * parts + p) * 2] as usize,
                8 => r[x * parts + p] as usize,
                _ => r[x * bits / 8] as usize >> (8 - bits - x * bits % 8) & full,
            };
            let gray = |v: usize| [(v * 255 / full) as u8; 3];
            let (c, o) = match kind {
                0 => (gray(v(0)), if clear.len() >= 2 && bits <= 8 && clear[1] as usize == v(0) { 0 } else { 255 }),
                2 => ([v(0) as u8, v(1) as u8, v(2) as u8], 255),
                3 => {
                    let i = v(0) * 3;
                    (colours.get(i..i + 3)?.try_into().ok()?, clear.get(v(0)).copied().unwrap_or(255))
                }
                4 => (gray(v(0)), v(1) as u8),
                _ => ([v(0) as u8, v(1) as u8, v(2) as u8], v(3) as u8),
            };
            rgb.extend(c);
            a.push(o);
        }
    }
    let through = a.iter().any(|o| *o != 255);
    Some((w, h, rgb, through.then_some(a)))
}

pub fn is(p: &str) -> bool {
    matches!(crate::ext(Path::new(p.trim().trim_matches(['"', '\'']))).as_str(), "png" | "jpg" | "jpeg" | "jfif" | "webp" | "heic" | "heif" | "avif" | "gif" | "bmp" | "tif" | "tiff")
}

/// Put a picture into the file.
pub fn put(pdf: &mut Pdf, p: &Path) -> Result<Picture, String> {
    let said = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut b = std::fs::read(p).map_err(|e| format!("couldn't open the picture {said}: {e}"))?;
    let known = |b: &[u8]| b.starts_with(b"\xff\xd8") || b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(28) == Some(&0);
    if !known(&b) {
        b = crate::see::to_png(p).map_err(|e| format!("the picture {said} can't be used as it is: {e}"))?;
    }
    let base = |w: usize, h: usize, space: &str| -> Dict {
        dict! { "Type": name("XObject"), "Subtype": name("Image"), "Width": Obj::Int(w as i64), "Height": Obj::Int(h as i64),
                "ColorSpace": name(space), "BitsPerComponent": Obj::Int(8) }
    };
    if b.starts_with(b"\xff\xd8") {
        let (w, h, parts, turned) = jpeg(&b).ok_or_else(|| format!("{said} is damaged"))?;
        let mut d = base(w, h, match parts { 1 => "DeviceGray", 4 => "DeviceCMYK", _ => "DeviceRGB" });
        if parts == 4 {
            // (print shops' photos are kept the other way round)
            d.push(("Decode".into(), Obj::Arr([1, 0, 1, 0, 1, 0, 1, 0].map(Obj::Int).to_vec())));
        }
        d.push(("Filter".into(), name("DCTDecode")));
        let at = pdf.add(Obj::Stream(d, Rc::new(b)));
        let (w, h) = if turned % 2 == 1 { (h, w) } else { (w, h) };
        return Ok(Picture { at, w: w as f64, h: h as f64, turned });
    }
    let (w, h, rgb, a) = png(&b).ok_or_else(|| format!("{said} is damaged"))?;
    let mut d = base(w, h, "DeviceRGB");
    if let Some(a) = a {
        let m = pdf.stream(base(w, h, "DeviceGray"), &a);
        d.push(("SMask".into(), m));
    }
    let at = pdf.stream(d, &rgb);
    Ok(Picture { at, w: w as f64, h: h as f64, turned: 0 })
}

/// The drawing of it: `m` is where its lower left corner is and which way its sides go.
pub fn draw(p: &Picture, called: &str, m: [f64; 6]) -> String {
    let [a, b, c, d, e, f] = m;
    // (a picture lying on its side is laid the other way first)
    let m = match p.turned {
        1 => [-c, -d, a, b, e + c, f + d],
        2 => [-a, -b, -c, -d, e + a + c, f + b + d],
        3 => [c, d, -a, -b, e + a, f + b],
        _ => m,
    };
    format!("q {} cm /{called} Do Q\n", m.map(super::number).join(" "))
}
