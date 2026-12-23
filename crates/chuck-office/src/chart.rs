//! Charts: from a table, as Office draws them (still editable there) and as
//! a picture for a PDF.

use crate::md::{plain, Table};
use crate::num;
use crate::xml::esc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Column,
    Bar,
    Line,
    Area,
    Pie,
    Stacked,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s.to_lowercase().trim() {
            "column" | "columns" | "" => Kind::Column,
            "bar" | "bars" => Kind::Bar,
            "line" | "lines" => Kind::Line,
            "area" => Kind::Area,
            "pie" | "donut" | "doughnut" => Kind::Pie,
            "stacked" | "stack" => Kind::Stacked,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub kind: Kind,
    pub title: String,
    pub cats: Vec<String>,
    pub series: Vec<(String, Vec<Option<f64>>)>,
    /// How its numbers are written: an Excel number format.
    pub format: String,
}

/// Told apart by colour-blind eyes too, in this order; text never wears them.
pub const COLORS: [&str; 8] = ["257DE0", "F47230", "00B894", "F2A600", "EE7FAC", "008A17", "6A4CE2", "EC4647"];
const INK: &str = "191919";
const SOFT: &str = "666666";
const GRID: &str = "E7E7E7";
const AXIS: &str = "C2C2C2";

/// The word at the end of a `chart:` line that makes each row a series.
pub fn by_rows(w: &str) -> bool {
    matches!(w.trim().to_ascii_lowercase().as_str(), "rows" | "by rows" | "by row" | "series in rows")
}

