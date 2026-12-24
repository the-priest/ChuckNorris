//! The welcome screen's background: the fabric Chuck is woven from. A port
//! of the Python app's GlyphField.
//!
//! A hidden net of tiny code glyphs. At rest nothing is drawn (no idle
//! cost). Move the pointer and a soft lens of the fabric surfaces under it,
//! bulging gently and settling when you stop. Click and the fabric is
//! struck: a lobed wavefront (its own shape per strike, drifting as it
//! travels) rolls out, pushing glyphs ahead of it out and pulling those
//! behind back with a sideways weave; neighbours on the crest are joined by
//! faint threads; an edge, a crest and a wake in the look's own colours, where characters keep decoding as it fades. At the
//! window's edges it comes back, fainter, as water does. Frames visit only the
//! glyphs near each front, and the wake thins out when frames run long.
//!
//! Where nothing else is, the ripple brings up a face: Chuck Norris, to whom this is a bow. The front draws him
//! character by character as it passes, he moves with the water until it calms, looks at you, and sinks again.
//! Honours the desktop's reduce-animation setting.

use gtk::prelude::*;
use gtk::{cairo, glib};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;
use std::time::Instant;

const CHARS: &str = "{}[]()<>=;:+-*/#&|~$%01λ0123456789abcdef";
const CELL_W: f64 = 5.0;
const CELL_H: f64 = 6.4;
const FONT: f64 = 4.7;
const SPEED: f64 = 300.0;
const LIFE: f64 = 2.6;
const LEAD: f64 = 7.0;
const WAKE: f64 = 104.0;
/// From one ring of the wake to the next.
const RINGS: f64 = 19.0;
const LOBE: f64 = 0.24;
const PUSH: f64 = 6.0;
const WEAVE: f64 = 3.0;
/// Each strike sends a main front and a slower, fainter echo:
/// (speed, strength, shape seed offset, wake length).
const FRONTS: [(f64, f64, u64, f64); 2] = [(1.0, 1.0, 0, 104.0), (0.6, 0.55, 17, 40.0)];
const BLOOM_R: f64 = 46.0;
const BLOOM_T: f64 = 0.45;
const LEVELS: usize = 6;
const MAX_WAVES: usize = 4;
const ANGLES: usize = 128;
const LENS_R: f64 = 120.0;
const LENS_FADE: f64 = 0.9;
const STEP: i32 = 320;
/// How many colours a front has: its lead, its crest, its wake (`style::ripple`).
const BANDS: usize = 3;

/// What of a front comes back from the window's edge.
const BACK: f64 = 0.42;

/// His face: how light each point is (the high four bits) and how much of it is there (`tools/portrait.py`).
const FACE: &[u8] = include_bytes!("portrait.bin");
const FACE_COLS: usize = 132;
const FACE_ROWS: usize = 122;
/// Its width to its height.
const FACE_WIDE: f64 = 326.0 / 380.0;
/// Characters from hardly any ink to much.
const INK: &str = ".:-~;=+<>/|(){}[]?λ1c7fa3e5d69b0$%&#8@";
const FACE_LEVELS: usize = 14;
/// How long he stays once he is there.
const STAYS: f64 = 3.4;
const SINKS: f64 = 1.25;

/// A face in the water: where it is, whose strikes move it, until when it stays.
struct Face {
    x: f64,
    y: f64,
    h: f64,
    /// (where, when): the first one brought it up, the others stir it.
    strikes: Vec<(f64, f64, f64)>,
    until: f64,
    /// It is over what stands there: that makes room.
    hides: bool,
    sank: bool,
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number from 0 to 1 that belongs to a point.
fn grain(r: usize, c: usize) -> f64 {
    let n = (r as u64).wrapping_mul(0x9E37_79B9).wrapping_add((c as u64).wrapping_mul(0x85EB_CA6B));
    ((n ^ (n >> 15)).wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f64 / (1u64 << 24) as f64
}

impl Face {
    fn w(&self) -> f64 {
        self.h * FACE_WIDE
    }

    /// When a strike's front is at this distance.
    fn at(d: f64) -> f64 {
        (d / 420.0).min(1.3)
    }

    /// How much of him is there: what makes room for him goes by it.
    fn there(&self, now: f64) -> f64 {
        let a = now - self.strikes[0].2;
        smooth(a / 0.55) * (1.0 - smooth((now - self.until - 0.25) / (SINKS - 0.25)))
    }

    /// How much of a point (in the window) he covers.
    fn covers(&self, x: f64, y: f64, there: f64) -> f64 {
        let (u, v) = ((x - self.x) / self.w(), (y - self.y) / self.h);
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return 0.0;
        }
        f64::from(FACE[(v * FACE_ROWS as f64) as usize * FACE_COLS + (u * FACE_COLS as f64) as usize] & 15) / 15.0 * there
    }
}

/// Where he comes up: as near to the strike as he fits, as large as there is room, on none of `taken`.
/// -> left, top, height.
fn place(w: f64, h: f64, at: (f64, f64), taken: &[(f64, f64, f64, f64)]) -> Option<(f64, f64, f64)> {
    let mut size = (h * 0.62).min(500.0).min((w - 16.0) / FACE_WIDE);
    while size >= 200.0 {
        let fw = size * FACE_WIDE;
        let (mx, my) = ((w - fw - 8.0).max(8.0), (h - size - 4.0).max(4.0));
        let near = |x: f64, y: f64| (x.clamp(8.0, mx), y.clamp(4.0, my));
        let (cx, cy) = (at.0 - fw / 2.0, at.1 - size / 2.0);
        let mut spots = vec![near(cx, cy)];
        for t in taken {
            spots.extend([near(cx, t.1 - size - 6.0), near(cx, t.1 + t.3 + 6.0), near(t.0 - fw - 6.0, cy), near(t.0 + t.2 + 6.0, cy)]);
        }
        let free = |s: &&(f64, f64)| taken.iter().all(|t| s.0 + fw <= t.0 || s.0 >= t.0 + t.2 || s.1 + size <= t.1 || s.1 >= t.1 + t.3);
        let far = |s: &(f64, f64)| (s.0 - cx).hypot(s.1 - cy);
        if let Some(s) = spots.iter().filter(free).min_by(|a, b| far(a).total_cmp(&far(b))) {
            return Some((s.0, s.1, size));
        }
        size *= 0.93;
    }
    None
}

/// A strike's front: where, when, its seed, and which of FRONTS.
type Front = (f64, f64, f64, u64, (f64, f64, u64, f64));

#[derive(Clone, Copy)]
struct Glyph {
    x: f64,
    y: f64,
    ci: usize,
    bright: f64,
    seed: u64,
}

/// What a glyph is doing this frame: intensity, push, age, band.
#[derive(Clone, Copy)]
struct Lit {
    k: f64,
    dx: f64,
    dy: f64,
    age: f64,
    band: usize,
}

#[derive(Default)]
struct Field {
    ripples: Vec<(f64, f64, f64, u64)>,
    pointer: Option<(f64, f64, f64)>,
    lens_since: f64,
    lens_shape: Option<(f64, Vec<f64>)>,
    strikes: u64,
    faces: Vec<Face>,
    size: (i32, i32),
    /// The window as it is: where the water ends.
    span: (f64, f64),
    rows: Vec<Vec<Option<Glyph>>>,
    gids: Option<Vec<u64>>,
    lead: Vec<f64>,
    wake: Vec<f64>,
    ticking: bool,
    /// 0-3: how much of the wake to skip when frames run slow.
    thin: u64,
    frame_ms: f64,
    /// Where words are: x, y, width, height.
    clear: Vec<(f64, f64, f64, f64)>,
}

/// How much of a glyph there is at this point: none where words are, and all of it a little way off.
fn room(clear: &[(f64, f64, f64, f64)], x: f64, y: f64) -> f64 {
    clear.iter().map(|&(l, t, w, h)| {
        let (dx, dy) = ((l - x).max(x - l - w).max(0.0), (t - y).max(y - t - h).max(0.0));
        ((dx.hypot(dy) - 4.0) / 26.0).clamp(0.0, 1.0)
    }).fold(1.0, f64::min)
}

fn now() -> f64 {
    thread_local!(static T0: Instant = Instant::now());
    T0.with(|t| t.elapsed().as_secs_f64())
}

pub(crate) fn animations_on() -> bool {
    gtk::Settings::default().is_none_or(|s| s.is_gtk_enable_animations())
}

/// A small deterministic generator (the net looks the same every time).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

impl Field {
    fn new() -> Field {
        Field {
            lead: (0..=(LEAD * 3.0) as usize).map(|o| (-(o as f64 / LEAD).powi(2)).exp()).collect(),
            wake: (0..=WAKE as usize).map(|o| (-(o as f64) / (WAKE * 0.38)).exp()).collect(),
            ..Field::default()
        }
    }

