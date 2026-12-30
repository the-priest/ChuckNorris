//! Playing: what is to be done, done at the speed of a hand, and after each thing a look at what came of it. A key that
//! changes nothing is as good to know as one that ends the program.

use super::keys::{self, Key};
use super::{Desk, View};
use crate::screen::{secs, Act, Dots, Is, On, Shot, Until};
use std::time::{Duration, Instant};

/// How much of a picture is different, and where that is (in its own dots).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Change {
    pub share: f64,
    pub at: (u32, u32, u32, u32),
}

/// One thing done.
#[derive(Clone, Debug)]
pub struct Did {
    pub act: String,
    /// When it began, since the start of all of it, in milliseconds.
    pub at: u64,
    /// How long it took, the look afterwards included.
    pub took: u64,
    /// What changed on the screen after it (None: not looked, or nothing to be seen).
    pub change: Option<Change>,
    pub note: String,
}

#[derive(Default)]
pub struct Played {
    pub did: Vec<Did>,
    /// The pictures of a `watch`, side by side, and how they are laid out.
    pub strip: Option<(Dots, String)>,
    /// It stopped before the end: why.
    pub stopped: Option<String>,
    /// So much of it moves by itself, with nobody doing anything.
    pub moves: f64,
}

/// What is around it while it plays.
pub struct Around<'a> {
    /// The picture the points are on.
    pub seen: &'a Shot,
    pub view: &'a View,
    /// Is the program still there?
    pub alive: &'a dyn Fn() -> bool,
    /// Has it printed this since the start of it?
    pub says: &'a dyn Fn(&str) -> bool,
    pub stop: &'a dyn Fn() -> bool,
    /// Reads what is written on a picture (which stands for `seen`'s scale).
    pub read: &'a dyn Fn(&Dots) -> String,
    /// How many pictures the program has drawn since then (None: nobody tells).
    pub drawn: &'a dyn Fn(Instant) -> Option<usize>,
    /// The user's own desktop: a click only goes where there still is what was seen there. (A game moves all the time.)
    pub sure: bool,
}

/// Is there still at that point what the picture shows there? Something may have come over it since, or moved away. (A button
/// that lights up under the mouse is still that button.)
pub fn still_there(was: &Dots, now: &Dots, (x, y): (f64, f64)) -> bool {
    if (was.w, was.h) != (now.w, now.h) { return true }
    let (half_w, half_h) = (34i64, 15i64);
    let (x, y) = (x as i64, y as i64);
    let light = |d: &Dots, x: i64, y: i64| { let i = (y as usize * d.w as usize + x as usize) * 3; f64::from(d.rgb[i]) * 0.3 + f64::from(d.rgb[i + 1]) * 0.6 + f64::from(d.rgb[i + 2]) * 0.1 };
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for v in (y - half_h).max(0)..(y + half_h).min(i64::from(was.h)) {
        for u in (x - half_w).max(0)..(x + half_w).min(i64::from(was.w)) {
            a.push(light(was, u, v));
            b.push(light(now, u, v));
        }
    }
    if a.len() < 40 { return true }
    let n = a.len() as f64;
    let off = a.iter().zip(&b).filter(|(p, q)| (*p - *q).abs() > 28.0).count() as f64 / n;
    if off < 0.3 { return true }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / n;
    let (ma, mb) = (mean(&a), mean(&b));
    let (sa, sb) = (a.iter().map(|p| (p - ma).powi(2)).sum::<f64>(), b.iter().map(|p| (p - mb).powi(2)).sum::<f64>());
    let both = a.iter().zip(&b).map(|(p, q)| (p - ma) * (q - mb)).sum::<f64>();
    // (the same shapes in another light: a highlight, a colour turned round. Plain areas: how far apart they are)
    if sa / n > 30.0 && sb / n > 30.0 { both.abs() / (sa * sb).sqrt() > 0.55 } else { (ma - mb).abs() < 45.0 }
}

/// Two pictures of the same place.
pub fn compare(a: &Dots, b: &Dots) -> Change {
    if (a.w, a.h) != (b.w, b.h) {
        return Change { share: 1.0, at: (0, 0, b.w, b.h) };
    }
    let (mut n, mut x0, mut y0, mut x1, mut y1) = (0u64, u32::MAX, u32::MAX, 0, 0);
    let row = a.w as usize * 3;
    for (y, (p, q)) in a.rgb.chunks_exact(row).zip(b.rgb.chunks_exact(row)).enumerate() {
        if p == q {
            continue;
        }
        for (x, (c, d)) in p.chunks_exact(3).zip(q.chunks_exact(3)).enumerate() {
            if c.iter().zip(d).any(|(c, d)| c.abs_diff(*d) > 18) {
                n += 1;
                (x0, y0, x1, y1) = (x0.min(x as u32), y0.min(y as u32), x1.max(x as u32 + 1), y1.max(y as u32 + 1));
            }
        }
    }
    if n == 0 { Change::default() } else { Change { share: n as f64 / (f64::from(a.w) * f64::from(a.h)), at: (x0, y0, x1, y1) } }
}