impl Chart {
    /// First column: what is compared. The others: one series each. None
    /// when there are no numbers in it.
    pub fn from_table(kind: Kind, title: &str, t: &Table) -> Option<Chart> {
        let (head, mut rows) = t.rows.split_first()?;
        // the sum beside its parts would dwarf them, and says nothing
        while rows.len() > 2 && rows.last().and_then(|r| r.first()).is_some_and(|c| crate::xlsx::total_word(&plain(c))) {
            rows = &rows[..rows.len() - 1];
        }
        let text: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| plain(c)).collect()).collect();
        let head: Vec<String> = head.iter().map(|c| plain(c)).collect();
        let mut c = Chart::from_rows(kind, title, &head, &text, false)?;
        if c.series.len() > 2 && matches!(kind, Kind::Stacked | Kind::Column | Kind::Bar | Kind::Area) {
            c.series.retain(|s| !crate::xlsx::total_word(&s.0));
        }
        Some(c)
    }

    pub fn from_rows(kind: Kind, title: &str, head: &[String], rows: &[Vec<String>], comma: bool) -> Option<Chart> {
        let nums: Vec<Vec<Option<num::Num>>> = (1..head.len()).map(|c| rows.iter().map(|r| r.get(c).and_then(|v| num::parse(v, comma))).collect()).collect();
        let first = nums.iter().flatten().flatten().next()?.clone();
        let most = nums.iter().flatten().flatten().map(|n| n.decimals).max().unwrap_or(0).min(2);
        let mut series: Vec<(String, Vec<Option<f64>>)> = nums.iter().enumerate().filter(|(_, c)| c.iter().any(Option::is_some))
            .map(|(i, c)| (head[i + 1].clone(), c.iter().map(|n| n.as_ref().map(|n| n.value)).collect())).collect();
        let mut cats: Vec<String> = rows.iter().map(|r| r.first().cloned().unwrap_or_default()).collect();
        if kind == Kind::Pie {
            series.truncate(1);
            // past eight slices nobody can tell them apart: the rest are one
            if cats.len() > 8 {
                let v = &mut series[0].1;
                let mut order: Vec<usize> = (0..cats.len()).collect();
                order.sort_by(|a, b| v[*b].unwrap_or(0.0).total_cmp(&v[*a].unwrap_or(0.0)));
                let keep: Vec<usize> = order[..7].to_vec();
                let rest: f64 = order[7..].iter().filter_map(|i| v[*i]).sum();
                (cats, *v) = (keep.iter().map(|i| cats[*i].clone()).chain(["Other".to_string()]).collect(), keep.iter().map(|i| v[*i]).chain([Some(rest)]).collect());
            }
        }
        series.truncate(COLORS.len());
        Some(Chart { kind, title: title.to_string(), cats, series, format: format_of(&first, most) })
    }

    fn color(&self, n: usize) -> &'static str {
        COLORS[n % COLORS.len()]
    }

    /// The chart as Office keeps it. `at`: where in the workbook its numbers
    /// are (then it follows them): (names of what is compared, per series its
    /// name and values).
    pub fn office(&self, at: Option<(&str, &[(String, String)])>, font: &str) -> String {
        let font = format!("<a:latin typeface=\"{}\"/>", esc(font));
        let text = |size: u32, color: &str, bold: bool| format!("<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz=\"{size}\" b=\"{}\"><a:solidFill>\
            <a:srgbClr val=\"{color}\"/></a:solidFill>{font}</a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>", bold as u8);
        let fill = |c: &str| format!("<a:solidFill><a:srgbClr val=\"{c}\"/></a:solidFill>");
        let line = |c: &str, w: u32| format!("<a:ln w=\"{w}\" cap=\"rnd\">{}<a:round/></a:ln>", fill(c));
        let fmt = esc(&self.format);
        let all = || self.series.iter().flat_map(|s| s.1.iter().flatten().copied());
        let on_axis = if all().fold(0.0, f64::max) - all().fold(0.0, f64::min) >= 20.0 { esc(&whole(&self.format)) } else { fmt.clone() };
        let pie = self.kind == Kind::Pie;
        let strings = |v: &[String]| format!("<c:ptCount val=\"{}\"/>{}", v.len(), v.iter().enumerate().map(|(i, s)| format!("<c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>", esc(s))).collect::<String>());
        let mut ser = String::new();
        for (n, (name, vals)) in self.series.iter().enumerate() {
            let name = if name.is_empty() { format!("Series {}", n + 1) } else { name.clone() };
            let numbers = format!("<c:formatCode>{fmt}</c:formatCode><c:ptCount val=\"{}\"/>{}", vals.len(),
                vals.iter().enumerate().filter_map(|(i, v)| v.map(|v| format!("<c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>", num::show(v)))).collect::<String>());
            let own = at.and_then(|(c, s)| s.get(n).map(|s| (c, s)));
            let wrap = |f: Option<&str>, kind: &str, body: &str| match f {
                Some(f) => format!("<c:{kind}Ref><c:f>{}</c:f><c:{kind}Cache>{body}</c:{kind}Cache></c:{kind}Ref>", esc(f)),
                None => format!("<c:{kind}Lit>{body}</c:{kind}Lit>"),
            };
            let tx = match own {
                Some((_, s)) => format!("<c:tx>{}</c:tx>", wrap(Some(&s.0), "str", &strings(&[name]))),
                None => format!("<c:tx><c:v>{}</c:v></c:tx>", esc(&name)),
            };
            let col = self.color(n);
            let look = match self.kind {
                Kind::Line => format!("<c:spPr>{}</c:spPr><c:marker><c:symbol val=\"circle\"/><c:size val=\"7\"/><c:spPr>{}<a:ln w=\"19050\">{}</a:ln></c:spPr></c:marker>",
                    line(col, 25400), fill(col), fill("FFFFFF")),
                Kind::Area => format!("<c:spPr><a:solidFill><a:srgbClr val=\"{col}\"><a:alpha val=\"18000\"/></a:srgbClr></a:solidFill>{}</c:spPr>", line(col, 25400)),
                Kind::Pie => vals.iter().enumerate().map(|(i, _)| format!("<c:dPt><c:idx val=\"{i}\"/><c:bubble3D val=\"0\"/><c:spPr>{}<a:ln w=\"25400\">{}</a:ln></c:spPr></c:dPt>",
                    fill(self.color(i)), fill("FFFFFF"))).collect(),
                Kind::Stacked => format!("<c:spPr>{}<a:ln w=\"19050\">{}</a:ln></c:spPr><c:invertIfNegative val=\"0\"/>", fill(col), fill("FFFFFF")),
                _ => format!("<c:spPr>{}</c:spPr><c:invertIfNegative val=\"0\"/>", fill(col)),
            };
            // one series and few of them: each says its number (then the axis is spared); a pie says its shares
            let shown = |kind: &str, pos: &str| format!("<c:dLbls><c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}{pos}\
                <c:showLegendKey val=\"0\"/><c:showVal val=\"{}\"/><c:showCatName val=\"0\"/><c:showSerName val=\"0\"/><c:showPercent val=\"{}\"/><c:showBubbleSize val=\"0\"/></c:dLbls>",
                if kind == "pct" { "0%" } else { &fmt }, text(900, INK, false), (kind == "val") as u8, (kind == "pct") as u8);
            let labels = match self.kind {
                Kind::Pie => shown("pct", "<c:dLblPos val=\"outEnd\"/>"),
                Kind::Column | Kind::Bar if self.labelled() => shown("val", "<c:dLblPos val=\"outEnd\"/>"),
                _ => String::new(),
            };
            let tail = match self.kind { Kind::Line => "<c:smooth val=\"0\"/>", _ => "" };
            ser.push_str(&format!("<c:ser><c:idx val=\"{n}\"/><c:order val=\"{n}\"/>{tx}{look}{labels}<c:cat>{}</c:cat><c:val>{}</c:val>{tail}</c:ser>",
                wrap(own.map(|o| o.0), "str", &strings(&self.cats)), wrap(own.map(|o| o.1 .1.as_str()), "num", &numbers)));
        }
        let bar = |dir: &str, group: &str, gap: u32, over: &str| format!("<c:barChart><c:barDir val=\"{dir}\"/><c:grouping val=\"{group}\"/><c:varyColors val=\"0\"/>{ser}\
            <c:gapWidth val=\"{gap}\"/>{over}<c:axId val=\"111\"/><c:axId val=\"222\"/></c:barChart>");
        let plot = match self.kind {
            Kind::Column => bar("col", "clustered", 70, if self.series.len() > 1 { "<c:overlap val=\"-6\"/>" } else { "" }),
            Kind::Bar => bar("bar", "clustered", 60, if self.series.len() > 1 { "<c:overlap val=\"-6\"/>" } else { "" }),
            Kind::Stacked => bar("col", "stacked", 60, "<c:overlap val=\"100\"/>"),
            Kind::Line => format!("<c:lineChart><c:grouping val=\"standard\"/><c:varyColors val=\"0\"/>{ser}<c:marker val=\"1\"/><c:axId val=\"111\"/><c:axId val=\"222\"/></c:lineChart>"),
            Kind::Area => format!("<c:areaChart><c:grouping val=\"standard\"/><c:varyColors val=\"0\"/>{ser}<c:axId val=\"111\"/><c:axId val=\"222\"/></c:areaChart>"),
            Kind::Pie => format!("<c:pieChart><c:varyColors val=\"1\"/>{ser}<c:firstSliceAng val=\"0\"/></c:pieChart>"),
        };
        // (the number of a bar to the left needs its place beside the names. Not in a workbook: its numbers change, and the axis with them)
        let (low, high) = (all().fold(0.0, f64::min), all().fold(0.0, f64::max));
        let room = if self.kind == Kind::Bar && self.labelled() && low < 0.0 && at.is_none() { format!("<c:min val=\"{}\"/>", num::show(low - (high - low) * 0.2)) } else { String::new() };
        let (cat_pos, val_pos) = if self.kind == Kind::Bar { ("l", "b") } else { ("b", "l") };
        let axes = if pie { String::new() } else {
            format!("<c:catAx><c:axId val=\"111\"/><c:scaling><c:orientation val=\"{}\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{cat_pos}\"/><c:numFmt formatCode=\"General\" sourceLinked=\"0\"/>\
                <c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"low\"/><c:spPr><a:ln w=\"9525\">{}</a:ln></c:spPr>{}<c:crossAx val=\"222\"/><c:crosses val=\"autoZero\"/>\
                <c:auto val=\"0\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/><c:noMultiLvlLbl val=\"0\"/></c:catAx>\
                <c:valAx><c:axId val=\"222\"/><c:scaling><c:orientation val=\"minMax\"/>{room}</c:scaling><c:delete val=\"{}\"/><c:axPos val=\"{val_pos}\"/>{}<c:numFmt formatCode=\"{on_axis}\" sourceLinked=\"0\"/>\
                <c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:spPr><a:ln><a:noFill/></a:ln></c:spPr>{}<c:crossAx val=\"111\"/><c:crosses val=\"{}\"/>\
                <c:crossBetween val=\"{}\"/></c:valAx>",
                // (a bar chart fills from the bottom: turned over, so it reads as the table does)
                if self.kind == Kind::Bar { "maxMin" } else { "minMax" }, fill(AXIS), text(900, SOFT, false), self.labelled() as u8,
                if self.labelled() { String::new() } else { format!("<c:majorGridlines><c:spPr><a:ln w=\"6350\">{}</a:ln></c:spPr></c:majorGridlines>", fill(GRID)) },
                text(900, SOFT, false), if self.kind == Kind::Bar { "max" } else { "autoZero" }, if self.kind == Kind::Area { "midCat" } else { "between" })
        };
        let title = if self.title.is_empty() { "<c:autoTitleDeleted val=\"1\"/>".to_string() } else {
            format!("<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz=\"1200\" b=\"1\"/></a:pPr><a:r><a:rPr lang=\"en-US\" sz=\"1200\" b=\"1\">{}{font}</a:rPr><a:t>{}</a:t></a:r></a:p></c:rich></c:tx>\
                <c:overlay val=\"0\"/></c:title><c:autoTitleDeleted val=\"0\"/>", fill(INK), esc(&self.title))
        };
        let legend = if pie || self.series.len() > 1 {
            format!("<c:legend><c:legendPos val=\"{}\"/><c:overlay val=\"0\"/>{}</c:legend>", if pie { "r" } else { "b" }, text(900, SOFT, false))
        } else { String::new() };
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" \
            xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><c:roundedCorners val=\"0\"/>\
            <c:chart>{title}<c:plotArea><c:layout/>{plot}{axes}</c:plotArea>{legend}<c:plotVisOnly val=\"1\"/><c:dispBlanksAs val=\"gap\"/></c:chart>\
            <c:spPr>{}<a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>", fill("FFFFFF"))
    }

    /// Few enough for each bar to say its own number.
    fn labelled(&self) -> bool {
        // (side by side, so all of them have to fit into one line)
        let widest = || self.series[0].1.iter().flatten().map(|v| wide(&written(*v, &self.format))).fold(0.0, f64::max);
        self.series.len() == 1 && match self.kind {
            Kind::Bar => self.cats.len() <= 40,
            Kind::Column => self.cats.len() <= 12 && (widest() + 6.0) * self.cats.len() as f64 <= 640.0,
            _ => false,
        }
    }

    /// The names of the series in rows that fit `w`: (which one, where it begins).
    fn legend(&self, w: f64) -> Vec<Vec<(usize, f64)>> {
        let mut rows: Vec<Vec<(usize, f64)>> = vec![];
        let mut x = f64::MAX;
        for (k, s) in self.series.iter().enumerate().filter(|_| self.series.len() > 1) {
            let own = 15.0 + wide(&short(&s.0, 60));
            if x + own > w {
                (x, _) = (0.0, rows.push(vec![]));
            }
            rows.last_mut().expect("just made").push((k, x));
            x += own + 19.0;
        }
        rows
    }

    /// The chart as a picture, `w` wide.
    pub fn svg(&self, w: f64) -> String {
        let legend = if self.kind == Kind::Pie { vec![] } else { self.legend(w) };
        let more = 18.0 * legend.len().saturating_sub(1) as f64;
        let h = more + match self.kind { Kind::Bar => 60.0 + 30.0 * self.cats.len() as f64 * self.series.len().max(1) as f64, Kind::Pie => 260.0, _ => 300.0 };
        let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" font-family=\"inherit\" font-size=\"11\">");
        let mut top = 8.0;
        if !self.title.is_empty() {
            o.push_str(&format!("<text x=\"0\" y=\"16\" font-size=\"14\" font-weight=\"600\" fill=\"#{INK}\">{}</text>", esc(&self.title)));
            top = 32.0;
        }
        let show = |v: f64| written(v, &self.format);
        let color = |n: usize| format!("#{}", self.color(n));
        if self.kind == Kind::Pie {
            let vals: Vec<f64> = self.series[0].1.iter().map(|v| v.unwrap_or(0.0).max(0.0)).collect();
            let sum: f64 = vals.iter().sum::<f64>().max(1e-12);
            let (r, cx, cy) = ((h - top - 30.0) / 2.0, 120.0, top + (h - top) / 2.0);
            let mut a = -std::f64::consts::FRAC_PI_2;
            for (i, v) in vals.iter().enumerate() {
                let b = a + v / sum * std::f64::consts::TAU;
                let (x1, y1, x2, y2) = (cx + r * a.cos(), cy + r * a.sin(), cx + r * b.cos(), cy + r * b.sin());
                if v / sum > 0.9999 {
                    o.push_str(&format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{}\"/>", color(i)));
                } else if *v > 0.0 {
                    o.push_str(&format!("<path d=\"M{cx:.1} {cy:.1}L{x1:.1} {y1:.1}A{r:.1} {r:.1} 0 {} 1 {x2:.1} {y2:.1}Z\" fill=\"{}\" stroke=\"#fff\" stroke-width=\"2\"/>", (b - a > std::f64::consts::PI) as u8, color(i)));
                }
                let y = top + 18.0 + i as f64 * 22.0;
                o.push_str(&format!("<rect x=\"{}\" y=\"{}\" width=\"10\" height=\"10\" rx=\"2\" fill=\"{}\"/><text x=\"{}\" y=\"{y}\" fill=\"#{INK}\">{} <tspan fill=\"#{SOFT}\">{} · {:.0}%</tspan></text>",
                    cx + r + 40.0, y - 9.0, color(i), cx + r + 56.0, esc(&short(&self.cats[i], 44)), esc(&show(*v)), v / sum * 100.0));
                a = b;
            }
            return o + "</svg>";
        }
        let n = self.cats.len().max(1);
        let stacked = self.kind == Kind::Stacked;
        let sums: Vec<f64> = (0..n).map(|i| self.series.iter().filter_map(|s| s.1.get(i).copied().flatten()).sum()).collect();
        let all: Vec<f64> = if stacked { sums } else { self.series.iter().flat_map(|s| s.1.iter().flatten().copied()).collect() };
        let (lo, hi) = (all.iter().copied().fold(0.0, f64::min), all.iter().copied().fold(0.0, f64::max));
        let step = nice((hi - lo).max(1e-9) / 4.0);
        // (with its numbers on it, it needs no round ends)
        let (lo, hi) = if self.labelled() && hi > lo { (lo, hi) } else { ((lo / step).floor() * step, (hi / step).ceil().max(1.0) * step) };
        let under_it = if legend.is_empty() { 0.0 } else { 22.0 + more };
        let bottom = h - 24.0 - under_it;
        if self.kind == Kind::Bar {
            let left = self.cats.iter().map(|c| wide(c)).fold(40.0, f64::max).min(w * 0.35) + 10.0;
            let (right, bottom) = (w - self.series.iter().flat_map(|s| s.1.iter().flatten()).map(|v| wide(&show(*v))).fold(40.0, f64::max) - 12.0, h - 6.0 - if legend.is_empty() { 0.0 } else { 24.0 + more });
            let x = |v: f64| left + (v - lo) / (hi - lo) * (right - left);
            let band = (bottom - top) / n as f64;
            let thick = (band * 0.72 / self.series.len() as f64).min(22.0);
            for (i, c) in self.cats.iter().enumerate() {
                let y0 = top + band * i as f64 + (band - thick * self.series.len() as f64) / 2.0;
                o.push_str(&format!("<text x=\"{}\" y=\"{:.1}\" text-anchor=\"end\" fill=\"#{SOFT}\">{}</text>", left - 8.0, top + band * (i as f64 + 0.5) + 4.0, esc(&short(c, (left / 6.2) as usize))));
                for (k, s) in self.series.iter().enumerate() {
                    if let Some(v) = s.1.get(i).copied().flatten() {
                        let (a, b) = (x(0.0_f64.max(lo)).min(x(v)), x(0.0_f64.max(lo)).max(x(v)));
                        let y = y0 + thick * k as f64;
                        o.push_str(&format!("<path d=\"{}\" fill=\"{}\"/>", rounded(a, y, b - a, thick - 2.0, if v < 0.0 { 'l' } else { 'r' }), color(k)));
                        o.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#{INK}\">{}</text>", b + 6.0, y + thick / 2.0 + 3.0, esc(&show(v))));
                    }
                }
            }
        } else {
            let ticks = ((hi - lo) / step).round() as usize;
            // (`€5,000,000` along the side says as much as `€5,000,000.00`)
            let on_axis = if step.fract() == 0.0 { whole(&self.format) } else { self.format.clone() };
            let show_axis = |v: f64| written(v, &on_axis);
            let left = if self.labelled() { 4.0 } else { (0..=ticks).map(|t| wide(&show_axis(lo + step * t as f64))).fold(20.0, f64::max) + 10.0 };
            // every name, on two lines where one is too short for it. When even that is too little: of days and
            // numbers each second one, third … says enough; other names stand aslant, all of them
            let band = (w - left) / n as f64;
            let mut names: Vec<Vec<String>> = self.cats.iter().filter_map(|c| in_two(c, band - 5.0)).collect();
            let (mut every, mut aslant) = (1, false);
            if names.len() < n {
                let counted = self.cats.iter().filter(|c| c.contains(|c: char| c.is_ascii_digit())).count() * 2 > n;
                aslant = !counted && band >= 13.0;
                every = if aslant { 1 } else { (self.cats.iter().map(|c| wide(c)).fold(0.0, f64::max).min(90.0) / band).ceil().max(1.0) as usize };
                let room = if aslant { 22 } else { ((band * every as f64) / 6.0) as usize };
                names = self.cats.iter().map(|c| vec![short(c, room)]).collect();
            }
            let bottom = bottom - if aslant { names.iter().map(|l| wide(&l[0])).fold(0.0, f64::max) * 0.6 - 2.0 } else if names.iter().any(|l| l.len() > 1) { 13.0 } else { 0.0 };
            // (room for a number below the lowest bar)
            let floor = bottom - if self.labelled() && lo < 0.0 { 16.0 } else { 0.0 };
            let y = |v: f64| floor - (v - lo) / (hi - lo) * (floor - top - 18.0);
            if !self.labelled() {
                for t in 0..=ticks {
                    let v = lo + step * t as f64;
                    o.push_str(&format!("<line x1=\"{left}\" x2=\"{w}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#{GRID}\"/><text x=\"{1}\" y=\"{2:.1}\" text-anchor=\"end\" fill=\"#{SOFT}\">{3}</text>",
                        y(v), left - 8.0, y(v) + 4.0, esc(&show_axis(v))));
                }
            }
            for (i, name) in names.iter().enumerate().filter(|(i, _)| i % every == 0) {
                let at = left + band * (i as f64 + 0.5);
                if aslant {
                    o.push_str(&format!("<text x=\"{at:.1}\" y=\"{0:.1}\" text-anchor=\"end\" fill=\"#{SOFT}\" transform=\"rotate(-37 {at:.1} {0:.1})\">{1}</text>", bottom + 13.0, esc(&name[0])));
                    continue;
                }
                for (k, l) in name.iter().enumerate() {
                    o.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#{SOFT}\">{}</text>", at, bottom + 16.0 + 13.0 * k as f64, esc(l)));
                }
            }
            let thick = (band * 0.7 / if stacked { 1.0 } else { self.series.len() as f64 }).min(if n < 5 { 48.0 } else { 34.0 });
            let mut under = vec![0.0; n];
            for (k, s) in self.series.iter().enumerate() {
                let at = |i: usize| left + band * (i as f64 + 0.5);
                match self.kind {
                    Kind::Line | Kind::Area => {
                        let mut runs: Vec<Vec<(f64, f64)>> = vec![vec![]];
                        for (i, v) in s.1.iter().enumerate() {
                            match v { Some(v) => runs.last_mut().unwrap().push((at(i), y(*v))), None => runs.push(vec![]) }
                        }
                        for r in runs.iter().filter(|r| !r.is_empty()) {
                            let p: String = r.iter().map(|(x, y)| format!("{x:.1},{y:.1} ")).collect();
                            if self.kind == Kind::Area {
                                o.push_str(&format!("<polygon points=\"{:.1},{:.1} {p}{:.1},{:.1}\" fill=\"{}\" fill-opacity=\".14\"/>", r[0].0, y(0.0_f64.max(lo)), r[r.len() - 1].0, y(0.0_f64.max(lo)), color(k)));
                            }
                            o.push_str(&format!("<polyline points=\"{p}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>", color(k)));
                            let ends: Vec<&(f64, f64)> = if n <= 24 && self.kind == Kind::Line { r.iter().collect() } else { r.last().into_iter().collect() };
                            for (x, y) in ends {
                                o.push_str(&format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"4\" fill=\"{}\" stroke=\"#fff\" stroke-width=\"2\"/>", color(k)));
                            }
                        }
                    }
                    _ => for (i, v) in s.1.iter().enumerate() {
                        let Some(v) = v else { continue };
                        let (x, base) = if stacked { (at(i) - thick / 2.0, under[i]) } else { (at(i) - thick * self.series.len() as f64 / 2.0 + thick * k as f64, 0.0_f64.max(lo)) };
                        let (a, b) = (y(base + if stacked { *v } else { v - base }).min(y(base)), y(base + if stacked { *v } else { v - base }).max(y(base)));
                        under[i] += v;
                        let last = !stacked || k + 1 == self.series.len();
                        o.push_str(&format!("<path d=\"{}\" fill=\"{}\"/>", rounded(x + 1.0, a, thick - 2.0, (b - a - if stacked { 2.0 } else { 0.0 }).max(0.5), if !last { ' ' } else if *v < 0.0 { 'b' } else { 't' }), color(k)));
                        if self.labelled() {
                            o.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#{INK}\">{}</text>", at(i), if *v < 0.0 { b + 13.0 } else { a - 5.0 }, esc(&show(*v))));
                        }
                    },
                }
            }
            o.push_str(&format!("<line x1=\"{left}\" x2=\"{w}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#{AXIS}\"/>", y(0.0_f64.max(lo))));
        }
        for (r, row) in legend.iter().enumerate() {
            let y = h - 4.0 - 18.0 * (legend.len() - 1 - r) as f64;
            for (k, x) in row {
                o.push_str(&format!("<rect x=\"{x:.1}\" y=\"{:.1}\" width=\"10\" height=\"10\" rx=\"2\" fill=\"{}\"/><text x=\"{:.1}\" y=\"{y:.1}\" fill=\"#{SOFT}\">{}</text>", y - 9.0, color(*k), x + 15.0, esc(&short(&self.series[*k].0, 60))));
            }
        }
        o + "</svg>"
    }
}

