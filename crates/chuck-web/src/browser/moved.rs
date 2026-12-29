//! Between looking at a picture of a page and clicking into it lies a whole thought. A list has moved on by a line meanwhile, a
//! window has come up: what was seen there isn't there any more, and the click would go to something else.

/// Light and dark of a picture.
pub struct Grey {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Grey {
    pub fn of(png: &[u8]) -> Option<Grey> {
        let mut d = png::Decoder::new(std::io::Cursor::new(png));
        d.set_transformations(png::Transformations::normalize_to_color8());
        let mut r = d.read_info().ok()?;
        let mut buf = vec![0; r.output_buffer_size()?];
        let f = r.next_frame(&mut buf).ok()?;
        let n = f.color_type.samples();
        let px = buf.get(..f.buffer_size())?.chunks_exact(n)
            .map(|p| if n < 3 { p[0] } else { ((u32::from(p[0]) * 77 + u32::from(p[1]) * 151 + u32::from(p[2]) * 28) >> 8) as u8 }).collect();
        Some(Grey { w: f.width as usize, h: f.height as usize, px })
    }

    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// What lies around a point, as wide as a few words and as high as one line; and the colour of the ground there.
    fn around(&self, (x, y): (f64, f64)) -> (Vec<u8>, u8) {
        let (x, y) = (x.max(0.0) as usize, y.max(0.0) as usize);
        let mut v = Vec::new();
        for r in y.saturating_sub(12)..(y + 13).min(self.h) {
            v.extend_from_slice(&self.px[r * self.w + x.saturating_sub(110).min(self.w)..r * self.w + (x + 111).min(self.w)]);
        }
        let mut s = v.clone();
        s.sort_unstable();
        let ground = s.get(s.len() / 2).copied().unwrap_or(0);
        (v, ground)
    }
}

/// Is something else at that place now? (The same words on another ground, as when a line is marked, are the same.)
pub fn another(was: &Grey, now: &Grey, at: (f64, f64)) -> bool {
    if was.size() != now.size() {
        return false;
    }
    let ((a, ga), (b, gb)) = (was.around(at), now.around(at));
    let (mut both, mut one) = (0u32, 0u32);
    for (p, q) in a.iter().zip(&b) {
        match (p.abs_diff(ga) > 40, q.abs_diff(gb) > 40) {
            (true, true) => both += 1,
            (false, false) => {}
            _ => one += 1,
        }
    }
    // (nothing written there: it is another one only when its colour is quite another)
    if both + one < 30 { return ga.abs_diff(gb) > 60 }
    f64::from(one) > 0.5 * f64::from(both + one)
}

/// Two pictures taken right after one another: does it never stand still there?
pub fn in_motion(a: &Grey, b: &Grey, at: (f64, f64)) -> bool {
    let ((p, _), (q, _)) = (a.around(at), b.around(at));
    p.iter().zip(&q).filter(|(p, q)| p.abs_diff(**q) > 40).count() * 50 > p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_moved_is_another_and_a_marked_one_is_not() {
        let line = |marks: &[usize], ground: u8, ink: u8| {
            let mut px = vec![ground; 300 * 40];
            for m in marks { for y in 14..26 { for x in 0..4 { px[y * 300 + 60 + m * 11 + x] = ink; } } }
            Grey { w: 300, h: 40, px }
        };
        let was = line(&[0, 2, 3, 7, 9, 12], 250, 20);
        assert!(!another(&was, &line(&[0, 2, 3, 7, 9, 12], 250, 20), (150.0, 20.0)));
        assert!(!another(&was, &line(&[0, 2, 3, 7, 9, 12], 190, 20), (150.0, 20.0)), "marked");
        assert!(!another(&was, &line(&[0, 2, 3, 7, 9, 12, 13], 250, 20), (150.0, 20.0)), "a letter more");
        assert!(another(&was, &line(&[1, 4, 5, 8, 10], 250, 20), (150.0, 20.0)), "other words");
        assert!(another(&was, &line(&[], 250, 20), (150.0, 20.0)), "gone");
        assert!(another(&line(&[], 250, 0), &line(&[], 40, 0), (150.0, 20.0)) && !another(&line(&[], 250, 0), &line(&[], 230, 0), (150.0, 20.0)));
    }
}