/// One colour all over? -> which.
pub fn blank(d: &Dots) -> Option<[u8; 3]> {
    let first: [u8; 3] = d.rgb.get(..3)?.try_into().ok()?;
    let other = d.rgb.chunks_exact(3).filter(|p| p.iter().zip(&first).any(|(a, b)| a.abs_diff(*b) > 10)).count();
    (other * 2000 < d.rgb.len() / 3).then_some(first)
}

/// So long a key or a button is down when it is pressed: more than a picture of a slow game.
const TAP: Duration = Duration::from_millis(55);

struct Hand<'a> {
    desk: &'a mut Desk,
    down: Vec<Key>,
    buttons: Vec<u8>,
    at: Option<(f64, f64)>,
    drawn: &'a dyn Fn(Instant) -> Option<usize>,
}

impl Hand<'_> {
    /// To there, as a hand moves a mouse: quickly, and through what lies between.
    fn go(&mut self, x: f64, y: f64) -> Result<(), String> {
        let from = self.at.or_else(|| self.desk.pointer().map(|p| (f64::from(p.0), f64::from(p.1))));
        if let Some((a, b)) = from {
            let far = ((x - a).powi(2) + (y - b).powi(2)).sqrt();
            let steps = (far / 45.0).clamp(1.0, 14.0) as u32;
            for i in 1..steps {
                let t = f64::from(i) / f64::from(steps);
                let t = t * t * (3.0 - 2.0 * t);
                self.desk.point(a + (x - a) * t, b + (y - b) * t)?;
                std::thread::sleep(Duration::from_millis(6));
            }
        }
        self.desk.point(x, y)?;
        self.at = Some((x, y));
        std::thread::sleep(Duration::from_millis(25));
        Ok(())
    }
    fn button(&mut self, n: u8, down: bool) -> Result<(), String> {
        self.buttons.retain(|b| *b != n);
        if down { self.buttons.push(n) }
        self.desk.button(n, down)
    }
    fn key(&mut self, k: &Key, down: bool) -> Result<(), String> {
        self.down.retain(|d| d != k);
        if down { self.down.push(*k) }
        self.desk.key(k, down)
    }
    /// Down for as long as a finger is, and until the program has drawn so many pictures with it: many games look once for
    /// each picture what is pressed, and one that is slow just now would miss it. (One that draws nothing by itself isn't waited for.)
    fn seen(&self, pictures: usize) {
        let t = Instant::now();
        std::thread::sleep(if pictures > 1 { TAP } else { Duration::from_millis(15) });
        let lively = (self.drawn)(t.checked_sub(Duration::from_secs(3)).unwrap_or(t)).is_some_and(|n| n >= 3);
        while lively && t.elapsed() < Duration::from_millis(1500) && (self.drawn)(t).is_some_and(|n| n < pictures) {
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    fn click(&mut self, n: u8, times: u32) -> Result<(), String> {
        for i in 0..times {
            if i > 0 { std::thread::sleep(Duration::from_millis(70)) }
            self.button(n, true)?;
            self.seen(2);
            self.button(n, false)?;
        }
        Ok(())
    }
    fn tap(&mut self, combo: &str) -> Result<(), String> {
        let ks = keys::combo(combo)?;
        for k in &ks {
            self.key(k, true)?;
            std::thread::sleep(Duration::from_millis(8));
        }
        self.seen(2);
        for k in ks.iter().rev() { self.key(k, false)? }
        self.seen(1);
        Ok(())
    }
}

/// Nothing stays pressed, whatever happened.
impl Drop for Hand<'_> {
    fn drop(&mut self) {
        for k in std::mem::take(&mut self.down).iter().rev() { let _ = self.desk.key(k, false); }
        for b in std::mem::take(&mut self.buttons) { let _ = self.desk.button(b, false); }
    }
}

/// `up up down`, `space x5`, `ctrl+s`: one after the other.
fn taps(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in s.split_whitespace() {
        match w.strip_prefix(['x', '×']).and_then(|n| n.parse::<usize>().ok()) {
            Some(n) if !out.is_empty() => { let last = out[out.len() - 1].clone(); out.extend(std::iter::repeat_n(last, n.clamp(1, 100) - 1)) }
            _ => out.push(w.into()),
        }
    }
    out
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n.max(1)
    }
}

