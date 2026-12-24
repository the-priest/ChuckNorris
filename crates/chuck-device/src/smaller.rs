//! A picture as large as a model takes it: a screenshot of a large screen has more points than any model looks at, and
//! more bytes than most services accept.

/// The longer side a model is sent, at most.
const SIDE: u32 = 2576;
/// How many bytes (as text they are a third more, and 5 MB is where some services stop).
const BYTES: usize = 3_600_000;

/// What to send of a picture file: itself when it's small enough, a smaller one when it's a PNG that isn't. None: there
/// is no sending it.
pub fn for_a_model(file: Vec<u8>) -> Option<Vec<u8>> {
    if !file.starts_with(b"\x89PNG") {
        return (file.len() <= BYTES).then_some(file);
    }
    let side = |b: &[u8], at: usize| b.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let (w, h) = (side(&file, 16), side(&file, 20));
    if file.len() <= BYTES && w.max(h) <= SIDE {
        return Some(file);
    }
    // (what claims to be larger than any screen isn't unpacked)
    if w == 0 || h == 0 || w as u64 * h as u64 > 120_000_000 {
        return (file.len() <= BYTES).then_some(file);
    }
    let pic = open(&file)?;
    let mut k = (SIDE as f64 / w.max(h) as f64).min(1.0);
    loop {
        let (nw, nh) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
        let out = write(&scaled(&pic, nw, nh), nw, nh, pic.each)?;
        if out.len() <= BYTES || nw.max(nh) < 200 {
            return Some(out);
        }
        // (its bytes go with its area)
        k *= (BYTES as f64 / out.len() as f64).sqrt().clamp(0.4, 0.9);
    }
}

struct Open {
    w: u32,
    h: u32,
    /// Bytes for each point: 1 grey, 2 grey and see-through, 3 colours, 4 colours and see-through.
    each: usize,
    dots: Vec<u8>,
}

fn open(file: &[u8]) -> Option<Open> {
    let mut d = png::Decoder::new(std::io::Cursor::new(file));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().ok()?;
    let mut dots = vec![0; r.output_buffer_size()?];
    let i = r.next_frame(&mut dots).ok()?;
    let each = i.color_type.samples();
    dots.truncate(i.buffer_size());
    // (a screenshot says how far one sees through it, and one doesn't: a quarter of the bytes for nothing)
    if each == 4 && dots.as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
        dots = dots.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        return Some(Open { w: i.width, h: i.height, each: 3, dots });
    }
    Some(Open { w: i.width, h: i.height, each, dots })
}

/// Each new point is the mean of those it stands for.
fn scaled(p: &Open, nw: u32, nh: u32) -> Vec<u8> {
    let (w, h, c) = (p.w as usize, p.h as usize, p.each);
    if (nw, nh) == (p.w, p.h) {
        return p.dots.clone();
    }
    // (how much of each old point goes into a new one, in 256ths)
    let parts = |old: usize, new: usize| -> Vec<Vec<(usize, u32)>> {
        let k = old as f64 / new as f64;
        (0..new).map(|i| {
            let (a, b) = (i as f64 * k, ((i + 1) as f64 * k).min(old as f64));
            (a as usize..(b.ceil() as usize).min(old)).filter_map(|o| {
                let much = (b.min(o as f64 + 1.0) - a.max(o as f64)) * 256.0;
                (much >= 0.5).then_some((o, much.round() as u32))
            }).collect()
        }).collect()
    };
    let (across, down) = (parts(w, nw as usize), parts(h, nh as usize));
    let mut out = Vec::with_capacity(nw as usize * nh as usize * c);
    let mut row = vec![0u64; nw as usize * c];
    for d in &down {
        row.fill(0);
        let mut all = 0u64;
        for &(y, much) in d {
            all += much as u64;
            let line = &p.dots[y * w * c..(y + 1) * w * c];
            for (x, a) in across.iter().enumerate() {
                for i in 0..c {
                    let (mut sum, mut of) = (0u64, 0u64);
                    for &(o, m) in a {
                        sum += line[o * c + i] as u64 * m as u64;
                        of += m as u64;
                    }
                    row[x * c + i] += sum * 256 / of.max(1) * much as u64;
                }
            }
        }
        out.extend(row.iter().map(|v| ((v / all.max(1) + 128) / 256).min(255) as u8));
    }
    out
}

fn write(dots: &[u8], w: u32, h: u32, each: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color([png::ColorType::Grayscale, png::ColorType::GrayscaleAlpha, png::ColorType::Rgb, png::ColorType::Rgba][each - 1]);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut w = e.write_header().ok()?;
    w.write_image_data(dots).ok()?;
    w.finish().ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(b: &[u8]) -> (u32, u32) {
        let o = open(b).unwrap();
        (o.w, o.h)
    }

    #[test]
    fn a_picture_fits_and_still_shows_the_same() {
        // a small one goes as it is, byte for byte
        let small = write(&vec![90; 40 * 30 * 3], 40, 30, 3).unwrap();
        assert_eq!(for_a_model(small.clone()).unwrap(), small);
        // two halves of a large screen, seen through nowhere: smaller, both colours still there, the shape kept
        let (w, h) = (3000u32, 1500u32);
        let dots: Vec<u8> = (0..h).flat_map(|_| (0..w).flat_map(move |x| if x < w / 2 { [200, 30, 40, 255] } else { [10, 120, 220, 255] })).collect();
        let big = write(&dots, w, h, 4).unwrap();
        let out = for_a_model(big).unwrap();
        assert_eq!(size(&out), (2576, 1288));
        let o = open(&out).unwrap();
        assert_eq!(o.each, 3);
        let at = |x: usize, y: usize| &o.dots[(y * 2576 + x) * 3..][..3];
        assert_eq!((at(5, 5), at(2570, 1280)), (&[200, 30, 40][..], &[10, 120, 220][..]));
        // noise can't be packed: it gets as small as it has to
        let mut n = 7u32;
        let noise: Vec<u8> = (0..1500 * 960 * 3).map(|_| { n ^= n << 13; n ^= n >> 17; n ^= n << 5; n as u8 }).collect();
        let out = for_a_model(write(&noise, 1500, 960, 3).unwrap()).unwrap();
        let (w, h) = size(&out);
        assert!(out.len() <= BYTES && w > 900 && (w as f64 / h as f64 - 1.5625).abs() < 0.01, "{} bytes, {w} by {h}", out.len());
        // grey, see-through, very narrow
        for (w, h, each) in [(5000, 3, 1), (3, 5000, 2), (4000, 400, 4), (2577, 1, 3)] {
            let out = for_a_model(write(&vec![77; w * h * each], w as u32, h as u32, each).unwrap()).unwrap();
            let o = open(&out).unwrap();
            assert!(o.w.max(o.h) <= SIDE && o.w > 0 && o.h > 0 && o.dots.iter().all(|&d| d == 77), "{w} {h} {each}");
        }
    }

    #[test]
    fn what_is_no_picture_does_no_harm() {
        for b in [&b""[..], b"\x89PNG", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\xff\xff\xff\xff\xff\xff\xff\xff\x08\x06\0\0\0"] {
            let _ = for_a_model(b.to_vec());
        }
        assert!(for_a_model(vec![0xff; BYTES + 1]).is_none());
        let mut torn = write(&vec![9; 3000 * 20 * 3], 3000, 20, 3).unwrap();
        torn.truncate(80);
        assert!(for_a_model(torn).is_none());
    }
}
