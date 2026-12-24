//! What was spent, day by day: a bar for each, and what the day under the pointer cost.

use adw::prelude::*;
use chuck_model::pricing::fmt_usd;
use chuck_store::ledger::day;
use std::cell::Cell;
use std::rc::Rc;

/// All of them in one line of words.
fn summed(days: &[(i64, f64)]) -> String {
    let sum: f64 = days.iter().map(|d| d.1).sum();
    match days.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
        Some(most) if sum > 0.0 => format!("{} in {} days, the most on {} ({})", fmt_usd(sum), days.len(), day(most.0), fmt_usd(most.1)),
        _ => format!("Nothing in the last {} days", days.len()),
    }
}

/// Which day is at `x`, where each has its share of the width.
fn at(x: f64, w: f64, n: usize) -> Option<usize> {
    (w > 0.0 && n > 0 && (0.0..w).contains(&x)).then(|| ((x / w * n as f64) as usize).min(n - 1))
}

/// The bars, `height` tall, and under them the words.
pub fn bars(days: Vec<(i64, f64)>, height: i32) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let area = gtk::DrawingArea::builder().content_height(height).hexpand(true).css_classes(["spend-bars"]).build();
    let all = summed(&days);
    area.update_property(&[gtk::accessible::Property::Label(&format!("What each day cost. {all}"))]);
    let words = crate::label(&all, &["panel-meta"]);
    let (days, over) = (Rc::new(days), Rc::new(Cell::new(None::<usize>)));
    let (d, o) = (days.clone(), over.clone());
    area.set_draw_func(move |a, cr, w, h| {
        let (w, h, n) = (f64::from(w), f64::from(h), d.len());
        let most = d.iter().map(|x| x.1).fold(0.0, f64::max);
        let c = a.color();
        let ink = |cr: &gtk::cairo::Context, by: f64| cr.set_source_rgba(c.red().into(), c.green().into(), c.blue().into(), f64::from(c.alpha()) * by);
        // (what they stand on)
        ink(cr, 0.22);
        cr.rectangle(0.0, h - 1.0, w, 1.0);
        let _ = cr.fill();
        let step = w / n.max(1) as f64;
        let wide = (step - 2.0).clamp(1.0, 18.0);
        for (i, (_, usd)) in d.iter().enumerate() {
            let is = o.get();
            if is == Some(i) {
                ink(cr, 0.08);
                cr.rectangle(i as f64 * step, 0.0, step, h - 1.0);
                let _ = cr.fill();
            }
            if *usd <= 0.0 || most <= 0.0 {
                continue;
            }
            // (a day that cost a little is seen, too)
            let (tall, x) = (((h - 3.0) * usd / most).max(2.0), i as f64 * step + (step - wide) / 2.0);
            let (top, r) = (h - 1.0 - tall, (wide / 2.0).min(3.0).min(tall));
            let q = std::f64::consts::FRAC_PI_2;
            cr.new_sub_path();
            cr.move_to(x, h - 1.0);
            cr.arc(x + r, top + r, r, 2.0 * q, 3.0 * q);
            cr.arc(x + wide - r, top + r, r, 3.0 * q, 4.0 * q);
            cr.line_to(x + wide, h - 1.0);
            cr.close_path();
            ink(cr, if is.is_none() || is == Some(i) { 1.0 } else { 0.55 });
            let _ = cr.fill();
        }
    });
    let m = gtk::EventControllerMotion::new();
    let (ws, d, o) = (words.downgrade(), days.clone(), over.clone());
    let show = Rc::new(move |a: &gtk::Widget, i: Option<usize>| {
        if o.replace(i) == i {
            return;
        }
        if let Some(l) = ws.upgrade() {
            l.set_label(&i.and_then(|i| d.get(i)).map_or_else(|| all.clone(), |(t, usd)| format!("{}: {}", day(*t), fmt_usd(*usd))));
        }
        a.queue_draw();
    });
    let (s2, n) = (show.clone(), days.len());
    m.connect_motion(move |m, x, _| if let Some(a) = m.widget() { s2(&a, at(x, f64::from(a.width()), n)) });
    m.connect_leave(move |m| if let Some(a) = m.widget() { show(&a, None) });
    area.add_controller(m);
    root.append(&area);
    root.append(&words);
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_under_them() {
        let t = 1_800_000_000;
        assert_eq!(summed(&[(t, 0.0), (t + 86_400, 0.0)]), "Nothing in the last 2 days");
        let s = summed(&[(t, 0.5), (t + 86_400, 1.25), (t + 2 * 86_400, 0.25)]);
        assert!(s.starts_with("$2.00 in 3 days, the most on ") && s.contains(" Jan ($1.25)"), "{s}");
        assert_eq!((at(0.0, 300.0, 30), at(299.9, 300.0, 30), at(300.0, 300.0, 30), at(-1.0, 300.0, 30), at(5.0, 0.0, 30), at(5.0, 9.0, 0)), (Some(0), Some(29), None, None, None, None));
    }
}