/// Do all of it. `aim`: the window it is for, on a desktop with others on it.
pub fn play(desk: &mut Desk, acts: &[Act], a: &Around) -> Played {
    let t0 = Instant::now();
    let mut out = Played::default();
    let aim = a.view.window.as_ref().map(|w| w.id.clone());
    let mut view = a.view.clone();
    let works = |acts: &[Act]| acts.iter().any(|x| !matches!(x, Act::Wait(_) | Act::Watch(..) | Act::Until(..) | Act::Zoom(..)));
    if works(acts) {
        if let Some(w) = &a.view.window {
            match desk.ready(w) {
                // (it may have been moved since the picture)
                Ok(now) => { view.x += f64::from(now.x - w.x); view.y += f64::from(now.y - w.y); view.window = Some(now) }
                Err(e) => { out.stopped = Some(e); return out }
            }
        } else {
            desk.tend();
        }
    }
    let sees = desk.sees();
    let look = |desk: &mut Desk| if sees { desk.look(aim.as_deref()).ok().map(|x| x.0) } else { None };
    let mut last = look(desk);
    // (does it move by itself?)
    if let (Some(l), true) = (&last, acts.len() < 40) {
        std::thread::sleep(Duration::from_millis(70));
        if let Some(n) = look(desk) {
            out.moves = compare(l, &n).share;
            last = Some(n);
        }
    }
    let pictured = if a.sure && sees { Dots::open(&a.seen.path).ok() } else { None };
    let k = a.seen.scale * view.k;
    let at = |x: f64, y: f64| (view.x + x * k, view.y + y * k);
    let mut hand = Hand { desk, down: vec![], buttons: vec![], at: None, drawn: a.drawn };
    for (nth, act) in acts.iter().enumerate() {
        // (reflexes work together: the first of them does it for all)
        if matches!(act, Act::When { .. }) && nth > 0 && matches!(acts[nth - 1], Act::When { .. }) {
            continue;
        }
        if (a.stop)() {
            out.stopped = Some("stopped".into());
            break;
        }
        if let Some((was, p)) = pictured.as_ref().zip(match act { Act::Click(x, y) | Act::Double(x, y) | Act::Right(x, y) | Act::Drag(x, y, ..) => Some((*x, *y)), _ => None }) {
            // (whose it is comes first: two dark windows look the same where nothing is written)
            let to = at(p.0, p.1);
            let was_in = view.window.as_ref().or_else(|| super::whose(&view.there, to));
            if let (Some(w), Ok(all)) = (was_in, hand.desk.windows()) {
                match super::whose(&all, to) {
                    Some(n) if n.id != w.id => {
                        out.stopped = Some(format!("“{}” lies at {:.0},{:.0} now, and not “{}” as in the picture you go by, so nothing was clicked or typed. Look again", n.title, p.0, p.1, w.title));
                        break;
                    }
                    None => {
                        out.stopped = Some(format!("“{}” isn't at {:.0},{:.0} any more, so nothing was clicked or typed. Look again", w.title, p.0, p.1));
                        break;
                    }
                    _ => {}
                }
            }
            let now = look(hand.desk).map(|n| if n.w == was.w { n } else { n.sized(f64::from(was.w) / f64::from(n.w)) });
            if now.as_ref().is_some_and(|n| !still_there(was, n, p)) {
                out.stopped = Some(format!("at {:.0},{:.0} there is something else now than in the picture you go by (it moved, or something came over it), so nothing was clicked. Look again", p.0, p.1));
                break;
            }
        }
        let began = Instant::now();
        let mut note = String::new();
        let mut looks = true;
        let done: Result<(), String> = (|| {
            match act {
                Act::Click(x, y) => { let p = at(*x, *y); hand.go(p.0, p.1)?; hand.click(1, 1) }
                Act::Double(x, y) => { let p = at(*x, *y); hand.go(p.0, p.1)?; hand.click(1, 2) }
                Act::Right(x, y) => { let p = at(*x, *y); hand.go(p.0, p.1)?; hand.click(3, 1) }
                Act::Middle(x, y) => { let p = at(*x, *y); hand.go(p.0, p.1)?; hand.click(2, 1) }
                Act::Move(x, y) => { let p = at(*x, *y); hand.go(p.0, p.1) }
                Act::On(how, words) => {
                    let (x, y) = crate::screen::find(words, a.seen)?;
                    let p = at(x, y);
                    hand.go(p.0, p.1)?;
                    match how { On::Click => hand.click(1, 1), On::Double => hand.click(1, 2), On::Right => hand.click(3, 1), On::Move => Ok(()) }
                }
                Act::Drag(x0, y0, x1, y1) => {
                    let (p, q) = (at(*x0, *y0), at(*x1, *y1));
                    hand.go(p.0, p.1)?;
                    hand.button(1, true)?;
                    std::thread::sleep(Duration::from_millis(60));
                    for i in 1..=18 {
                        let t = f64::from(i) / 18.0;
                        hand.desk.point(p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)?;
                        std::thread::sleep(Duration::from_millis(14));
                    }
                    hand.at = Some(q);
                    std::thread::sleep(Duration::from_millis(60));
                    hand.button(1, false)
                }
                Act::HoldClick(x, y, ms) => { let p = at(*x, *y); hand.go(p.0, p.1)?; hand.button(1, true)?; rest(*ms, a); hand.button(1, false) }
                Act::Look(dx, dy, ms) => {
                    let steps = (ms / 12).clamp(1, 1200) as i32;
                    let (mut had, t) = ((0.0, 0.0), Instant::now());
                    for i in 1..=steps {
                        let f = f64::from(i) / f64::from(steps);
                        let to = ((dx * f).round(), (dy * f).round());
                        if to != had { hand.desk.nudge(to.0 - had.0, to.1 - had.1)? }
                        had = to;
                        std::thread::sleep((Duration::from_millis(*ms) * i as u32 / steps as u32).saturating_sub(t.elapsed()));
                    }
                    hand.at = None;
                    Ok(())
                }
                Act::Scroll(n) => { for _ in 0..n.unsigned_abs() { hand.desk.wheel(false, *n < 0)?; std::thread::sleep(Duration::from_millis(28)) } Ok(()) }
                Act::Type(t) => hand.desk.text(t, Duration::from_millis(16)),
                Act::Press(s) => { for t in taps(s) { hand.tap(&t)? } Ok(()) }
                Act::Hold(names, ms) => {
                    let mut ks = Vec::new();
                    for n in names { ks.extend(keys::combo(n)?) }
                    for k in &ks { hand.key(k, true)? }
                    rest(*ms, a);
                    for k in ks.iter().rev() { hand.key(k, false)? }
                    Ok(())
                }
                Act::Down(s) => { for k in keys::combo(s)? { hand.key(&k, true)? } Ok(()) }
                Act::Up(s) => { for k in keys::combo(s)? { hand.key(&k, false)? } Ok(()) }
                Act::ButtonDown(n) => hand.button(*n, true),
                Act::ButtonUp(n) => hand.button(*n, false),
                Act::Wait(ms) => { looks = false; rest(*ms, a); Ok(()) }
                Act::Zoom(..) => { looks = false; Ok(()) }
                Act::Until(what, ms) => {
                    looks = false;
                    let (t, first) = (Instant::now(), look(hand.desk));
                    let (mut before, mut calm) = (first.clone(), Instant::now());
                    loop {
                        let yes = match what {
                            Until::Says(s) => (a.says)(s),
                            _ => {
                                let now = look(hand.desk);
                                let r = match (what, &now, &first, &before) {
                                    (Until::Change, Some(n), Some(f), _) => compare(f, n).share > 0.002,
                                    (Until::Still, Some(n), _, Some(b)) => { if compare(b, n).share > 0.0005 { calm = Instant::now() } calm.elapsed() > Duration::from_millis(350) }
                                    (Until::Words(w), Some(n), ..) => has((a.read)(n), w),
                                    (Until::Gone(w), Some(n), ..) => !has((a.read)(n), w),
                                    _ => return Err("this desktop's pictures come through another program: use `wait`".into()),
                                };
                                before = now;
                                r
                            }
                        };
                        if yes { note = format!("came after {}", secs(t.elapsed().as_millis() as u64)); return Ok(()) }
                        if t.elapsed() > Duration::from_millis(*ms) { note = format!("DIDN'T come within {}", secs(*ms)); return Ok(()) }
                        if !(a.alive)() || (a.stop)() { return Ok(()) }
                        std::thread::sleep(Duration::from_millis(if matches!(what, Until::Words(_) | Until::Gone(_)) { 120 } else { 30 }));
                    }
                }
                Act::Watch(ms, n) => {
                    looks = false;
                    let (t, mut all, mut moved, mut most) = (Instant::now(), Vec::new(), 0usize, 0.0f64);
                    for i in 0..*n {
                        std::thread::sleep(Duration::from_millis(ms * u64::from(i) / u64::from(n - 1)).saturating_sub(t.elapsed()));
                        if let Some(d) = look(hand.desk) {
                            if let Some(b) = all.last() { let c = compare(b, &d).share; most = most.max(c); moved += usize::from(c > 0.0003) }
                            all.push(d);
                        }
                        if !(a.alive)() || (a.stop)() { break }
                    }
                    if all.len() < 2 { return Err("nothing could be watched".into()) }
                    note = if moved == 0 { "nothing on it moved in all that time".into() } else { format!("it was different in {moved} of {} pictures, by up to {:.1}%", all.len() - 1, most * 100.0) };
                    let (sheet, cols) = sheet(&all);
                    out.strip = Some((sheet, format!("{} pictures, one every {}, in rows of {cols}, from the top left", all.len(), secs(ms / u64::from(n - 1)))));
                    Ok(())
                }
                Act::When { .. } => {
                    looks = false;
                    struct Rule<'r> { at: (f64, f64), is: Is, act: &'r Act, ms: u64, was: Option<[u8; 3]>, on: bool, last: Option<Instant>, n: usize, saw: Vec<([u8; 3], u32)> }
                    let mut rules: Vec<Rule> = acts[nth..].iter().map_while(|x| if let Act::When { x, y, is, act, ms } = x { Some(Rule { at: at(*x, *y), is: *is, act, ms: *ms, was: None, on: false, last: None, n: 0, saw: vec![] }) } else { None }).collect();
                    let (t, mut looked, mut slowest) = (Instant::now(), 0u32, Duration::ZERO);
                    let most = Duration::from_millis(rules.iter().map(|r| r.ms).max().unwrap_or(0));
                    while t.elapsed() < most && (a.alive)() && !(a.stop)() {
                        let began = Instant::now();
                        // (only the spots that matter: hundreds of looks a second)
                        let now = hand.desk.spots(&rules.iter().map(|r| r.at).collect::<Vec<_>>())?;
                        looked += 1;
                        for (r, c) in rules.iter_mut().zip(now) {
                            if t.elapsed() > Duration::from_millis(r.ms) { continue }
                            let light = c.iter().map(|v| u32::from(*v)).sum::<u32>() / 3;
                            let near = |x: [u8; 3], y: [u8; 3], by: u8| x.iter().zip(&y).all(|(p, q)| p.abs_diff(*q) <= by);
                            let is = match r.is { Is::Dark => light < 90, Is::Bright => light > 165, Is::Colour(w) => near(c, w, 40), Is::Not(w) => !near(c, w, 40), Is::Changes => r.was.is_some_and(|w| !near(c, w, 24)) };
                            r.was = Some(c);
                            match r.saw.iter().position(|s| near(c, s.0, 24)) { Some(i) => r.saw[i].1 += 1, None if r.saw.len() < 40 => r.saw.push((c, 1)), None => {} }
                            // (once when it becomes so, and again while it stays so)
                            if is && (!r.on && r.last.is_none_or(|l| l.elapsed() > Duration::from_millis(40)) || r.last.is_none_or(|l| l.elapsed() > Duration::from_millis(250))) {
                                slowest = slowest.max(began.elapsed());
                                r.n += 1;
                                r.last = Some(Instant::now());
                                match r.act {
                                    Act::Press(k) => for k in taps(k) { hand.tap(&k)? },
                                    Act::Hold(names, ms) => { let mut ks = Vec::new(); for n in names { ks.extend(keys::combo(n)?) } for k in &ks { hand.key(k, true)? } rest(*ms, a); for k in ks.iter().rev() { hand.key(k, false)? } }
                                    Act::Click(x, y) | Act::Right(x, y) | Act::HoldClick(x, y, _) => { let p = at(*x, *y); hand.desk.point(p.0, p.1)?; hand.at = Some(p); std::thread::sleep(Duration::from_millis(8)); let b = if matches!(r.act, Act::Right(..)) { 3 } else { 1 }; hand.button(b, true)?; rest(if let Act::HoldClick(_, _, ms) = r.act { *ms } else { 40 }, a); hand.button(b, false)? }
                                    Act::Look(dx, dy, _) => { hand.desk.nudge(*dx, *dy)?; hand.at = None }
                                    Act::Drag(x0, y0, x1, y1) => { let (p, q) = (at(*x0, *y0), at(*x1, *y1)); hand.desk.point(p.0, p.1)?; hand.button(1, true)?; for i in 1..=6 { let f = f64::from(i) / 6.0; hand.desk.point(p.0 + (q.0 - p.0) * f, p.1 + (q.1 - p.1) * f)?; std::thread::sleep(Duration::from_millis(8)) } hand.at = Some(q); hand.button(1, false)? }
                                    _ => {}
                                }
                            }
                            r.on = is;
                        }
                        std::thread::sleep(Duration::from_millis(3).saturating_sub(began.elapsed()));
                    }
                    note = format!("watched live, {:.0} times a second; {}", f64::from(looked) / t.elapsed().as_secs_f64().max(0.001), rules.iter().map(|r| format!("`{}` {} time{}", told(r.act), r.n, if r.n == 1 { "" } else { "s" })).collect::<Vec<_>>().join(", "));
                    // (one that never came: what was there instead, so that the next one is set up right)
                    for r in rules.iter_mut().filter(|r| r.n == 0) {
                        r.saw.sort_by_key(|s| std::cmp::Reverse(s.1));
                        let all: u32 = r.saw.iter().map(|s| s.1).sum();
                        note.push_str(&format!("; `{}` never came: that spot was {}", told(r.act), r.saw.iter().take(4).map(|(c, n)| format!("#{:02x}{:02x}{:02x} {}% of the time", c[0], c[1], c[2], (n * 100).div_ceil(all.max(1)))).collect::<Vec<_>>().join(", ")));
                    }
                    if slowest > Duration::ZERO { note.push_str(&format!(", {} ms after it showed at most", slowest.as_millis().max(1))) }
                    Ok(())
                }
                Act::Wild(ms, seed) => {
                    let seed = if *seed == 0 { u64::from(std::process::id()) * 7919 + t0.elapsed().as_nanos() as u64 % 1_000_003 + 1 } else { *seed };
                    let (mut d, t, mut last) = (Dice(seed), Instant::now(), Vec::<String>::new());
                    let (w, h) = (f64::from(a.seen.width), f64::from(a.seen.height));
                    let mut n = 0;
                    while t.elapsed() < Duration::from_millis(*ms) && (a.alive)() && !(a.stop)() {
                        n += 1;
                        const KEYS: [&str; 26] = ["up", "down", "left", "right", "w", "a", "s", "d", "space", "space", "enter", "e", "q", "r", "f", "1", "2", "3", "shift", "ctrl", "tab", "esc", "i", "m", "p", "backspace"];
                        let what: Result<String, String> = (|| Ok(match d.roll(10) {
                            0..=4 => { let k = KEYS[d.roll(26) as usize]; let hold = [40, 60, 90, 300, 700][d.roll(5) as usize]; let ks = keys::combo(k)?; for k in &ks { hand.key(k, true)? } std::thread::sleep(Duration::from_millis(hold)); for k in &ks { hand.key(k, false)? } format!("hold {k} {hold}ms") }
                            5..=7 => { let (x, y) = ((d.roll(1000) as f64 / 1000.0 * w).round(), (d.roll(1000) as f64 / 1000.0 * h).round()); let p = at(x, y); hand.go(p.0, p.1)?; hand.click(1, 1)?; format!("click {x},{y}") }
                            8 => { let (x, y) = (d.roll(400) as f64 - 200.0, d.roll(200) as f64 - 100.0); hand.desk.nudge(x, y)?; hand.at = None; format!("look {x},{y}") }
                            _ => { let k = [KEYS[d.roll(8) as usize], KEYS[4 + d.roll(6) as usize]]; let mut ks = keys::combo(k[0])?; ks.extend(keys::combo(k[1])?); for k in &ks { hand.key(k, true)? } std::thread::sleep(Duration::from_millis(220)); for k in ks.iter().rev() { hand.key(k, false)? } format!("hold {} {} 220ms", k[0], k[1]) }
                        }))();
                        // (what it did last may have been to end the program, and its screen with it)
                        match what { Ok(w) => last.push(w), Err(_) if !(a.alive)() => break, Err(e) => return Err(e) }
                        if last.len() > 14 { last.remove(0); }
                    }
                    note = format!("{n} things at random, seed={seed}{}", if (a.alive)() { String::new() } else { format!("; the last of them: {}", last.join("; ")) });
                    Ok(())
                }
            }
        })();
        let mut d = Did { act: told(act), at: began.duration_since(t0).as_millis() as u64, took: 0, change: None, note };
        if let Err(e) = done {
            if !(a.alive)() {
                out.did.push(d);
                out.stopped = Some("the program ended".into());
                break;
            }
            d.note = e.clone();
            out.did.push(d);
            out.stopped = Some(e);
            break;
        }
        // what came of it: as soon as something did
        if looks && (a.alive)() {
            let t = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(20));
                let Some(now) = look(hand.desk) else { break };
                let c = last.as_ref().map(|l| compare(l, &now)).unwrap_or_default();
                if c.share > (out.moves * 1.5).max(0.00002) || t.elapsed() > Duration::from_millis(260) {
                    d.change = Some(c);
                    last = Some(now);
                    break;
                }
            }
        } else if !looks {
            last = look(hand.desk);
        }
        let gone = !(a.alive)();
        d.took = began.elapsed().as_millis() as u64;
        out.did.push(d);
        if gone {
            out.stopped = Some("the program ended".into());
            break;
        }
    }
    drop(hand);
    out
}