    fn ensure(&mut self, w: i32, h: i32) {
        self.span = (w as f64, h as f64);
        let ww = (w / STEP + 1) * STEP;
        let hh = (h / STEP + 1) * STEP;
        if (ww, hh) == self.size && !self.rows.is_empty() {
            return;
        }
        let mut rnd = Rng(0x0C4C);
        let (cx, cy) = (w as f64 / 2.0, h as f64 * 0.42);
        let maxd = cx.max(w as f64 - cx).hypot(cy.max(h as f64 - cy)).max(1.0);
        let n = CHARS.chars().count();
        let mut rows = Vec::new();
        for r in 0..=(hh as f64 / CELL_H) as usize {
            let mut row = Vec::new();
            for c in 0..=(ww as f64 / CELL_W) as usize {
                if rnd.next() < 0.1 {
                    row.push(None); // a few gaps keep it organic
                    continue;
                }
                let x = c as f64 * CELL_W + 1.0 + (r % 2) as f64 * (CELL_W / 2.0);
                let y = r as f64 * CELL_H + 7.0;
                let d = (x - cx).hypot(y - cy) / maxd;
                // dimmer behind the content in the middle, brighter toward the edges
                let bright = (0.55 + rnd.next() * 0.45) * (0.5 + 0.5 * (d * 1.25).min(1.0));
                row.push(Some(Glyph { x, y, ci: rnd.below(n), bright, seed: rnd.below(997) as u64 }));
            }
            rows.push(row);
        }
        self.rows = rows;
        self.size = (ww, hh);
    }

    fn lens_strength(&self, now: f64) -> f64 {
        let Some((_, _, t)) = self.pointer else { return 0.0 };
        let idle = now - t;
        let rise = ((now - self.lens_since) / 0.25).min(1.0);
        rise * (1.0 - (idle - 0.35).max(0.0) / LENS_FADE).max(0.0)
    }

    /// This strike's radius multiplier per angle bin: smooth, lobed, and
    /// drifting with time, so no two strikes spread alike.
    fn front(seed: u64, age: f64) -> Vec<f64> {
        let mut rnd = seed.wrapping_mul(2654435761) & 0xFFFF_FFFF;
        let mut terms = Vec::new();
        for k in [2.0f64, 3.0, 5.0, 7.0] {
            rnd = (rnd.wrapping_mul(1103515245).wrapping_add(12345)) & 0x7FFF_FFFF;
            let ph = rnd as f64 / 0x7FFF_FFFF as f64 * 2.0 * PI;
            rnd = (rnd.wrapping_mul(1103515245).wrapping_add(12345)) & 0x7FFF_FFFF;
            let amp = (0.35 + rnd as f64 / 0x7FFF_FFFF as f64 * 0.65) / k.powf(0.7);
            let drift = if k as i64 % 2 == 1 { 1.0 } else { -1.0 } * 0.5 / k;
            terms.push((k, ph, amp, drift));
        }
        let norm: f64 = terms.iter().map(|t| t.2).sum::<f64>().max(1e-9);
        (0..ANGLES).map(|i| {
            let th = i as f64 / ANGLES as f64 * 2.0 * PI;
            let v: f64 = terms.iter().map(|(k, p, a, s)| a * (k * th + p + s * age * 2.0 * PI).sin()).sum();
            1.0 + LOBE * v / norm
        }).collect()
    }