/// A bar, its far end rounded: `end` is the side that is (l, r, t, b).
fn rounded(x: f64, y: f64, w: f64, h: f64, end: char) -> String {
    let r = 4.0_f64.min(w / 2.0).min(h / 2.0).max(0.0);
    let (w1, h1) = (w - r, h - r);
    match end {
        't' => format!("M{x:.1} {:.1}v-{h1:.1}q0 -{r} {r} -{r}h{:.1}q{r} 0 {r} {r}v{h1:.1}z", y + h, w - 2.0 * r),
        'b' => format!("M{x:.1} {y:.1}v{h1:.1}q0 {r} {r} {r}h{:.1}q{r} 0 {r} -{r}v-{h1:.1}z", w - 2.0 * r),
        'r' => format!("M{x:.1} {y:.1}h{w1:.1}q{r} 0 {r} {r}v{:.1}q0 {r} -{r} {r}h-{w1:.1}z", h - 2.0 * r),
        'l' => format!("M{:.1} {y:.1}h-{w1:.1}q-{r} 0 -{r} {r}v{:.1}q0 {r} {r} {r}h{w1:.1}z", x + w, h - 2.0 * r),
        _ => format!("M{x:.1} {y:.1}h{w:.1}v{h:.1}h-{w:.1}z"),
    }
}

