//! The words on a picture of a screen, and where they stand. A reader made
//! for paper (tesseract) mixes up a screen's columns, menus and colours; here
//! the screen is cut into its separate bits of text first, each is made dark
//! on white and large enough, and the reader gets them one below the other.

use crate::screen::{Dots, Said};
use std::path::Path;

/// How much two neighbouring dots differ where something is drawn.
const EDGE: u8 = 28;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bit {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl Bit {
    fn w(&self) -> usize {
        self.x1 - self.x0
    }

    fn h(&self) -> usize {
        self.y1 - self.y0
    }

    fn with(&mut self, o: &Bit) {
        (self.x0, self.y0, self.x1, self.y1) = (self.x0.min(o.x0), self.y0.min(o.y0), self.x1.max(o.x1), self.y1.max(o.y1));
    }
}

/// Where something is drawn: a dot that differs from the one before it or the one above it.
struct Drawn {
    w: usize,
    h: usize,
    on: Vec<bool>,
}

impl Drawn {
    fn of(d: &Dots) -> Drawn {
        let (w, h) = (d.w as usize, d.h as usize);
        let far = |a: usize, b: usize| (0..3).any(|i| d.rgb[a * 3 + i].abs_diff(d.rgb[b * 3 + i]) > EDGE);
        let (mut left, mut above) = (vec![false; w * h], vec![false; w * h]);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                left[i] = x > 0 && far(i, i - 1);
                above[i] = y > 0 && far(i, i - w);
            }
        }
        // (a long straight line is the border of something, no letter)
        let rub = |v: &mut Vec<bool>, lines: usize, len: usize, at: &dyn Fn(usize, usize) -> usize, most: usize| {
            for l in 0..lines {
                let mut from = 0;
                for k in 0..=len {
                    if k == len || !v[at(l, k)] {
                        if k - from >= most {
                            (from..k).for_each(|k| v[at(l, k)] = false);
                        }
                        from = k + 1;
                    }
                }
            }
        };
        rub(&mut above, h, w, &|y, x| y * w + x, 40);
        rub(&mut left, w, h, &|x, y| y * w + x, 34);
        Drawn { w, h, on: left.iter().zip(&above).map(|(a, b)| *a || *b).collect() }
    }

    /// What hangs together: letters up to `gap` dots apart.
    fn pieces(&self, gap: usize) -> Vec<Bit> {
        let mut boxes: Vec<Bit> = Vec::new();
        let mut up: Vec<usize> = Vec::new(); // (which piece a piece became part of)
        fn root(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        let mut before: Vec<(usize, usize, usize)> = Vec::new();
        for y in 0..self.h {
            let row = &self.on[y * self.w..(y + 1) * self.w];
            let mut runs: Vec<(usize, usize, usize)> = Vec::new();
            for x in (0..self.w).filter(|x| row[*x]) {
                match runs.last_mut() {
                    Some(r) if x - r.1 <= gap => r.1 = x + 1,
                    _ => runs.push((x, x + 1, usize::MAX)),
                }
            }
            let mut k = 0;
            for r in &mut runs {
                // (reaching half the gap to either side, as the letters of one word do)
                let near = |b: &(usize, usize, usize)| b.0 <= r.1 + gap / 2 && r.0 <= b.1 + gap / 2;
                while k < before.len() && before[k].1 + gap / 2 < r.0 {
                    k += 1;
                }
                let me = Bit { x0: r.0, y0: y, x1: r.1, y1: y + 1 };
                for b in before[k..].iter().take_while(|b| b.0 <= r.1 + gap / 2).filter(|b| near(b)) {
                    let b = root(&mut up, b.2);
                    if r.2 == usize::MAX {
                        r.2 = b;
                        boxes[b].with(&me);
                    } else if root(&mut up, r.2) != b {
                        let a = root(&mut up, r.2);
                        up[b] = a;
                        let old = boxes[b];
                        boxes[a].with(&old);
                    }
                }
                if r.2 == usize::MAX {
                    r.2 = boxes.len();
                    up.push(boxes.len());
                    boxes.push(me);
                }
            }
            before = runs;
        }
        (0..boxes.len()).filter(|i| up[*i] == *i).map(|i| boxes[i]).collect()
    }

    /// Lines that hang together (by a pointer, a mark beside them) taken apart, where next to nothing is between them.
    fn lines(&self, b: Bit, deep: usize, out: &mut Vec<Bit>) {
        if b.h() < 6 || b.w() < 4 {
            return;
        }
        if b.h() > 26 && deep < 4 {
            let empty: Vec<bool> = (b.y0..b.y1).map(|y| self.on[y * self.w + b.x0..y * self.w + b.x1].iter().filter(|o| **o).count() <= (b.w() / 100).max(1)).collect();
            let mut cuts: Vec<(usize, usize)> = Vec::new();
            let mut k = 0;
            while k < empty.len() {
                let end = k + empty[k..].iter().take_while(|e| **e).count();
                if end >= k + 2 && k >= 6 && empty.len() - end >= 6 {
                    cuts.push((k, end));
                }
                k = end.max(k + 1);
            }
            if !cuts.is_empty() {
                let mut from = 0;
                for (a, z) in cuts.into_iter().chain([(b.h(), b.h())]) {
                    let on = |x: usize| (b.y0 + from..b.y0 + a).any(|y| self.on[y * self.w + x]);
                    if let (Some(x0), Some(x1)) = ((b.x0..b.x1).find(|x| on(*x)), (b.x0..b.x1).rev().find(|x| on(*x))) {
                        self.lines(Bit { x0, y0: b.y0 + from, x1: x1 + 1, y1: b.y0 + a }, deep + 1, out);
                    }
                    from = z;
                }
                return;
            }
        }
        if b.h() <= 90 {
            out.push(b);
        }
    }
}