    /// Every glyph a strike (or the pointer's lens) is on.
    fn lit(&mut self, now: f64) -> HashMap<usize, Lit> {
        let mut hit: HashMap<usize, Lit> = HashMap::new();
        let (cw, ch) = (CELL_W, CELL_H);
        let nlead = self.lead.len() - 1;
        let sparse = 5 + 3 * self.thin;
        let nrows = self.rows.len();
        let a = ANGLES;
        let a_k = a as f64 / (2.0 * PI);
        let mut fronts: Vec<Front> = self.ripples.iter()
            .flat_map(|&(rx, ry, t0, seed)| FRONTS.iter().map(move |f| (rx, ry, t0, seed, *f))).collect();
        // from the edges it comes back: as if struck as far behind them
        let (w, h) = self.span;
        for &(rx, ry, t0, seed) in self.ripples.iter().filter(|_| w > 0.0 && self.thin < 2) {
            let far = SPEED * (now - t0) * (1.0 + LOBE);
            for (x, y, wall) in [(-rx, ry, rx), (2.0 * w - rx, ry, w - rx), (rx, -ry, ry), (rx, 2.0 * h - ry, h - ry)] {
                if (0.0..far).contains(&wall) {
                    fronts.push((x, y, t0, seed + 5, (1.0, BACK, 0, 44.0)));
                }
            }
        }
        for (rx, ry, t0, seed, (fsp, fam, fso, fwk)) in fronts {
            let age = now - t0;
            // the front decelerates a little as it spreads, like a real wave
            let rad = fsp * SPEED * age * (1.0 - 0.18 * age / LIFE);
            let amp = fam * (1.0 - age / LIFE).max(0.0).powf(1.6);
            if amp <= 0.02 {
                continue;
            }
            let nwake = (fwk as usize).min(self.wake.len() - 1);
            let shape = Field::front(seed + fso, age);
            let lo = shape.iter().cloned().fold(f64::MAX, f64::min);
            let hi = shape.iter().cloned().fold(f64::MIN, f64::max);
            // the shape's local extremes around each angle, so a row only scans where the front is near it
            let win = 9usize;
            let ext: Vec<f64> = shape[a - win..].iter().chain(shape.iter()).chain(shape[..win].iter()).cloned().collect();
            let lo_w: Vec<f64> = (0..a).map(|b| ext[b..b + 2 * win + 1].iter().cloned().fold(f64::MAX, f64::min)).collect();
            let hi_w: Vec<f64> = (0..a).map(|b| ext[b..b + 2 * win + 1].iter().cloned().fold(f64::MIN, f64::max)).collect();
            let tick = (age * 18.0) as u64;
            let r1 = (rad * lo - nwake as f64).max(0.0);
            let r2 = rad * hi + nlead as f64;
            let (r1s, r2s) = (r1 * r1, r2 * r2);
            let row_lo = (((ry - r2 - 7.0) / ch).floor().max(0.0)) as usize;
            let row_hi = ((((ry + r2 - 7.0) / ch).floor() + 1.0).max(0.0) as usize).min(nrows.saturating_sub(1));
            let cap2 = (rad * lo * 0.8).powi(2);
            for r in row_lo..=row_hi {
                let y = r as f64 * ch + 7.0;
                let dy = y - ry;
                let dy2 = dy * dy;
                if dy2 > r2s {
                    continue;
                }
                let shift = 1.0 + (r % 2) as f64 * (cw / 2.0);
                let mut deep = -1.0f64;
                let spans: Vec<(f64, f64)> = if dy2 < cap2 {
                    // the row crosses the front twice: bound each crossing locally
                    let cx = (rad * rad - dy2).max(0.0).sqrt();
                    let mut sp = Vec::new();
                    let mut deeps = Vec::new();
                    for side in [-1.0f64, 1.0] {
                        let b = (((dy.atan2(side * cx) + PI) * a_k) as usize) % a;
                        let ri = (rad * lo_w[b] - nwake as f64).max(0.0);
                        let ro = rad * hi_w[b] + nlead as f64;
                        let xi = if ri * ri > dy2 { (ri * ri - dy2).sqrt() } else { 0.0 };
                        let xo = (ro * ro - dy2).max(0.0).sqrt();
                        let rd = rad * lo_w[b] - 12.0;
                        deeps.push(if rd > 0.0 && rd * rd > dy2 { (rd * rd - dy2).sqrt() } else { -1.0 });
                        sp.push(if side < 0.0 { (rx - xo, rx - xi) } else { (rx + xi, rx + xo) });
                    }
                    deep = deeps.iter().cloned().fold(f64::MAX, f64::min); // in the wake on BOTH sides, or nowhere
                    sp
                } else {
                    let outer = (r2s - dy2).sqrt();
                    let inner = if dy2 < r1s { (r1s - dy2).sqrt() } else { 0.0 };
                    // a row through the ring's cap is one span, else one each side
                    if inner == 0.0 { vec![(rx - outer, rx + outer)] } else { vec![(rx - outer, rx - inner), (rx + inner, rx + outer)] }
                };
                let row = &self.rows[r];
                for (xa, xb) in spans {
                    let c0 = ((xa - shift) / cw).floor().max(0.0) as usize;
                    let c1 = ((((xb - shift) / cw).floor() + 1.0).max(0.0) as usize).min(row.len().saturating_sub(1));
                    for (c, g) in row.iter().enumerate().take(c1 + 1).skip(c0) {
                        let Some(g) = g else { continue };
                        let dx = g.x - rx;
                        if -deep < dx && dx < deep && (g.seed + tick) % sparse > 1 {
                            continue; // deep wake, and not its turn to decode
                        }
                        let d = (dx * dx + dy2).sqrt();
                        let th = dy.atan2(dx);
                        let o = d - rad * shape[(((th + PI) * a_k) as usize) % a];
                        let (k, band, wave);
                        if o >= 0.0 {
                            if o >= nlead as f64 {
                                continue;
                            }
                            k = amp * self.lead[o as usize];
                            band = 0;
                            wave = 1.0;
                        } else {
                            let o = -o;
                            if o >= nwake as f64 {
                                continue;
                            }
                            band = if o < 12.0 { 1 } else { 2 };
                            // rings follow it, closer and fainter; between them it decodes: a shifting few glyphs at a time
                            let ring = 0.5 + 0.5 * (o / RINGS * 2.0 * PI).cos();
                            if band == 2 && (g.seed + tick) % sparse > if ring > 0.55 { 3 } else { 0 } {
                                continue;
                            }
                            k = amp * self.wake[o as usize] * if band == 2 { 0.3 + 0.95 * ring * ring } else { 1.0 };
                            wave = if o < 28.0 { 1.0 - o / 14.0 } else { -1.0 }; // out, then back
                        }
                        if k < 0.04 {
                            continue;
                        }
                        let e = hit.entry(r * 4096 + c).or_insert(Lit { k: 0.0, dx: 0.0, dy: 0.0, age, band });
                        e.k += k;
                        if band < e.band {
                            e.band = band;
                        }
                        if d > 0.5 {
                            let (ux, uy) = (dx / d, dy / d);
                            let push = k * PUSH * wave;
                            let weave = k * WEAVE * (th * 6.0 + age * 7.0 + g.seed as f64).sin();
                            e.dx += ux * push - uy * weave;
                            e.dy += uy * push + ux * weave;
                        }
                    }
                }
            }
        }
        // the bloom where a strike landed
        for &(rx, ry, t0, _) in &self.ripples {
            let age = now - t0;
            if age >= BLOOM_T {
                continue;
            }
            let fade = (1.0 - age / BLOOM_T).powi(2);
            let rr = BLOOM_R * (0.6 + 0.8 * age / BLOOM_T);
            let r_lo = (((ry - rr - 7.0) / ch).floor().max(0.0)) as usize;
            let r_hi = ((((ry + rr - 7.0) / ch).floor() + 1.0).max(0.0) as usize).min(nrows.saturating_sub(1));
            for (r, row) in self.rows.iter().enumerate().take(r_hi + 1).skip(r_lo) {
                let dy = r as f64 * ch + 7.0 - ry;
                if dy.abs() >= rr {
                    continue;
                }
                let span = (rr * rr - dy * dy).sqrt();
                let shift = 1.0 + (r % 2) as f64 * (cw / 2.0);
                let c0 = ((rx - span - shift) / cw).floor().max(0.0) as usize;
                let c1 = ((((rx + span - shift) / cw).floor() + 1.0).max(0.0) as usize).min(row.len().saturating_sub(1));
                for (c, g) in row.iter().enumerate().take(c1 + 1).skip(c0) {
                    let Some(g) = g else { continue };
                    let f = 1.0 - ((g.x - rx).powi(2) + dy * dy).sqrt() / rr;
                    if f <= 0.0 || (g.seed % 100) as f64 / 100.0 > f * 1.6 {
                        continue; // a soft, grainy edge
                    }
                    let e = hit.entry(r * 4096 + c).or_insert(Lit { k: 0.0, dx: 0.0, dy: 0.0, age, band: 0 });
                    e.k += fade * f * 1.2;
                    e.band = 0;
                }
            }
        }
        // the lens under the pointer
        let lens = self.lens_strength(now);
        if let (true, Some((px, py, _))) = (lens > 0.0, self.pointer) {
            if self.lens_shape.as_ref().is_none_or(|(t, _)| now - t > 0.05) {
                self.lens_shape = Some((now, Field::front(4243, now * 0.25))); // a slowly breathing outline
            }
            let lshape = &self.lens_shape.as_ref().unwrap().1;
            let rr = LENS_R * lshape.iter().cloned().fold(f64::MIN, f64::max);
            let r_lo = (((py - rr - 7.0) / ch).floor().max(0.0)) as usize;
            let r_hi = ((((py + rr - 7.0) / ch).floor() + 1.0).max(0.0) as usize).min(nrows.saturating_sub(1));
            let breathe = 0.85 + 0.15 * (now * 2.4).sin();
            for r in r_lo..=r_hi {
                let row = &self.rows[r];
                let dy = r as f64 * ch + 7.0 - py;
                if dy.abs() > rr {
                    continue;
                }
                let span = (rr * rr - dy * dy).sqrt();
                let shift = 1.0 + (r % 2) as f64 * (cw / 2.0);
                let c0 = ((px - span - shift) / cw).floor().max(0.0) as usize;
                let c1 = ((((px + span - shift) / cw).floor() + 1.0).max(0.0) as usize).min(row.len().saturating_sub(1));
                for (c, g) in row.iter().enumerate().take(c1 + 1).skip(c0) {
                    let Some(g) = g else { continue };
                    let dx = g.x - px;
                    let d = (dx * dx + dy * dy).sqrt();
                    let edge = LENS_R * lshape[(((dy.atan2(dx) + PI) * a_k) as usize) % a];
                    if d >= edge {
                        continue;
                    }
                    let f = 1.0 - d / edge;
                    // the edge dissolves glyph by glyph instead of stopping at a line
                    if (g.seed % 97) as f64 / 97.0 > f * 2.2 {
                        continue;
                    }
                    let k = lens * 0.5 * f * breathe;
                    if k < 0.03 {
                        continue;
                    }
                    let e = hit.entry(r * 4096 + c).or_insert(Lit { k: 0.0, dx: 0.0, dy: 0.0, age: now - self.lens_since, band: 2 });
                    e.k += k;
                    if d > 0.5 {
                        // a lens: bulge outward, gently
                        let b = lens * 3.2 * f * (1.0 - f);
                        e.dx += dx / d * b;
                        e.dy += dy / d * b;
                    }
                }
            }
        }
        hit
    }