/// A step people count in: 1, 2, 2.5 or 5 times a power of ten.
fn nice(raw: f64) -> f64 {
    let p = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * p).find(|s| *s >= raw * 0.999).unwrap_or(10.0 * p)
}

/// The same format without decimals.
fn whole(format: &str) -> String {
    let Some((a, r)) = format.split_once("0.0") else { return format.into() };
    format!("{a}0{}", r.trim_start_matches('0'))
}

/// How wide small text is, about. (Chinese, Japanese and Korean signs take twice the room.)
fn wide(s: &str) -> f64 {
    s.chars().map(|c| match c {
        '\u{1100}'..='\u{fdff}' => 11.0,
        'i' | 'j' | 'l' | 't' | 'f' | 'r' | 'I' | '(' | ')' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | ' ' => 3.6,
        'm' | 'w' | 'M' | 'W' | '%' | '@' => 9.4,
        c if c.is_uppercase() => 7.2,
        _ => 6.2,
    }).sum()
}

/// A name on one line, or on two that each fit. None: it fits on neither.
fn in_two(s: &str, room: f64) -> Option<Vec<String>> {
    if wide(s) <= room {
        return Some(vec![s.into()]);
    }
    // (`Dec` over `(to 10th)`)
    if let Some((a, b)) = s.split_once(" (").filter(|(a, b)| wide(a) <= room && wide(b) + 3.6 <= room) {
        return Some(vec![a.into(), format!("({b}")]);
    }
    s.match_indices([' ', '-', '/']).map(|(i, c)| (s[..i + if c == " " { 0 } else { 1 }].trim().to_string(), s[i + 1..].trim().to_string()))
        .filter(|(a, b)| wide(a) <= room && wide(b) <= room).min_by_key(|(a, b)| a.len().abs_diff(b.len())).map(|(a, b)| vec![a, b])
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n.max(3) { s.into() } else { s.chars().take(n.max(3) - 1).collect::<String>().trim_end().to_string() + "…" }
}