/// So long, but not a moment longer than there is somebody to wait for.
fn rest(ms: u64, a: &Around) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) && !(a.stop)() && (a.alive)() {
        std::thread::sleep(Duration::from_millis(ms).saturating_sub(t.elapsed()).min(Duration::from_millis(50)));
    }
}

fn has(said: String, words: &str) -> bool {
    let flat = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let w = flat(words);
    !w.is_empty() && flat(&said).contains(&w)
}

/// Enter, and nothing came of it: mostly what stands there isn't what he believes (one letter of a word was lost, or is there twice).
pub const NOT_TAKEN: &str = "so it wasn't taken: read what really stands there, letter by letter, and count it against what it takes, before you press that again";

/// Was that the key that sends something off?
pub fn enters(act: &str) -> bool {
    let a = act.trim().to_lowercase();
    ["press ", "key "].iter().any(|v| a.strip_prefix(v).is_some_and(|k| matches!(k.split_whitespace().next(), Some("enter" | "return"))))
}

/// What came of it, a line for each, in the points of the picture `on`.
pub fn report(p: &Played, on: &Shot) -> String {
    let mut out: Vec<String> = Vec::new();
    for d in &p.did {
        let pt = |v: u32| (f64::from(v) / on.scale).round();
        let came = match &d.change {
            Some(c) if c.share <= (p.moves * 1.5).max(0.00002) => if p.moves > 0.0001 && c.share < 0.00002 { "NOTHING changed any more, though it moved by itself before".to_string() } else if p.moves > 0.0001 { "nothing more moved than does by itself".to_string() } else { "NOTHING changed on the screen".into() },
            Some(c) => format!("{} of the screen changed{}", if c.share < 0.001 { "a little".into() } else if c.share < 0.1 { format!("{:.1}%", c.share * 100.0) } else { format!("{:.0}%", c.share * 100.0) },
                if c.share < 0.6 { format!(", within {:.0},{:.0} to {:.0},{:.0}", pt(c.at.0), pt(c.at.1), pt(c.at.2), pt(c.at.3)) } else { String::new() }),
            None => String::new(),
        };
        let not_taken = if came.starts_with("NOTHING") && enters(&d.act) { NOT_TAKEN.to_string() } else { String::new() };
        let what = [came, not_taken, d.note.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("; ");
        out.push(format!("+{:.2} s  {}{}", d.at as f64 / 1000.0, d.act, if what.is_empty() { String::new() } else { format!("  -> {what}") }));
    }
    if p.moves > 0.0001 {
        out.push(format!("(by itself, {:.1}% of it moves from one moment to the next)", p.moves * 100.0));
    }
    out.join("\n")
}

/// The line that does the same again.
pub fn told(a: &Act) -> String {
    let p = |x: f64, y: f64| format!("{x:.0},{y:.0}");
    match a {
        Act::Click(x, y) => format!("click {}", p(*x, *y)),
        Act::Double(x, y) => format!("double {}", p(*x, *y)),
        Act::Right(x, y) => format!("right {}", p(*x, *y)),
        Act::Middle(x, y) => format!("middle {}", p(*x, *y)),
        Act::Move(x, y) => format!("move {}", p(*x, *y)),
        Act::On(h, w) => format!("{} \"{w}\"", format!("{h:?}").to_lowercase()),
        Act::Drag(a, b, c, d) => format!("drag {} {}", p(*a, *b), p(*c, *d)),
        Act::Type(t) => format!("type {t}"),
        Act::Press(k) => format!("press {k}"),
        Act::Scroll(n) => format!("scroll {n}"),
        Act::Wait(ms) => format!("wait {ms}ms"),
        Act::Zoom(a, b, c, d) => format!("zoom {} {}", p(*a, *b), p(*c, *d)),
        Act::Hold(k, ms) => format!("hold {} {ms}ms", k.join(" ")),
        Act::Down(k) => format!("down {k}"),
        Act::Up(k) => format!("up {k}"),
        Act::ButtonDown(n) => format!("mousedown {}", ["left", "middle", "right"][(*n as usize - 1).min(2)]),
        Act::ButtonUp(n) => format!("mouseup {}", ["left", "middle", "right"][(*n as usize - 1).min(2)]),
        Act::HoldClick(x, y, ms) => format!("holdclick {} {ms}ms", p(*x, *y)),
        Act::Look(x, y, ms) => format!("look {} {ms}ms", p(*x, *y)),
        Act::Until(u, ms) => format!("until {} {ms}ms", match u { Until::Change => "change".into(), Until::Still => "still".into(), Until::Words(w) => format!("\"{w}\""), Until::Gone(w) => format!("gone \"{w}\""), Until::Says(w) => format!("says \"{w}\"") }),
        Act::When { x, y, is, act, ms } => format!("when {} {} {} {ms}ms", p(*x, *y), match is { Is::Dark => "dark".into(), Is::Bright => "bright".into(), Is::Changes => "changes".into(), Is::Colour(c) => format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]), Is::Not(c) => format!("not #{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }, told(act)),
        Act::Watch(ms, n) => format!("watch {ms}ms {n}"),
        Act::Wild(ms, s) => format!("wild {ms}ms{}", if *s > 0 { format!(" seed={s}") } else { String::new() }),
    }
}

/// Pictures side by side, with a line between them. -> and how many are in a row.
fn sheet(all: &[Dots]) -> (Dots, u32) {
    let cols: u32 = match all.len() { 0..=2 => 2, 3..=6 => 3, _ => 4 };
    let small: Vec<Dots> = all.iter().map(|d| d.sized((1500.0 / f64::from(cols) / f64::from(d.w)).min(1.0))).collect();
    let (w, h) = (small.iter().map(|d| d.w).max().unwrap_or(1), small.iter().map(|d| d.h).max().unwrap_or(1));
    let rows = (small.len() as u32).div_ceil(cols);
    let (tw, th) = (cols * w + (cols - 1) * 6, rows * h + (rows - 1) * 6);
    let mut rgb = [255u8, 0, 160].repeat((tw * th) as usize);
    for (i, d) in small.iter().enumerate() {
        let (x, y) = ((i as u32 % cols) * (w + 6), (i as u32 / cols) * (h + 6));
        for r in 0..d.h {
            let (to, from) = ((((y + r) * tw + x) * 3) as usize, (r * d.w * 3) as usize);
            rgb[to..to + d.w as usize * 3].copy_from_slice(&d.rgb[from..from + d.w as usize * 3]);
        }
    }
    (Dots { w: tw, h: th, rgb }, cols)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_that_does_nothing_is_no_enter_again() {
        assert!(enters("press Enter") && enters("press Return 2x") && enters("key enter") && !enters("press Backspace") && !enters("type enter") && !enters("press E"));
    }

    #[test]
    fn what_changed_is_found() {
        let d = |f: &dyn Fn(u32, u32) -> u8| Dots { w: 100, h: 50, rgb: (0..50).flat_map(|y| (0..100).flat_map(move |x| [f(x, y); 3]).collect::<Vec<_>>()).collect() };
        let (a, b) = (d(&|_, _| 10), d(&|x, y| if (20..30).contains(&x) && (5..10).contains(&y) { 200 } else { 12 }));
        assert_eq!(compare(&a, &b), Change { share: 0.01, at: (20, 5, 30, 10) });
        assert_eq!((compare(&a, &a).share, blank(&a), blank(&b)), (0.0, Some([10; 3]), None));
        let (s, cols) = sheet(&[a.clone(), b.clone(), a, b]);
        assert!(cols == 3 && s.w == 312 && s.h == 106 && s.rgb.len() == (312 * 106 * 3) as usize);
    }

    /// A button that lights up is still there; a window that came over it, or a list that moved on, isn't.
    #[test]
    fn a_click_goes_only_where_what_was_seen_still_is() {
        let paint = |back: u8, ink: u8, word: &[(u32, u32)]| {
            let mut d = Dots { w: 200, h: 100, rgb: vec![240; 200 * 100 * 3] };
            let mut dot = |x: u32, y: u32, c: u8| { let i = ((y * 200 + x) * 3) as usize; d.rgb[i..i + 3].fill(c) };
            for y in 35..65 { for x in 60..140 { dot(x, y, back) } }
            for (a, b) in word { for y in 42..58 { for x in *a..*b { dot(x, y, ink) } } }
            d
        };
        let save = [(70, 73), (80, 84), (90, 92), (96, 104), (110, 113), (120, 128)];
        let other = [(66, 78), (86, 89), (99, 101), (107, 109), (116, 118), (131, 134)];
        let was = paint(200, 20, &save);
        let at = (100.0, 50.0);
        assert!(still_there(&was, &was, at) && still_there(&was, &paint(140, 5, &save), at) && still_there(&was, &paint(40, 250, &save), at), "lit up, and turned round");
        assert!(!still_there(&was, &paint(60, 220, &other), at), "another button");
        assert!(!still_there(&was, &Dots { w: 200, h: 100, rgb: vec![30; 200 * 100 * 3] }, at), "a dark window over it");
        assert!(still_there(&was, &paint(60, 220, &other), (10.0, 10.0)), "elsewhere nothing changed");
    }

    #[test]
    fn a_line_does_the_same_again() {
        for l in ["click 10,20", "hold w shift 1500ms", "look 300,-20 400ms", "until \"Game over\" 8000ms", "until says \"loaded\" 5000ms", "watch 2000ms 6", "wild 5000ms seed=7", "holdclick 5,6 800ms", "press up up down", "when 640,300 dark press space 20000ms", "when 10,20 not #ff8000 click 5,6 3000ms", "mousedown right", "drag 1,2 3,4", "until change 5000ms", "down w", "type a b"] {
            assert_eq!(crate::screen::parse(l).unwrap().iter().map(told).collect::<Vec<_>>(), [l], "{l}");
        }
        assert_eq!(crate::screen::parse("hold w for 1.5s\nuntil still max 3s\nwait 2s\nwild 20").unwrap(), [Act::Hold(vec!["w".into()], 1500), Act::Until(Until::Still, 3000), Act::Wait(2000), Act::Wild(20_000, 0)]);
        assert_eq!(taps("up up space x3 ctrl+s"), ["up", "up", "space", "space", "space", "ctrl+s"]);
        assert_eq!(crate::screen::parse("look\npress a\nlook at it now").unwrap().len(), 1);
        assert!(crate::screen::parse("hold").is_err() && crate::screen::parse("look left").is_err() && crate::screen::parse("until").is_err());
    }
}