    fn paint(&mut self, cr: &cairo::Context) {
        let t = now();
        let hit = self.lit(t);
        if hit.is_empty() && self.faces.is_empty() {
            return;
        }
        cr.select_font_face("monospace", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
        cr.set_font_size(FONT);
        // grey antialiasing, no hinting: identical at 6px and far cheaper
        if let Ok(mut fo) = cairo::FontOptions::new() {
            fo.set_antialias(cairo::Antialias::Gray);
            fo.set_hint_style(cairo::HintStyle::None);
            fo.set_hint_metrics(cairo::HintMetrics::Off);
            cr.set_font_options(&fo);
        }
        if self.gids.is_none() {
            let sf = cr.scaled_font();
            self.gids = Some(CHARS.chars().chain(INK.chars()).map(|c| sf.text_to_glyphs(0.0, 0.0, &c.to_string()).ok()
                .and_then(|(g, _)| g.first().map(|g| g.index())).unwrap_or(0)).collect());
        }
        let gids = self.gids.as_ref().unwrap();
        let n = CHARS.chars().count();
        let there: Vec<(&Face, f64)> = self.faces.iter().map(|f| (f, f.there(t))).collect();
        let bands = crate::style::ripple();
        let ((tr, tg, tb), (nr, ng, nb)) = (bands[1], bands[2]);
        let mut buckets: Vec<Vec<Vec<cairo::Glyph>>> = (0..BANDS).map(|_| (0..LEVELS).map(|_| Vec::new()).collect()).collect();
        let mut pos: HashMap<usize, (f64, f64, f64)> = HashMap::new();
        for (&key, l) in &hit {
            let Some(Some(g)) = self.rows.get(key >> 12).and_then(|r| r.get(key & 4095)) else { continue };
            let inten = (l.k * 1.6).min(1.0);
            let quiet = there.iter().map(|(f, k)| f.covers(g.x, g.y, *k)).fold(0.0, f64::max);
            let v = inten * (0.35 + 0.65 * g.bright) * room(&self.clear, g.x, g.y).max(quiet) * (1.0 - 0.88 * quiet);
            if v < 0.05 {
                continue;
            }
            let lvl = ((v * LEVELS as f64) as usize).min(LEVELS - 1);
            let mut ci = g.ci;
            if inten > 0.4 || l.band == 2 {
                // decoding: characters flip
                ci = ((g.seed as f64 + (l.age * if l.band < 2 { 26.0 } else { 9.0 }).floor()) as usize) % n;
            }
            let (gx, gy) = (g.x + l.dx, g.y + l.dy);
            if v >= 0.42 {
                pos.insert(key, (gx + 1.5, gy - 2.0, v));
            }
            buckets[l.band][lvl].push(cairo::Glyph::new(gids[ci], gx, gy));
        }
        // threads: the woven mesh, only where the fabric flexes hardest
        let mut lines: [Vec<(f64, f64, f64, f64)>; 2] = [Vec::new(), Vec::new()];
        let mut budget = 700 / (1 + self.thin as i64);
        for (&key, &(x1, y1, v1)) in &pos {
            let r = key >> 12;
            for nb in [key + 1, (key + 4096).wrapping_sub(if r % 2 == 1 { 0 } else { 1 })] {
                let Some(&(x2, y2, v2)) = pos.get(&nb) else { continue };
                lines[usize::from(v1.min(v2) > 0.7)].push((x1, y1, x2, y2));
                budget -= 1;
            }
            if budget <= 0 {
                break;
            }
        }
        cr.set_line_width(0.6);
        for (i, segs) in lines.iter().enumerate() {
            if segs.is_empty() {
                continue;
            }
            for &(x1, y1, x2, y2) in segs {
                cr.move_to(x1, y1);
                cr.line_to(x2, y2);
            }
            cr.set_source_rgba(tr, tg, tb, 0.10 + 0.12 * i as f64);
            let _ = cr.stroke();
        }
        for (band, levels) in buckets.iter().enumerate() {
            let (br, bg, bb) = bands[band];
            for (lvl, glyphs) in levels.iter().enumerate() {
                if glyphs.is_empty() {
                    continue;
                }
                let t = (lvl as f64 + 0.5) / LEVELS as f64;
                // dim glyphs lean neutral; bright ones take the band's colour
                let mix = 0.35 + 0.65 * t;
                cr.set_source_rgba(nr + (br - nr) * mix, ng + (bg - ng) * mix, nb + (bb - nb) * mix,
                                   (0.14 + t * 0.85).min(0.95));
                let _ = cr.show_glyphs(glyphs);
            }
        }
        for f in &self.faces {
            face(cr, f, t, &gids[n..], bands);
        }
    }
}

/// Him, as the water has him now.
fn face(cr: &cairo::Context, f: &Face, now: f64, gids: &[u64], [ink, accent, faint]: [(f64, f64, f64); 3]) {
    let dark = crate::style::is_dark();
    let (pw, ph) = (f.w() / FACE_COLS as f64, f.h / FACE_ROWS as f64);
    let (sx, sy, t0) = f.strikes[0];
    let age = now - t0;
    let sinking = now - f.until;
    // light and shade in so many steps; the front's edge in the accent
    let mut steps: Vec<Vec<cairo::Glyph>> = (0..2 * FACE_LEVELS).map(|_| Vec::new()).collect();
    let across: Vec<f64> = (0..FACE_COLS).map(|c| (c as f64 * 0.094 + now * 3.9).sin()).collect();
    for r in 0..FACE_ROWS {
        let y = f.y + (r as f64 + 0.8) * ph;
        let along = (r as f64 * 0.17 + now * 4.7).sin() * 0.7 + (r as f64 * 0.068 - now * 2.3).sin() * 0.3;
        for (c, bend) in across.iter().enumerate() {
            let b = FACE[r * FACE_COLS + c];
            let (light, much) = (f64::from(b >> 4) / 15.0, f64::from(b & 15) / 15.0);
            if much < 0.05 {
                continue;
            }
            let x = f.x + c as f64 * pw;
            let g = grain(r, c);
            let since = age - Face::at((x - sx).hypot(y - sy));
            let mut e = smooth((since - g * 0.4) / 0.65);
            if e <= 0.0 {
                continue;
            }
            let away = if sinking > 0.0 {
                let mid = ((c as f64 / FACE_COLS as f64 - 0.5).hypot(r as f64 / FACE_ROWS as f64 - 0.5) * 1.4).min(1.0);
                smooth((sinking - g * 0.35 - (1.0 - mid) * 0.3) / 0.6)
            } else { 0.0 };
            e *= 1.0 - away;
            // the water is stirred by every strike whose front has come by, and calms down
            let mut stir = 0.55 + 9.0 * away;
            let mut crest = 0.0f64;
            for (i, &(px, py, t)) in f.strikes.iter().enumerate() {
                let s = now - t - Face::at((x - px).hypot(y - py));
                if s > 0.0 {
                    stir += if i == 0 { 11.0 } else { 6.0 } * (-2.1 * s).exp();
                    crest = crest.max(1.0 - s / 0.22);
                }
            }
            // bands of light wander over him, as on the ground of a pool
            let glint = 1.0 + 0.13 * ((r as f64 * 0.13 + c as f64 * 0.09 - now * 2.6).sin() * (c as f64 * 0.074 - r as f64 * 0.057 + now * 1.7).sin());
            let shade = if dark { 0.07 + 0.93 * light } else { ((1.0 - light) * 1.3 - 0.26).clamp(0.0, 1.0).powf(1.25) };
            let v = (shade * glint + 0.55 * crest.max(0.0) * much).min(1.0) * much * e;
            if v < 0.045 {
                continue;
            }
            let mut i = ((v * 0.9 + g * 0.14) * gids.len() as f64) as usize;
            // it is still being found out, and now and then a character changes its mind
            if e < 0.85 || crest > 0.0 {
                i += (now * 24.0 + g * 40.0) as usize % 7;
            } else if ((now * 0.8 + g * 9.0).fract()) < 0.06 {
                i += 3;
            }
            let level = ((v * FACE_LEVELS as f64) as usize).min(FACE_LEVELS - 1) + if crest > 0.35 { FACE_LEVELS } else { 0 };
            steps[level].push(cairo::Glyph::new(gids[i.min(gids.len() - 1)], x + along * stir, y + bend * stir * 0.55));
        }
    }
    cr.set_font_size(ph * 1.22);
    let mix = |a: (f64, f64, f64), b: (f64, f64, f64), t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t);
    for (i, glyphs) in steps.iter().enumerate().filter(|s| !s.1.is_empty()) {
        let t = (i % FACE_LEVELS) as f64 / (FACE_LEVELS - 1) as f64;
        let (r, g, b) = match (i >= FACE_LEVELS, dark) {
            (true, _) => mix(accent, ink, 0.15),
            (_, true) => if t < 0.5 { mix(mix(faint, accent, 0.35), accent, t * 2.0) } else { mix(accent, ink, t * 2.0 - 1.0) },
            _ => mix(mix(faint, accent, 0.3), ink, t),
        };
        cr.set_source_rgba(r, g, b, (0.22 + 0.85 * t).min(1.0));
        let _ = cr.show_glyphs(glyphs);
    }
}

/// The field: a drawing area, and what makes it move.
#[derive(Clone)]
pub struct GlyphField {
    pub area: gtk::DrawingArea,
    f: Rc<RefCell<Field>>,
    words: Rc<RefCell<Vec<glib::WeakRef<gtk::Label>>>>,
    /// Where no face may be, and what makes room for one.
    stage: Rc<RefCell<(Vec<glib::WeakRef<gtk::Widget>>, Option<glib::WeakRef<gtk::Widget>>)>>,
}

/// Where a widget is in another: left, top, width, height.
fn box_in(w: &gtk::Widget, area: &impl IsA<gtk::Widget>) -> Option<(f64, f64, f64, f64)> {
    let b = w.is_mapped().then(|| w.compute_bounds(area)).flatten()?;
    Some((f64::from(b.x()), f64::from(b.y()), f64::from(b.width()), f64::from(b.height())))
}

impl GlyphField {
    pub fn new() -> GlyphField {
        let area = gtk::DrawingArea::builder().hexpand(true).vexpand(true).can_target(false).build();
        let f = Rc::new(RefCell::new(Field::new()));
        let f2 = f.clone();
        let words: Rc<RefCell<Vec<glib::WeakRef<gtk::Label>>>> = Rc::default();
        let of = words.clone();
        area.set_draw_func(move |area, cr, w, h| {
            let Ok(mut fl) = f2.try_borrow_mut() else { return };
            if fl.ripples.is_empty() && fl.pointer.is_none() && fl.faces.is_empty() {
                return; // invisible at rest
            }
            fl.ensure(w, h);
            fl.clear = of.borrow().iter().filter_map(|l| {
                let l = l.upgrade().filter(|l| l.is_mapped())?;
                // (in the middle of its line: where it begins there is part of the text's own box)
                let ((x, y), (_, at)) = (l.layout_offsets(), l.layout().pixel_extents());
                let p = l.compute_point(area, &gtk::graphene::Point::new((x + at.x()) as f32, (y + at.y()) as f32))?;
                Some((f64::from(p.x()), f64::from(p.y()), f64::from(at.width()), f64::from(at.height())))
            }).collect();
            let t = Instant::now();
            fl.paint(cr);
            // keep the frame inside budget on slower machines: when frames run long, the wake thins out
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            fl.frame_ms = 0.7 * fl.frame_ms + 0.3 * ms;
            if fl.frame_ms > 11.0 && fl.thin < 3 {
                fl.thin += 1;
                fl.frame_ms = 8.0;
            } else if fl.frame_ms < 5.0 && fl.thin > 0 {
                fl.thin -= 1;
            }
        });
        GlyphField { area, f, words, stage: Rc::default() }
    }