/// The separate bits of text on a picture, as well as can be told without reading them.
pub(crate) fn bits(d: &Dots) -> Vec<Bit> {
    let drawn = Drawn::of(d);
    let mut parts = Vec::new();
    drawn.pieces(6).into_iter().for_each(|b| drawn.lines(b, 0, &mut parts));
    // (the round side of a button is no letter)
    parts.retain(|b| b.h() < 24 || b.w() * 2 >= b.h());
    // words beside each other, about as high, are one bit: what is between them is no more than a space
    parts.sort_by_key(|b| (b.x0, b.y0));
    let mut out: Vec<Bit> = Vec::new();
    for b in parts {
        let fits = |o: &Bit| {
            let (low, high) = (o.h().min(b.h()), o.h().max(b.h()));
            let over = o.y1.min(b.y1).saturating_sub(o.y0.max(b.y0));
            high <= low * 2 && over * 10 >= low * 6 && b.x0 <= o.x1 + low * 13 / 10 && b.x1 > o.x1
        };
        match out.iter_mut().rev().take(400).find(|o| fits(o)) {
            Some(o) => o.with(&b),
            None => out.push(b),
        }
    }
    out.retain(|b| b.h() >= 6 && b.w() >= 5 && b.w() * 5 >= b.h() * 2);
    out.sort_by_key(|b| (b.y0, b.x0));
    out
}

/// One bit made ready for the reader: dark on white, its letters `size` high. With how much larger it is.
fn ready(d: &Dots, b: &Bit, size: f64) -> Option<(Vec<u8>, usize, usize, f64, usize, usize)> {
    // (nothing around it comes along: a border beside the first letter would be read as one)
    let Bit { x0, y0, x1, y1 } = *b;
    let (w, h) = (b.w(), b.h());
    let dots: Vec<[f32; 3]> = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * d.w as usize + x) * 3))
        .map(|i| [f32::from(d.rgb[i]) * 0.9, f32::from(d.rgb[i + 1]) * 1.3, f32::from(d.rgb[i + 2]) * 0.7]).collect();
    let nth = |mut s: Vec<f32>, of: usize| {
        let k = (s.len() * of / 100).min(s.len() - 1);
        *s.select_nth_unstable_by(k, f32::total_cmp).1
    };
    // the ground is what most of it is; the letters' colour is the one farthest from it (their shadow isn't)
    let ground = [0, 1, 2].map(|i| nth(dots.iter().map(|p| p[i]).collect(), 50));
    let from = |p: &[f32; 3]| [p[0] - ground[0], p[1] - ground[1], p[2] - ground[2]];
    let times = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let far: Vec<f32> = dots.iter().map(|p| times(from(p), from(p)).sqrt()).collect();
    let most = nth(far.clone(), 98);
    if most < 20.0 {
        return None;
    }
    let ink = dots.iter().zip(&far).filter(|(_, f)| **f >= most * 0.9).fold(([0f32; 3], 0f32), |(s, n), (p, _)| { let q = from(p); ([s[0] + q[0], s[1] + q[1], s[2] + q[2]], n + 1.0) });
    let ink = ink.0.map(|v| v / ink.1);
    let full = times(ink, ink).max(1.0);
    // each dot is as dark as it is on the way from the ground to the ink
    let l: Vec<f32> = dots.iter().map(|p| 255.0 * (1.0 - (times(from(p), ink) / full).clamp(0.0, 1.0))).collect();
    let k = (size / (h + 6) as f64).clamp(0.4, 3.0);
    let (nw, nh) = (((w as f64 * k) as usize).max(1), ((h as f64 * k) as usize).max(1));
    let mut out = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        let fy = ((y as f64 + 0.5) / k - 0.5).clamp(0.0, h as f64 - 1.0);
        let (a, ty) = (fy as usize, fy.fract() as f32);
        let b = (a + 1).min(h - 1);
        for x in 0..nw {
            let fx = ((x as f64 + 0.5) / k - 0.5).clamp(0.0, w as f64 - 1.0);
            let (c, tx) = (fx as usize, fx.fract() as f32);
            let e = (c + 1).min(w - 1);
            let up = l[a * w + c] * (1.0 - tx) + l[a * w + e] * tx;
            let low = l[b * w + c] * (1.0 - tx) + l[b * w + e] * tx;
            out.push((up * (1.0 - ty) + low * ty) as u8);
        }
    }
    Some((out, nw, nh, k, x0, y0))
}