/// The Excel format for numbers like this one.
pub fn format_of(n: &num::Num, decimals: usize) -> String {
    let d = if decimals > 0 { format!(".{}", "0".repeat(decimals)) } else { String::new() };
    if n.percent {
        return format!("0{d}%");
    }
    match &n.money {
        Some((m, true)) => format!("\"{m}\"#,##0{d}"),
        Some((m, false)) => format!("#,##0{d}\" {m}\""),
        None if n.grouped || n.value.abs() >= 10_000.0 => format!("#,##0{d}"),
        None => format!("0{d}"),
    }
}

/// A number written by one of the formats above.
pub fn written(v: f64, format: &str) -> String {
    let dec = format.split_once("0.").map_or(0, |(_, r)| r.chars().take_while(|c| *c == '0').count());
    let v = if format.contains('%') { v * 100.0 } else { v };
    let s = format!("{:.*}", dec, v.abs());
    let (whole, frac) = s.split_once('.').map_or((s.as_str(), String::new()), |(w, f)| (w, format!(".{f}")));
    let mut g = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 && format.contains(',') {
            g.push(',');
        }
        g.push(c);
    }
    let q: Vec<&str> = format.split('"').collect();
    let (pre, post) = match q.len() { 3 if format.starts_with('"') => (q[1], ""), 3 => ("", q[1]), _ => ("", "") };
    let zero = s.chars().all(|c| matches!(c, '0' | '.'));
    format!("{}{pre}{g}{frac}{}{post}", if v < 0.0 && !zero { "-" } else { "" }, if format.contains('%') { "%" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chart_reads_its_table() {
        let d = crate::md::parse("chart: column | Spend\n| Month | Travel | Food |\n|---|---|---|\n| Oct | €1,200.50 | €80 |\n| Nov | €900 | |\n");
        let crate::md::Block::Chart(c) = &d.blocks[0] else { panic!("{d:?}") };
        assert_eq!((c.cats.len(), c.series.len(), &c.series[1].1, c.format.as_str()), (2, 2, &vec![Some(80.0), None], "\"€\"#,##0.00"));
        for k in [Kind::Column, Kind::Bar, Kind::Line, Kind::Area, Kind::Pie, Kind::Stacked] {
            let c = Chart { kind: k, ..c.clone() };
            let x = c.office(None, "Calibri");
            assert!(crate::xml::bits(&x).count() > 50 && !c.svg(640.0).contains("NaN"));
        }
        let c = Chart::from_rows(Kind::Pie, "", &["a".into(), "b".into()], &(1..=20).map(|i| vec![format!("k{i}"), i.to_string()]).collect::<Vec<_>>(), false).unwrap();
        assert_eq!((c.cats.len(), c.cats[7].as_str(), c.series[0].1[7]), (8, "Other", Some((1..=13).sum::<i32>() as f64)));
        assert!(Chart::from_rows(Kind::Line, "", &["a".into(), "b".into()], &[vec!["x".into(), "y".into()]], false).is_none());
    }

    #[test]
    fn every_name_is_there_and_nothing_runs_into_the_next() {
        let rows = |f: &dyn Fn(usize) -> String, n: usize| (0..n).map(|i| vec![["Jan", "Feb", "Mar", "Dec (to 10th)"][i % 4].to_string(), f(i)]).collect::<Vec<_>>();
        let head: Vec<String> = ["Month".into(), "Euros".into()].into();
        let c = Chart::from_rows(Kind::Column, "Paid", &head, &rows(&|i| format!("{}.50", i * 9), 12), false).unwrap();
        let svg = c.svg(640.0);
        assert_eq!((svg.matches(">Feb<").count(), svg.matches(">Dec<").count(), svg.matches(">(to 10th)<").count(), svg.matches("<line").count()), (3, 3, 3, 1), "{svg}");
        // long numbers side by side would be one line of digits: an axis then
        let c = Chart::from_rows(Kind::Column, "", &head, &rows(&|i| format!("€{},250,000.00", i + 1), 12), false).unwrap();
        assert!(!c.labelled() && c.svg(640.0).matches("<line").count() > 3 && Chart { kind: Kind::Bar, ..c }.labelled());
        assert_eq!([whole("\"€\"#,##0.00"), whole("0.0%"), whole("0")], ["\"€\"#,##0", "0%", "0"]);
        // of many countries each has its name; of many days every so many
        let c = Chart::from_rows(Kind::Column, "", &head, &(0..30).map(|i| vec![format!("Bosnia and Herzegovina {}", ["a", "b"][i % 2]), "5".into()]).collect::<Vec<_>>(), false).unwrap();
        assert_eq!(c.svg(640.0).matches("rotate(").count(), 30);
        let c = Chart::from_rows(Kind::Line, "", &head, &(1..31).map(|i| vec![format!("2026-01-{i:02}"), i.to_string()]).collect::<Vec<_>>(), false).unwrap();
        let shown = c.svg(640.0).matches(">2026-01-").count();
        assert!((5..20).contains(&shown) && !c.svg(640.0).contains("rotate("), "{shown}");
        // names of series that don't fit one line
        let head: Vec<String> = std::iter::once("a".to_string()).chain((0..6).map(|i| format!("A rather long name of a series {i}"))).collect();
        let c = Chart::from_rows(Kind::Line, "", &head, &[(0..7).map(|i| i.to_string()).collect(), (1..8).map(|i| i.to_string()).collect()], false).unwrap();
        assert_eq!(c.legend(640.0).iter().map(Vec::len).collect::<Vec<_>>(), [3, 3]);
        assert!(c.svg(640.0).contains("height=\"318\""));
        assert_eq!((in_two("New York", 40.0), in_two("Donaudampfschiff", 40.0)), (Some(vec!["New".into(), "York".into()]), None));
        assert_eq!(in_two("2026-01-15", 45.0).unwrap(), ["2026-", "01-15"]);
    }

    #[test]
    fn numbers_look_as_the_table_wrote_them() {
        assert_eq!(written(1234.5, "\"€\"#,##0.00"), "€1,234.50");
        assert_eq!(written(-0.25, "0%"), "-25%");
        assert_eq!(written(1e6, "#,##0\" kr\""), "1,000,000 kr");
        assert_eq!(written(-0.001, "0.0"), "0.0");
        assert_eq!([0.7, 3.0, 23.0, 410.0].map(nice), [1.0, 5.0, 25.0, 500.0]);
    }
}