    /// A face comes up on none of `taken`; `gives` makes room where it is in its way.
    pub fn stage(&self, taken: &[gtk::Widget], gives: &impl IsA<gtk::Widget>) {
        *self.stage.borrow_mut() = (taken.iter().map(|w| w.downgrade()).collect(), Some(gives.clone().upcast::<gtk::Widget>().downgrade()));
    }

    /// Nothing moves behind these: they are there to be read.
    pub fn keep_clear_of(&self, words: &[gtk::Label]) {
        *self.words.borrow_mut() = words.iter().map(|l| l.downgrade()).collect();
    }

    fn run(&self) {
        let mut fl = self.f.borrow_mut();
        if !fl.ticking {
            fl.ticking = true;
            let (f, stage) = (self.f.clone(), self.stage.clone());
            self.area.add_tick_callback(move |w, _| {
                let t = now();
                let mut fl = f.borrow_mut();
                fl.ripples.retain(|r| t - r.2 < LIFE);
                // where he sinks, the water closes over him
                let closes: Vec<(f64, f64)> = fl.faces.iter_mut().filter(|f| !f.sank && t > f.until + 0.25)
                    .map(|f| { f.sank = true; (f.x + f.w() / 2.0, f.y + f.h * 0.52) }).collect();
                for (x, y) in closes {
                    fl.strikes += 1;
                    let seed = fl.strikes * 7919 % 100_003;
                    fl.ripples.push((x, y, t, seed));
                }
                if !fl.faces.is_empty() {
                    let room = fl.faces.iter().filter(|f| f.hides).map(|f| f.there(t)).fold(0.0, f64::max);
                    fl.faces.retain(|f| t < f.until + SINKS);
                    let left = if fl.faces.is_empty() { 1.0 } else { 1.0 - room };
                    if let Some(g) = stage.borrow().1.as_ref().and_then(|g| g.upgrade()) {
                        g.set_opacity(left);
                    }
                }
                if fl.pointer.is_some() && fl.lens_strength(t) <= 0.0 {
                    fl.pointer = None;
                }
                w.queue_draw();
                if fl.ripples.is_empty() && fl.pointer.is_none() && fl.faces.is_empty() {
                    fl.ticking = false;
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            });
        }
        drop(fl);
        self.area.queue_draw();
    }

    /// A strike at (x, y) where nothing else is: the ripple, and him.
    pub fn summon(&self, x: f64, y: f64) {
        self.poke(x, y);
        if !animations_on() || !self.area.is_mapped() {
            return;
        }
        let (taken, gives) = {
            let s = self.stage.borrow();
            let taken: Vec<_> = s.0.iter().filter_map(|w| w.upgrade()).filter_map(|w| box_in(&w, &self.area)).collect();
            // (what makes room is as large as its contents)
            let gives: Vec<_> = s.1.iter().filter_map(|w| w.upgrade()).filter_map(|w| box_in(&w, &self.area)).collect();
            (taken, gives)
        };
        let Some((fx, fy, h)) = place(f64::from(self.area.width()), f64::from(self.area.height()), (x, y), &taken) else { return };
        let t = now();
        let mut fl = self.f.borrow_mut();
        // he is there already: the water moves, and he stays a little longer
        if let Some(f) = fl.faces.iter_mut().find(|f| t < f.until && (f.x - fx).hypot(f.y - fy) < f.h * 0.3) {
            f.strikes.push((x, y, t));
            if f.strikes.len() > 5 {
                f.strikes.remove(1);
            }
            f.until = f.until.max(t + STAYS * 0.8);
            return;
        }
        for f in &mut fl.faces {
            f.until = f.until.min(t);
            f.sank = true;
        }
        let w = h * FACE_WIDE;
        let hides = gives.iter().any(|g| fx < g.0 + g.2 && fx + w > g.0 && fy < g.1 + g.3 && fy + h > g.1);
        let last = [(fx, fy), (fx + w, fy), (fx, fy + h), (fx + w, fy + h)].iter().map(|c| Face::at((c.0 - x).hypot(c.1 - y))).fold(0.0, f64::max);
        fl.faces.push(Face { x: fx, y: fy, h, strikes: vec![(x, y, t)], until: t + last + 0.6 + STAYS, hides, sank: false });
    }

    /// A strike at (x, y).
    pub fn poke(&self, x: f64, y: f64) {
        if !animations_on() || !self.area.is_mapped() {
            return;
        }
        {
            let mut fl = self.f.borrow_mut();
            fl.strikes += 1;
            let seed = (fl.strikes * 7919 + (x as u64) * 31 + y as u64) % 100_003;
            fl.ripples.push((x, y, now(), seed));
            let n = fl.ripples.len();
            if n > MAX_WAVES {
                fl.ripples.drain(..n - MAX_WAVES);
            }
        }
        self.run();
    }

    /// The pointer moved (None: it left).
    pub fn hover(&self, at: Option<(f64, f64)>) {
        if !animations_on() {
            return;
        }
        {
            let t = now();
            let mut fl = self.f.borrow_mut();
            match at {
                None => {
                    if let Some(p) = fl.pointer {
                        fl.pointer = Some((p.0, p.1, t - 0.35)); // fade out
                    }
                }
                Some((x, y)) => {
                    if fl.pointer.is_none_or(|p| t - p.2 > LENS_FADE) {
                        fl.lens_since = t;
                    }
                    fl.pointer = Some((x, y, t));
                }
            }
        }
        self.run();
    }

    fn taken(&self, w: &gtk::Widget) -> bool {
        self.stage.borrow().0.iter().any(|t| t.upgrade().as_ref() == Some(w))
    }

    /// Strike on clicks and follow the pointer anywhere over `widget`,
    /// without taking either from the buttons on top.
    pub fn listen(&self, widget: &impl IsA<gtk::Widget>) {
        let click = gtk::GestureClick::new();
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let me = self.clone();
        click.connect_pressed(move |g, _, x, y| {
            // (what is pressed there may be something: a button, the box you type in)
            let on = g.widget();
            let mut at = on.as_ref().and_then(|w| w.pick(x, y, gtk::PickFlags::DEFAULT));
            while let Some(w) = at.filter(|w| Some(w) != on.as_ref()) {
                if w.is::<gtk::Button>() || w.is::<gtk::MenuButton>() || w.is::<gtk::TextView>() || w.is::<gtk::Text>() || w.is::<gtk::Switch>() || me.taken(&w) {
                    return me.poke(x, y);
                }
                at = w.parent();
            }
            me.summon(x, y);
        });
        widget.add_controller(click);
        let motion = gtk::EventControllerMotion::new();
        motion.set_propagation_phase(gtk::PropagationPhase::Capture);
        let me = self.clone();
        motion.connect_motion(move |_, x, y| me.hover(Some((x, y))));
        let me = self.clone();
        motion.connect_leave(move |_| me.hover(None));
        widget.add_controller(motion);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_words_are_nothing_moves() {
        let words = [(100.0, 50.0, 200.0, 20.0)];
        assert_eq!((room(&words, 150.0, 60.0), room(&words, 100.0, 48.0), room(&words, 150.0, 200.0), room(&[], 1.0, 1.0)), (0.0, 0.0, 1.0, 1.0));
        let near = room(&words, 150.0, 85.0);
        assert!(near > 0.1 && near < 0.9, "{near}");
    }

    #[test]
    fn a_strike_lights_a_ring_that_moves_out_and_fades() {
        let mut f = Field::new();
        f.ensure(800, 600);
        f.ripples.push((400.0, 300.0, 0.0, 42));
        let early = f.lit(0.2);
        let later = f.lit(1.0);
        assert!(!early.is_empty() && !later.is_empty());
        let mean = |h: &HashMap<usize, Lit>| {
            h.keys().map(|k| {
                let g = f.rows[k >> 12][k & 4095].unwrap();
                (g.x - 400.0).hypot(g.y - 300.0)
            }).sum::<f64>() / h.len() as f64
        };
        assert!(mean(&later) > mean(&early) * 2.0, "the front travels outward");
        assert!(f.lit(LIFE + 0.1).is_empty(), "and is gone once its life is over");
    }

    #[test]
    fn he_comes_up_where_there_is_room() {
        assert_eq!(FACE.len(), FACE_COLS * FACE_ROWS);
        let comp = (40.0, 430.0, 760.0, 100.0);
        let clear = |(x, y, h): (f64, f64, f64)| {
            let w = h * FACE_WIDE;
            assert!(x >= 0.0 && y >= 0.0 && x + w <= 860.0 && y + h <= 760.0, "{x} {y} {h}");
            assert!(y + h <= comp.1 || y >= comp.1 + comp.3 || x + w <= comp.0 || x >= comp.0 + comp.2, "{x} {y} {h}");
            h
        };
        for at in [(100.0, 100.0), (430.0, 300.0), (850.0, 755.0), (3.0, 3.0), (430.0, 480.0)] {
            assert!(clear(place(860.0, 760.0, at, &[comp]).unwrap()) > 380.0);
        }
        // in a wide window he is where you pressed
        let (x, y, h) = place(1700.0, 1000.0, (1500.0, 500.0), &[(470.0, 560.0, 760.0, 100.0)]).unwrap();
        assert!((x + h * FACE_WIDE / 2.0 - 1500.0).abs() < 30.0 && (y + h / 2.0 - 500.0).abs() < 30.0, "{x} {y} {h}");
        assert!(place(300.0, 260.0, (10.0, 10.0), &[(0.0, 100.0, 300.0, 100.0)]).is_none(), "no room at all");
    }

    #[test]
    #[ignore = "says how long a frame takes"]
    fn frames() {
        let mut f = Field::new();
        f.ensure(1700, 1000);
        let s = cairo::ImageSurface::create(cairo::Format::ARgb32, 1700, 1000).unwrap();
        let cr = cairo::Context::new(&s).unwrap();
        for (name, waves, faces) in [("a wave", 1, 0), ("four waves", 4, 0), ("him", 0, 1), ("all", 4, 1)] {
            let mut most: f64 = 0.0;
            for age in [0.4, 0.9, 1.4] {
                let t = now();
                f.ripples = (0..waves).map(|i| (300.0 + 300.0 * i as f64, 400.0, t - age, 42 + i as u64)).collect();
                f.faces = (0..faces).map(|_| Face { x: 600.0, y: 300.0, h: 500.0, strikes: vec![(800.0, 500.0, t - age)], until: t + 3.0, hides: false, sank: false }).collect();
                let t0 = Instant::now();
                f.paint(&cr);
                most = most.max(t0.elapsed().as_secs_f64() * 1000.0);
            }
            println!("{name}: {most:.1} ms");
        }
    }

    #[test]
    fn at_the_edge_a_wave_comes_back() {
        let mut f = Field::new();
        f.ensure(800, 600);
        f.ripples.push((80.0, 300.0, 0.0, 42));
        let row = |f: &mut Field, t: f64| f.lit(t).iter().filter(|(k, _)| { let g = f.rows[**k >> 12][**k & 4095].unwrap(); g.x < 60.0 && (g.y - 300.0).abs() < 60.0 }).count();
        f.span = (0.0, 0.0);
        let without = row(&mut f, 0.42);
        f.span = (800.0, 600.0);
        assert!(row(&mut f, 0.42) > without, "{without}");
    }

    #[test]
    fn the_lens_follows_the_pointer_and_settles() {
        let mut f = Field::new();
        f.ensure(800, 600);
        f.pointer = Some((100.0, 100.0, 1.0));
        f.lens_since = 0.5;
        let h = f.lit(1.1);
        assert!(!h.is_empty());
        assert!(h.keys().all(|k| {
            let g = f.rows[k >> 12][k & 4095].unwrap();
            (g.x - 100.0).hypot(g.y - 100.0) < LENS_R * 1.4
        }));
        assert!(f.lit(1.0 + 0.35 + LENS_FADE + 0.1).is_empty(), "still pointer: it settles");
    }

    #[test]
    fn fronts_are_lobed_not_circles() {
        let s = Field::front(7, 0.0);
        let (lo, hi) = (s.iter().cloned().fold(9.0, f64::min), s.iter().cloned().fold(0.0, f64::max));
        assert!(hi - lo > 0.1 && lo > 0.6 && hi < 1.4, "{lo} {hi}");
        assert_ne!(Field::front(7, 0.0), Field::front(8, 0.0));
    }
}