/// The words on `d`. `near`: a file beside which others may be put for a moment. None: nothing here can read them.
pub(crate) fn read(d: &Dots, near: &Path) -> Option<Vec<Said>> {
    if !chuck_office::see::reads_pictures() {
        return None;
    }
    let mut all = bits(d);
    all.truncate(600);
    // several readers side by side: each does its share
    let share = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4).min(all.len().div_ceil(8).max(1));
    let mut said: Vec<Said> = std::thread::scope(|s| {
        let of: Vec<_> = (0..share).map(|k| {
            let mine: Vec<Bit> = all.iter().skip(k).step_by(share).copied().collect();
            let file = near.with_extension(format!("{k}.pgm"));
            s.spawn(move || part(d, &mine, &file))
        }).collect();
        of.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    in_order(&mut said);
    Some(said)
}

/// As one reads: line by line, and in a line from left to right.
pub(crate) fn in_order(said: &mut [Said]) {
    said.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut from = 0;
    for i in 1..=said.len() {
        if i == said.len() || said[i].y - said[from].y > 7.0 {
            said[from..i].sort_by(|a, b| a.x.total_cmp(&b.x));
            from = i;
        }
    }
}

fn part(d: &Dots, bits: &[Bit], file: &Path) -> Vec<Said> {
    const SPACE: usize = 24;
    let ready: Vec<_> = bits.iter().filter_map(|b| ready(d, b, 38.0)).collect();
    if ready.is_empty() {
        return Vec::new();
    }
    // one below the other, on white
    let w = ready.iter().map(|r| r.1).max().unwrap_or(0) + 2 * SPACE;
    let mut page = vec![255u8; w * SPACE];
    let mut from = Vec::with_capacity(ready.len());
    for (dots, rw, rh, ..) in &ready {
        from.push(page.len() / w);
        for row in dots.chunks(*rw) {
            page.extend(std::iter::repeat_n(255, SPACE));
            page.extend_from_slice(row);
            page.extend(std::iter::repeat_n(255, w - SPACE - rw));
        }
        debug_assert_eq!(dots.len(), rw * rh);
        page.extend(std::iter::repeat_n(255, w * SPACE));
    }
    let mut pgm = format!("P5\n{w} {}\n255\n", page.len() / w).into_bytes();
    pgm.extend(page);
    if std::fs::write(file, pgm).is_err() {
        return Vec::new();
    }
    let words = chuck_office::see::places(file).unwrap_or_default();
    let _ = std::fs::remove_file(file);
    let mut out: Vec<Vec<(String, f64, f64)>> = vec![Vec::new(); ready.len()];
    for w in &words {
        let mid = (w.y0 + w.y1) / 2.0;
        let i = from.partition_point(|y| (*y as f64) - SPACE as f64 / 2.0 <= mid).saturating_sub(1);
        let (.., k, x0, _) = ready[i];
        let at = |x: f64| x0 as f64 + (x - SPACE as f64) / k;
        out[i].push((w.t.clone(), at(w.x0), at(w.x1)));
    }
    out.into_iter().zip(&ready).filter(|(p, _)| !p.is_empty()).map(|(mut parts, (_, _, rh, k, _, y0))| {
        parts.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (x0, x1) = (parts[0].1, parts[parts.len() - 1].2);
        Said::new(parts, (x0 + x1) / 2.0, *y0 as f64 + *rh as f64 / k / 2.0)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet with little blocks for letters.
    fn sheet(w: u32, h: u32, words: &[(u32, u32, u32, u32)]) -> Dots {
        let mut d = Dots { w, h, rgb: vec![30; (w * h * 3) as usize] };
        let mut dot = |x: u32, y: u32| (0..3).for_each(|i| d.rgb[((y * w + x) * 3 + i) as usize] = 220);
        for (x, y, letters, high) in words {
            for l in 0..*letters {
                (0..*high).for_each(|dy| [0, 4].iter().for_each(|dx| dot(x + l * 8 + dx, y + dy)));
            }
        }
        d
    }

    #[test]
    fn a_screen_falls_into_its_bits_of_text() {
        // two words of one phrase, a button far beside it, a line below, a heading; and a frame around it all
        let mut d = sheet(400, 200, &[(20, 20, 4, 11), (60, 20, 6, 11), (300, 20, 4, 11), (20, 40, 9, 11), (20, 80, 5, 30)]);
        for x in 5..395u32 {
            for y in [5u32, 190] {
                (0..3).for_each(|i| d.rgb[((y * 400 + x) * 3 + i) as usize] = 200);
            }
        }
        for y in 5..190u32 {
            for x in [5u32, 394] {
                (0..3).for_each(|i| d.rgb[((y * 400 + x) * 3 + i) as usize] = 200);
            }
        }
        let b: Vec<(usize, usize, usize, usize)> = bits(&d).iter().map(|b| (b.x0, b.y0, b.w(), b.h())).filter(|b| b.2 > 8).collect();
        assert_eq!(b, [(20, 20, 86, 12), (300, 20, 30, 12), (20, 40, 70, 12), (20, 80, 38, 31)]);
        assert!(bits(&Dots { w: 1, h: 1, rgb: vec![0; 3] }).is_empty() && bits(&sheet(50, 50, &[])).is_empty());
        // what is made ready is dark on white, whatever it was
        let (dots, w, h, k, x, y) = ready(&d, &Bit { x0: 20, y0: 20, x1: 106, y1: 32 }, 36.0).unwrap();
        assert_eq!((dots.len(), x, y, k), (w * h, 20, 20, 2.0));
        assert!(dots[4] > 240 && dots[(h / 2) * w] < 20, "{} {}", dots[4], dots[(h / 2) * w]);
    }

    /// An open menu over a text, as a real program draws them (needs tesseract).
    /// `CHUCK_SCREEN=<a png>` reads another picture and says what is on it.
    #[test]
    fn a_menu_over_a_text_is_read() {
        if !chuck_office::see::reads_pictures() {
            return eprintln!("skipped: no tesseract here");
        }
        let near = std::env::temp_dir().join(format!("chuck-letters-{}.png", std::process::id()));
        if let Some(p) = std::env::var_os("CHUCK_SCREEN") {
            let d = Dots::open(Path::new(&p)).unwrap();
            let t0 = std::time::Instant::now();
            let w = read(&d, &near).unwrap();
            println!("{} ms, {} bits", t0.elapsed().as_millis(), w.len());
            if std::env::var_os("CHUCK_BITS").is_some() {
                bits(&d).iter().for_each(|b| println!("{b:?}"));
            }
            return w.iter().for_each(|w| println!("{:.0},{:.0}: {}", w.x, w.y, w.text));
        }
        let d = Dots::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures/menu.png")).unwrap();
        let w = read(&d, &near).unwrap();
        let s = crate::screen::Shot { path: near, width: d.w, height: d.h, scale: 1.0, words: w, read: true, view: Default::default() };
        for (t, x, y) in [("File", 19, 9), ("View", 162, 9), ("Document", 226, 9), ("Select Font...", 207, 34), ("Color Scheme", 211, 60), ("Line Numbers", 211, 85),
                          ("Menubar", 195, 111), ("Ctrl+M", 328, 111), ("Toolbar", 190, 136), ("Statusbar", 196, 161), ("Fullscreen", 199, 187), ("bread", 25, 112)] {
            let (a, b) = crate::screen::find(t, &s).unwrap_or_else(|e| panic!("{e}: {:#?}", s.words));
            assert!((a - f64::from(x)).abs() < 12.0 && (b - f64::from(y)).abs() < 6.0, "{t}: {a},{b}");
        }
    }

    #[test]
    fn lines_held_together_by_a_pointer_come_apart() {
        let mut d = sheet(200, 80, &[(20, 10, 12, 11), (20, 30, 12, 11), (20, 50, 12, 11)]);
        for y in 10..60u32 {
            (0..3).for_each(|i| d.rgb[((y * 200 + 60) * 3 + i) as usize] = 90); // (thin, over all three)
        }
        assert_eq!(bits(&d).iter().filter(|b| b.w() > 80).count(), 3, "{:?}", bits(&d));
    }
}
