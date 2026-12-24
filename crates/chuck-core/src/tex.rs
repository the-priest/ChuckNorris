//! Formulas as models write them (TeX between `\( \)`, `\[ \]` or dollars):
//! where they are in a text, what they are made of, and how they read in
//! plain letters or aloud.

use std::ops::Range;

/// A piece of a formula.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// Upright words, digits and signs.
    Text(String),
    /// A letter that stands for something.
    Var(String),
    /// A sign with room on both sides (`=`, `≤`, `→`).
    Rel(String),
    /// Room.
    Space,
    /// A little of it.
    Thin,
    Row(Vec<Node>),
    Frac(Box<Node>, Box<Node>),
    /// A root (of which degree, of what).
    Root(Option<Box<Node>>, Box<Node>),
    /// Something with an index below and a power above.
    Script { base: Box<Node>, sub: Option<Box<Node>>, sup: Option<Box<Node>> },
    /// `∑`, `∫`, `lim`: what is below and above stands under and over it.
    Big(String),
    /// An accent over it (a combining character).
    Over(char, Box<Node>),
    /// Rows of cells between brackets.
    Grid { left: String, rows: Vec<Vec<Node>>, right: String },
}

/// A formula in a text: where (its marks included), alone on its lines or
/// among words, and its TeX.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    pub at: Range<usize>,
    pub alone: bool,
    pub tex: String,
}

/// TeX as people write it, not a price or a variable of the shell.
fn telling(s: &str) -> bool {
    let short = s.chars().count() <= 3 && s.chars().next().is_some_and(char::is_alphanumeric) && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '\'' | '+'));
    short || s.contains(['\\', '^', '_', '=', '<', '>']) || s.contains('(') && s.contains(')') && !s.contains(' ')
        || s.split([' ', '+', '-', '*', '/', ',']).all(|w| w.chars().count() <= 2) && s.contains(['+', '-', '*', '/'])
}

/// The formulas of a text, outside its code. One that is still being written
/// (its end hasn't come) goes to the end of its line, or of the text.
pub fn formulas(text: &str) -> Vec<Formula> {
    let mut out: Vec<Formula> = Vec::new();
    if !text.contains(['\\', '$']) {
        return out;
    }
    let b = text.as_bytes();
    let (mut i, mut new_line) = (0, true);
    while i < b.len() {
        // a block of code, a piece of code
        if b[i] == b'`' {
            let n = b[i..].iter().take_while(|c| **c == b'`').count();
            let fence = "`".repeat(n);
            i += n;
            i = if n >= 3 && new_line {
                text[i..].find(&format!("\n{fence}")).map_or(b.len(), |e| i + e + 1 + n)
            } else {
                // (it ends on its own line, or it was no code)
                let line = text[i..].find('\n').map_or(b.len(), |e| i + e);
                text[i..line].find(&fence).map_or(i, |e| i + e + n)
            };
            new_line = false;
            continue;
        }
        let rest = &text[i..];
        let mut take = |len: usize, alone: bool, tex: &str| {
            out.push(Formula { at: i..i + len, alone, tex: tex.trim().to_string() });
            len
        };
        let mut skip = 1;
        if b[i] == b'\\' {
            if let Some(r) = rest.strip_prefix("\\[") {
                let end = r.find("\\]");
                let tex = &r[..end.unwrap_or(r.len())];
                if !tex.contains("\n\n") && !tex.trim().is_empty() {
                    skip = take(2 + tex.len() + if end.is_some() { 2 } else { 0 }, true, tex);
                }
            } else if let Some(r) = rest.strip_prefix("\\(") {
                let line = &r[..r.find("\n\n").unwrap_or(r.len())];
                let end = line.find("\\)");
                let tex = &r[..end.unwrap_or_else(|| line.find('\n').unwrap_or(line.len()))];
                if !tex.trim().is_empty() && (end.is_some() || tex.len() == r.len()) {
                    skip = take(2 + tex.len() + if end.is_some() { 2 } else { 0 }, false, tex);
                }
            } else if let Some(name) = rest.strip_prefix("\\begin{").and_then(|r| r.split_once('}')).map(|x| x.0)
                .filter(|n| ["equation", "align", "aligned", "gather", "gathered", "cases", "matrix", "pmatrix", "bmatrix", "multline"].contains(&n.trim_end_matches('*'))) {
                let end = format!("\\end{{{name}}}");
                let len = rest.find(&end).map_or(rest.len(), |e| e + end.len());
                skip = take(len, true, &rest[..len]);
            } else {
                // (an escaped character isn't the start of anything)
                skip = 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            }
        } else if let Some(r) = rest.strip_prefix("$$") {
            if let Some(e) = r.find("$$") {
                let tex = &r[..e];
                if !tex.trim().is_empty() && !tex.contains("\n\n") && telling(tex.trim()) {
                    skip = take(e + 4, true, tex);
                } else {
                    skip = 2;
                }
            } else {
                skip = 2;
            }
        } else if b[i] == b'$' {
            let before = text[..i].chars().next_back();
            let line = &rest[1..rest.find('\n').unwrap_or(rest.len()).max(1)];
            if let Some(e) = line.find('$').filter(|e| *e > 0 && !before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '$' | '\\' | '_' | '/'))) {
                let (tex, after) = (&line[..e], line[e + 1..].chars().next());
                let snug = !tex.starts_with(char::is_whitespace) && !tex.ends_with(char::is_whitespace);
                if snug && telling(tex) && !after.is_some_and(|c| c.is_alphanumeric() || c == '$') {
                    skip = take(e + 2, false, tex);
                }
            }
        }
        new_line = b[i] == b'\n' || new_line && b[i] == b' ' && skip == 1;
        i += skip.max(1);
        while !text.is_char_boundary(i.min(b.len())) {
            i += 1;
        }
    }
    out
}

/// What a command stands for: a sign that is read like a letter.
fn letter(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α", "beta" => "β", "gamma" => "γ", "delta" => "δ", "epsilon" | "varepsilon" => "ε", "zeta" => "ζ", "eta" => "η",
        "theta" | "vartheta" => "θ", "iota" => "ι", "kappa" => "κ", "lambda" => "λ", "mu" => "μ", "nu" => "ν", "xi" => "ξ", "pi" => "π",
        "rho" | "varrho" => "ρ", "sigma" => "σ", "varsigma" => "ς", "tau" => "τ", "upsilon" => "υ", "phi" | "varphi" => "φ", "chi" => "χ",
        "psi" => "ψ", "omega" => "ω", "Gamma" => "Γ", "Delta" => "Δ", "Theta" => "Θ", "Lambda" => "Λ", "Xi" => "Ξ", "Pi" => "Π",
        "Sigma" => "Σ", "Upsilon" => "Υ", "Phi" => "Φ", "Psi" => "Ψ", "Omega" => "Ω", "ell" => "ℓ", "hbar" => "ħ",
        _ => return None,
    })
}

fn sign(name: &str) -> Option<&'static str> {
    Some(match name {
        "infty" => "∞", "partial" => "∂", "nabla" => "∇", "emptyset" | "varnothing" => "∅", "forall" => "∀", "exists" => "∃", "nexists" => "∄",
        "neg" | "lnot" => "¬", "angle" => "∠", "degree" => "°", "circ" => "∘", "bullet" => "•", "prime" => "′", "ldots" | "dots" | "dotsc" => "…",
        "cdots" | "dotsb" => "⋯", "vdots" => "⋮", "ddots" => "⋱", "aleph" => "ℵ", "Re" => "ℜ", "Im" => "ℑ", "triangle" => "△", "square" | "Box" => "□",
        "checkmark" => "✓", "star" => "⋆", "dagger" => "†", "langle" => "⟨", "rangle" => "⟩", "lfloor" => "⌊", "rfloor" => "⌋", "lceil" => "⌈",
        "rceil" => "⌉", "lvert" | "rvert" | "vert" => "|", "lVert" | "rVert" | "Vert" | "|" => "‖", "lbrace" | "{" => "{", "rbrace" | "}" => "}",
        "lbrack" => "[", "rbrack" => "]", "%" => "%", "$" => "$", "#" => "#", "&" => "&", "_" => "_", "pounds" => "£", "euro" => "€", "backslash" => "\\",
        _ => return None,
    })
}

fn relation(name: &str) -> Option<&'static str> {
    Some(match name {
        "times" => "×", "cdot" => "·", "div" => "÷", "pm" => "±", "mp" => "∓", "ast" => "∗", "leq" | "le" | "leqslant" => "≤", "geq" | "ge" | "geqslant" => "≥",
        "lt" => "<", "gt" => ">", "neq" | "ne" => "≠", "approx" => "≈", "equiv" => "≡", "sim" => "∼", "simeq" => "≃", "cong" => "≅", "propto" => "∝",
        "ll" => "≪", "gg" => "≫", "in" => "∈", "notin" => "∉", "ni" => "∋", "subset" => "⊂", "subseteq" => "⊆", "supset" => "⊃", "supseteq" => "⊇",
        "cup" => "∪", "cap" => "∩", "setminus" => "∖", "oplus" => "⊕", "otimes" => "⊗", "odot" => "⊙", "land" | "wedge" => "∧", "lor" | "vee" => "∨",
        "to" | "rightarrow" | "longrightarrow" => "→", "gets" | "leftarrow" => "←", "Rightarrow" | "implies" | "Longrightarrow" => "⇒",
        "Leftarrow" | "impliedby" => "⇐", "leftrightarrow" => "↔", "Leftrightarrow" | "iff" => "⇔", "mapsto" => "↦", "uparrow" => "↑", "downarrow" => "↓",
        "mid" => "∣", "nmid" => "∤", "parallel" => "∥", "perp" => "⊥", "vdash" => "⊢", "models" => "⊨", "therefore" => "∴", "because" => "∵", "coloneqq" => "≔",
        "rightleftharpoons" => "⇌", "bmod" => "mod", _ => return None,
    })
}

fn big(name: &str) -> Option<&'static str> {
    Some(match name {
        "sum" => "∑", "prod" => "∏", "coprod" => "∐", "int" => "∫", "iint" => "∬", "iiint" => "∭", "oint" => "∮", "bigcup" => "⋃", "bigcap" => "⋂",
        "bigoplus" => "⨁", "bigotimes" => "⨂", "bigwedge" => "⋀", "bigvee" => "⋁", "lim" => "lim", "max" => "max", "min" => "min", "sup" => "sup", "inf" => "inf",
        "limsup" => "lim sup", "liminf" => "lim inf", "argmax" => "arg max", "argmin" => "arg min", _ => return None,
    })
}

struct Reader<'a> {
    s: &'a str,
    deep: usize,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<char> {
        self.s.chars().next()
    }

    fn eat(&mut self, what: &str) -> bool {
        let is = self.s.starts_with(what);
        if is {
            self.s = &self.s[what.len()..];
        }
        is
    }

    fn room(&mut self) {
        self.s = self.s.trim_start();
    }

    /// `\name` → name (one sign, when it isn't a word).
    fn command(&mut self) -> &'a str {
        let r = &self.s[1..];
        let n = r.bytes().take_while(u8::is_ascii_alphabetic).count();
        let n = if n == 0 { r.chars().next().map_or(0, char::len_utf8) } else { n };
        self.s = &r[n..];
        &r[..n]
    }

    /// What stands between braces, as it is written.
    fn raw(&mut self) -> &'a str {
        self.room();
        if !self.eat("{") {
            let n = self.peek().map_or(0, char::len_utf8);
            let (one, rest) = self.s.split_at(n);
            self.s = rest;
            return one;
        }
        let (mut depth, mut was) = (1, ' ');
        let all = self.s;
        for (i, c) in all.char_indices() {
            match c {
                '{' if was != '\\' => depth += 1,
                '}' if was != '\\' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                self.s = &all[i + 1..];
                return &all[..i];
            }
            was = if was == '\\' { ' ' } else { c };
        }
        self.s = "";
        all
    }

    /// One thing: a letter, a command with what it takes, or `{…}`.
    fn arg(&mut self) -> Node {
        self.room();
        if self.peek() == Some('{') {
            let inner = self.raw();
            return Reader { s: inner, deep: self.deep + 1 }.row();
        }
        // (`\frac12` is one over two)
        if let Some(c) = self.peek().filter(char::is_ascii_digit) {
            self.s = &self.s[1..];
            return Node::Text(c.into());
        }
        self.one().unwrap_or(Node::Row(vec![]))
    }

    /// A bracket's sign after `\left`, `\right`, `\big` (`.` is none).
    fn bracket(&mut self) -> String {
        self.room();
        if self.peek() == Some('\\') {
            let c = self.command();
            return sign(c).unwrap_or(c).to_string();
        }
        let Some(c) = self.peek() else { return String::new() };
        self.s = &self.s[c.len_utf8()..];
        if c == '.' { String::new() } else { c.to_string() }
    }

    fn grid(&mut self, name: &str) -> Node {
        // (what `{array}{ll}` says about its columns)
        if matches!(name, "array" | "tabular" | "alignat") {
            self.raw();
        }
        let mut rows = vec![vec![Vec::new()]];
        loop {
            self.room();
            let row = rows.last_mut().expect("there is a row");
            if self.s.is_empty() || self.eat(&format!("\\end{{{name}}}")) {
                break;
            } else if self.eat("\\\\") {
                // (`\\[4pt]`)
                if let Some((_, r)) = self.s.strip_prefix('[').and_then(|r| r.split_once(']')) {
                    self.s = r;
                }
                rows.push(vec![Vec::new()]);
            } else if self.eat("&") {
                row.push(Vec::new());
            } else if self.eat("\\hline") {
            } else if let Some(n) = self.scripted(row.last_mut().and_then(Vec::pop)) {
                row.last_mut().expect("there is a cell").extend(n);
            }
        }
        rows.retain(|r| r.iter().any(|c| !c.is_empty()));
        let (left, right) = match name.trim_end_matches('*') {
            "pmatrix" | "psmallmatrix" => ("(", ")"), "bmatrix" | "bsmallmatrix" => ("[", "]"), "vmatrix" => ("|", "|"), "Vmatrix" => ("‖", "‖"),
            "Bmatrix" => ("{", "}"), "cases" => ("{", ""), _ => ("", ""),
        };
        Node::Grid { left: left.into(), rows: rows.into_iter().map(|r| r.into_iter().map(tidy).collect()).collect(), right: right.into() }
    }

    /// The next piece, without what hangs on it.
    fn one(&mut self) -> Option<Node> {
        let c = self.peek()?;
        if self.deep > 40 {
            // (nobody reads that deep)
            return Some(Node::Text(std::mem::take(&mut self.s).to_string()));
        }
        if c == '{' {
            return Some(self.arg());
        }
        if c != '\\' {
            self.s = &self.s[c.len_utf8()..];
            return Some(match c {
                '0'..='9' => {
                    let mut n = String::from(c);
                    while let Some(d) = self.peek() {
                        let next = self.s[d.len_utf8()..].chars().next();
                        if !(d.is_ascii_digit() || matches!(d, '.' | ',') && next.is_some_and(|x| x.is_ascii_digit())) {
                            break;
                        }
                        n.push(d);
                        self.s = &self.s[d.len_utf8()..];
                    }
                    Node::Text(n)
                }
                '=' | '<' | '>' | '+' | '→' | '≤' | '≥' | '≈' | '≠' | '×' | '·' | '±' => Node::Rel(c.into()),
                '-' | '−' => Node::Rel("−".into()),
                '*' => Node::Rel("∗".into()),
                '\'' => Node::Text("′".into()),
                '~' => Node::Space,
                c if c.is_alphabetic() => Node::Var(c.into()),
                c => Node::Text(c.into()),
            });
        }
        let name = self.command();
        if let Some(l) = letter(name) {
            return Some(Node::Var(l.into()));
        }
        if let Some(b) = big(name) {
            return Some(Node::Big(b.into()));
        }
        if let Some(r) = relation(name) {
            return Some(Node::Rel(r.into()));
        }
        if let Some(s) = sign(name) {
            return Some(Node::Text(s.into()));
        }
        let over = |c: char, r: &mut Self| Node::Over(c, Box::new(r.arg()));
        Some(match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => Node::Frac(Box::new(self.arg()), Box::new(self.arg())),
            "binom" | "dbinom" | "tbinom" => Node::Grid { left: "(".into(), rows: vec![vec![self.arg()], vec![self.arg()]], right: ")".into() },
            "sqrt" => {
                self.room();
                let degree = self.s.strip_prefix('[').and_then(|r| r.split_once(']')).map(|(d, r)| {
                    self.s = r;
                    Box::new(Reader { s: d, deep: self.deep + 1 }.row())
                });
                Node::Root(degree, Box::new(self.arg()))
            }
            "text" | "textrm" | "textbf" | "textit" | "texttt" | "mathrm" | "mathtt" | "mathsf" | "operatorname" | "mbox" | "textnormal" => {
                self.eat("*");
                let t = self.raw();
                // (words in a formula can hold one of their own)
                Node::Text(if t.contains('\\') || t.contains('$') { plain(&Reader { s: &t.replace('$', ""), deep: self.deep + 1 }.row()) } else { t.replace('~', " ") })
            }
            "mathbf" | "boldsymbol" | "bm" | "mathit" | "mathcal" | "mathscr" | "mathfrak" | "boxed" | "displaystyle" | "textstyle" | "scriptstyle" | "underbrace" | "overbrace"
                | "underline" | "phantom" | "smash" | "mathop" | "mathbin" | "mathrel" | "substack" if !matches!(name, "displaystyle" | "textstyle" | "scriptstyle") => self.arg(),
            "mathbb" | "Bbb" => Node::Text(self.raw().chars().map(|c| match c {
                'R' => 'ℝ', 'N' => 'ℕ', 'Z' => 'ℤ', 'Q' => 'ℚ', 'C' => 'ℂ', 'P' => 'ℙ', 'H' => 'ℍ', 'E' => '𝔼', '1' => '𝟙', c => c }).collect()),
            "hat" | "widehat" => over('\u{302}', self), "bar" | "overline" => over('\u{304}', self), "vec" | "overrightarrow" => over('\u{20d7}', self),
            "dot" => over('\u{307}', self), "ddot" => over('\u{308}', self), "tilde" | "widetilde" => over('\u{303}', self),
            "left" | "right" | "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr" | "middle" => Node::Text(self.bracket()),
            "begin" => {
                let env = self.raw().to_string();
                self.deep += 1;
                let g = self.grid(&env);
                self.deep -= 1;
                g
            }
            "end" | "label" | "tag" | "color" | "vspace" | "hspace" => {
                let t = self.raw();
                if name == "tag" { Node::Row(vec![Node::Space, Node::Text(format!("({t})"))]) } else { Node::Row(vec![]) }
            }
            "textcolor" | "colorbox" => {
                self.raw();
                self.arg()
            }
            "," | ";" | ":" | "thinspace" => Node::Thin,
            " " | "enspace" => Node::Space,
            "quad" | "qquad" => Node::Row(vec![Node::Space; if name == "quad" { 2 } else { 3 }]),
            "!" | "limits" | "nolimits" | "displaystyle" | "textstyle" | "scriptstyle" | "nonumber" | "notag" | "left." => Node::Row(vec![]),
            "\\" => Node::Row(vec![Node::Text(";".into()), Node::Space]),
            "not" => Node::Over('\u{338}', Box::new(self.arg())),
            "pmod" => Node::Row(vec![Node::Space, Node::Text("(mod ".into()), self.arg(), Node::Text(")".into())]),
            // (a function by its name, or something not known here: its name says it best)
            "" => Node::Text("\\".into()),
            n => Node::Text(n.to_string()),
        })
    }

    /// The next piece with its index and power. `before`: the piece it follows,
    /// which `_` and `^` hang on.
    fn scripted(&mut self, before: Option<Node>) -> Option<Vec<Node>> {
        self.room();
        let c = self.peek()?;
        if !matches!(c, '_' | '^' | '\'') {
            let n = self.one()?;
            return Some(before.into_iter().chain([n]).collect());
        }
        let base = before.unwrap_or(Node::Row(vec![]));
        let (base, mut sub, mut sup) = match base {
            Node::Script { base, sub, sup } => (base, sub, sup),
            b => (Box::new(b), None, None),
        };
        self.s = &self.s[1..];
        let what = if c == '\'' { Node::Text("′".into()) } else { self.arg() };
        let put = |at: &mut Option<Box<Node>>, n: Node| {
            *at = Some(Box::new(match at.take() { Some(a) => tidy(vec![*a, n]), None => n }));
        };
        put(if c == '_' { &mut sub } else { &mut sup }, what);
        Some(vec![Node::Script { base, sub, sup }])
    }

    fn row(&mut self) -> Node {
        let mut out: Vec<Node> = Vec::new();
        while !self.s.is_empty() {
            let had = self.s.len();
            if self.eat("&") {
                continue;
            }
            // (a loose brace)
            if self.s.trim_start().starts_with('}') {
                self.room();
                self.s = &self.s[1..];
                continue;
            }
            let before = out.pop();
            match self.scripted(before.clone()) {
                Some(n) => out.extend(n),
                None => out.extend(before),
            }
            if self.s.len() == had {
                break;
            }
        }
        tidy(out)
    }
}

/// A row without its empty pieces; words next to each other are one.
fn tidy(nodes: Vec<Node>) -> Node {
    let mut out: Vec<Node> = Vec::new();
    for n in nodes {
        match (out.last_mut(), n) {
            (_, Node::Row(r)) if r.is_empty() => {}
            (Some(Node::Text(a)), Node::Text(b)) => a.push_str(&b),
            // (a minus or plus that belongs to a number: `x = -1`, `(-1)`)
            (last, Node::Rel(s)) if matches!(s.as_str(), "−" | "+" | "±") && match &last {
                None | Some(Node::Rel(_) | Node::Space | Node::Thin) => true, Some(Node::Text(t)) => t.ends_with(['(', '[', '{', ',', '|']), _ => false } => {
                match last {
                    Some(Node::Text(t)) => t.push_str(&s),
                    _ => out.push(Node::Text(s)),
                }
            }
            (_, Node::Row(r)) if r.iter().all(|x| *x == Node::Space) => out.extend(r),
            (_, n) => out.push(n),
        }
    }
    while matches!(out.last(), Some(Node::Space | Node::Thin)) {
        out.pop();
    }
    if out.len() == 1 { out.remove(0) } else { Node::Row(out) }
}

/// What a formula is made of. Whatever it is given, something comes out.
pub fn read(tex: &str) -> Node {
    Reader { s: tex.trim(), deep: 0 }.row()
}

/// It needs no brackets of its own under a `/`.
pub fn atom(n: &Node) -> bool {
    !matches!(n, Node::Row(_)) && single(n) && !matches!(n, Node::Text(t) if t.starts_with('−'))
}

/// A fraction in the middle of a product, which would swallow what follows it
/// (`1/2mv²`): it needs brackets around it.
pub fn crowded(r: &[Node], i: usize) -> bool {
    let near = |n: Option<&Node>, open: &[char]| n.is_some_and(|n| match n {
        Node::Rel(s) => matches!(s.as_str(), "·" | "×" | "÷" | "∗"), Node::Space | Node::Thin | Node::Big(_) => false,
        Node::Text(t) => !t.ends_with(open) && !t.starts_with([')', ']', ',', '}']), _ => true });
    matches!(r[i], Node::Frac(..)) && (near(i.checked_sub(1).map(|p| &r[p]), &['(', '[', ',', '{']) || near(r.get(i + 1), &[]))
}

/// ½ and its like.
fn half(a: &str, b: &str) -> Option<&'static str> {
    Some(match (a, b) { ("1", "2") => "½", ("1", "3") => "⅓", ("2", "3") => "⅔", ("1", "4") => "¼", ("3", "4") => "¾", ("1", "5") => "⅕", ("1", "6") => "⅙", ("1", "8") => "⅛", _ => return None })
}

/// One piece that needs no brackets around it before a `/`.
pub fn single(n: &Node) -> bool {
    match n {
        Node::Text(t) => !t.trim_start_matches('−').contains([' ', '+', '−', '/']) || t.starts_with('(') && t.ends_with(')'),
        Node::Var(_) | Node::Root(..) | Node::Over(..) | Node::Grid { .. } | Node::Big(_) => true,
        Node::Script { base, .. } => single(base),
        // (`2x`, `mc²`, `f(x)`: read as one)
        Node::Row(r) => r.iter().all(|x| single(x) && !matches!(x, Node::Frac(..))) && r.len() <= 4,
        _ => false,
    }
}

/// Two pieces that need a gap between them: a name and a letter (`sin x`), a
/// sum and what is summed.
pub fn apart(a: &Node, b: &Node) -> bool {
    let word = |n: &Node| match n { Node::Text(t) => t.chars().count() > 1 && t.chars().next_back().is_some_and(char::is_alphabetic), Node::Big(_) => true, _ => false };
    let left = match a { Node::Script { base, .. } => word(base), a => word(a) };
    let starts = match b { Node::Text(t) => t.starts_with(char::is_alphanumeric), Node::Rel(_) | Node::Space | Node::Thin | Node::Row(_) => false, _ => true };
    left && starts || word(b) && matches!(a, Node::Var(_) | Node::Script { .. } | Node::Frac(..) | Node::Root(..) | Node::Over(..))
        || matches!((a, b), (Node::Text(t), n) if word(n) && t.ends_with(char::is_alphanumeric))
}

pub(crate) fn raised(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4'..='9' => char::from_u32('⁴' as u32 + c as u32 - '4' as u32)?, '+' => '⁺', '−' | '-' => '⁻', '=' => '⁼',
        '(' => '⁽', ')' => '⁾', 'n' => 'ⁿ', 'i' => 'ⁱ', 'x' => 'ˣ', 'y' => 'ʸ', 'k' => 'ᵏ', 'm' => 'ᵐ', 'a' => 'ᵃ', 'b' => 'ᵇ', 'T' => 'ᵀ', 't' => 'ᵗ', '′' => '′', '∘' | '°' => '°', '∗' => '*',
        _ => return None,
    })
}

pub(crate) fn lowered(c: char) -> Option<char> {
    Some(match c {
        '0'..='9' => char::from_u32('₀' as u32 + c as u32 - '0' as u32)?, '+' => '₊', '−' | '-' => '₋', '=' => '₌', '(' => '₍', ')' => '₎', 'i' => 'ᵢ', 'j' => 'ⱼ', 'n' => 'ₙ',
        'm' => 'ₘ', 'k' => 'ₖ', 'x' => 'ₓ', 'a' => 'ₐ', 'e' => 'ₑ', 'o' => 'ₒ', 't' => 'ₜ', 's' => 'ₛ', 'p' => 'ₚ', 'l' => 'ₗ', 'r' => 'ᵣ', 'u' => 'ᵤ', 'v' => 'ᵥ',
        _ => return None,
    })
}

/// A formula in one line of plain letters: `x² + 1 = (a + b)/2`.
pub fn plain(n: &Node) -> String {
    match n {
        Node::Text(t) | Node::Var(t) | Node::Big(t) => t.clone(),
        Node::Rel(t) => format!(" {t} "),
        Node::Space | Node::Thin => " ".into(),
        Node::Row(r) => {
            let mut out = String::new();
            for (i, x) in r.iter().enumerate() {
                if i > 0 && apart(&r[i - 1], x) {
                    out.push(' ');
                }
                let t = plain(x);
                let t = if crowded(r, i) && t.chars().count() > 1 { format!("({t})") } else { t };
                out.push_str(if out.ends_with(' ') { t.trim_start() } else { &t });
            }
            out
        }
        Node::Frac(a, b) => {
            // (each written once: fractions in fractions would take for ever)
            let (over, under) = (plain(a), plain(b));
            match half(&over, &under) {
                Some(h) => h.into(),
                None => format!("{}/{}", if single(a) || over.is_empty() { over } else { format!("({over})") }, if atom(b) || under.is_empty() { under } else { format!("({under})") }),
            }
        }
        Node::Root(d, x) => {
            let d = d.as_ref().map(|d| plain(d)).unwrap_or_default();
            let sign = match d.as_str() { "" | "2" => "√".to_string(), "3" => "∛".into(), "4" => "∜".into(), d => d.chars().map(raised).collect::<Option<String>>().unwrap_or_default() + "√" };
            let of = plain(x);
            if of.chars().count() == 1 || of.chars().all(|c| c.is_ascii_digit()) { format!("{sign}{of}") } else { format!("{sign}({of})") }
        }
        Node::Script { base, sub, sup } => {
            let hang = |at: &Option<Box<Node>>, mark: char, small: fn(char) -> Option<char>| at.as_ref().map(|n| {
                let t = plain(n);
                let tight: String = t.chars().filter(|c| *c != ' ').collect();
                match tight.chars().map(small).collect::<Option<String>>() {
                    Some(s) => s,
                    None if tight.chars().count() == 1 => format!("{mark}{tight}"),
                    None => format!("{mark}({t})"),
                }
            }).unwrap_or_default();
            format!("{}{}{}", plain(base), hang(sub, '_', lowered), hang(sup, '^', raised))
        }
        Node::Over(c, x) => {
            let t = plain(x);
            if t.chars().count() == 1 { format!("{t}{c}") } else { t }
        }
        Node::Grid { left, rows, right } => {
            let all = rows.iter().map(|r| r.iter().map(|c| plain(c).trim().to_string()).filter(|c| !c.is_empty())
                .collect::<Vec<_>>().join(if left.is_empty() { " " } else { ", " })).collect::<Vec<_>>().join("; ");
            format!("{left}{all}{right}")
        }
    }
}

/// The lines of a formula that stands alone, in plain letters.
pub fn lines(n: &Node) -> Vec<String> {
    match n {
        Node::Grid { left, rows, .. } if left.is_empty() => rows.iter().map(|r| r.iter().map(plain).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")).collect(),
        n => vec![plain(n)],
    }
}

/// A text with each of its formulas said by `how`.
pub fn told(text: &str, how: impl Fn(&Formula, &Node) -> String) -> String {
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for f in formulas(text) {
        out.push_str(&text[at..f.at.start]);
        out.push_str(&how(&f, &read(&f.tex)));
        at = f.at.end;
    }
    out.push_str(&text[at..]);
    out
}

/// A formula as somebody would say it, in English. None: too long to be of
/// any use to an ear.
pub fn said(n: &Node) -> Option<String> {
    fn go(n: &Node) -> String {
        let of = |n: &Node| go(n).trim().to_string();
        match n {
            Node::Text(t) => match t.as_str() { "′" => " prime".into(), "∞" => " infinity ".into(), "…" | "⋯" => ", and so on, ".into(), "!" => " factorial ".into(), "°" => " degrees ".into(),
                "ln" => " the natural log of ".into(), "log" => " log ".into(), "sin" => " sine ".into(), "cos" => " cosine ".into(), "tan" => " tangent ".into(),
                t => t.replace('!', " factorial").replace('−', " minus ").replace("∞", " infinity").replace(['(', ')', '[', ']', '{', '}', '|'], " ") },
            Node::Var(v) => format!(" {} ", match v.as_str() {
                "α" => "alpha", "β" => "beta", "γ" | "Γ" => "gamma", "δ" | "Δ" => "delta", "ε" => "epsilon", "η" => "eta", "θ" | "Θ" => "theta", "κ" => "kappa", "λ" | "Λ" => "lambda",
                "μ" => "mu", "ν" => "nu", "π" | "Π" => "pi", "ρ" => "rho", "σ" | "Σ" => "sigma", "τ" => "tau", "φ" | "Φ" => "phi", "χ" => "chi", "ψ" | "Ψ" => "psi", "ω" | "Ω" => "omega", v => v }),
            Node::Rel(r) => format!(" {} ", match r.as_str() {
                "=" => "equals", "+" => "plus", "−" => "minus", "×" | "·" | "∗" => "times", "÷" => "divided by", "±" => "plus or minus", "<" => "is less than", ">" => "is more than",
                "≤" => "is at most", "≥" => "is at least", "≠" => "is not", "≈" | "∼" | "≃" => "is about", "≡" => "is the same as", "∝" => "is proportional to", "→" | "↦" => "to", "⇒" => ", so",
                "⇔" => "exactly when", "∈" => "in", "∉" => "not in", "∪" => "or", "∩" => "and", "∧" => "and", "∨" => "or", "mod" => "modulo", r => r }),
            Node::Space => ", ".into(),
            Node::Thin => " ".into(),
            Node::Row(r) => r.iter().map(go).collect::<Vec<_>>().join(""),
            Node::Frac(a, b) => match (of(a).as_str(), of(b).as_str()) { ("1", "2") => " one half ".into(), ("1", "3") => " one third ".into(), ("1", "4") => " a quarter ".into(), (a, b) => format!(" {a} over {b} ") },
            Node::Root(d, x) => match d.as_ref().map(|d| of(d)).as_deref() {
                None | Some("2") => format!(" the square root of {} ", of(x)), Some("3") => format!(" the cube root of {} ", of(x)), Some(d) => format!(" the {d}th root of {} ", of(x)) },
            Node::Script { base, sub, sup } => {
                if let Node::Big(b) = &**base {
                    let what = match b.as_str() { "∑" => "the sum", "∏" => "the product", "∫" | "∬" | "∭" | "∮" => "the integral", "lim" => "the limit", b => b };
                    let from = sub.as_ref().map(|s| if what == "the limit" { format!(" as {} goes", of(s)) } else { format!(" from {}", of(s)) }).unwrap_or_default();
                    let to = sup.as_ref().map(|s| format!(" to {}", of(s))).unwrap_or_default();
                    return format!(" {what}{from}{to} of ").replace(" to ", " to ");
                }
                let low = sub.as_ref().map(|s| format!(" {}", of(s))).unwrap_or_default();
                let up = sup.as_ref().map(|s| match of(s).as_str() { "2" => " squared".into(), "3" => " cubed".into(), "prime" => " prime".into(), "T" => " transposed".into(), "∘" | "degrees" => " degrees".into(),
                    s => format!(" to the {s}") }).unwrap_or_default();
                format!(" {}{low}{up} ", of(base))
            }
            Node::Big(b) => format!(" {} ", match b.as_str() { "∑" => "the sum of", "∏" => "the product of", "∫" => "the integral of", b => b }),
            Node::Over(c, x) => format!(" {} {} ", of(x), match c { '\u{302}' => "hat", '\u{304}' => "bar", '\u{303}' => "tilde", '\u{307}' => "dot", _ => "" }),
            Node::Grid { .. } => " \u{0} ".into(),
        }
    }
    let t = go(n).split_whitespace().collect::<Vec<_>>().join(" ").replace(" ,", ",");
    (!t.contains('\u{0}') && t.split(' ').count() <= 24).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(t: &str) -> Vec<String> {
        formulas(t).into_iter().map(|f| { assert!(t.get(f.at.clone()).is_some(), "{t}"); format!("{}{}", if f.alone { "!" } else { "" }, f.tex) }).collect()
    }

    #[test]
    fn where_the_formulas_are() {
        for (t, want) in [
            (r"So \(x^2\) and \[ a = b \] then $n$ and $$E = mc^2$$.", &["x^2", "!a = b", "n", "!E = mc^2"][..]),
            ("It costs $5 and $10, or $5-$10; was $7/month ($84 a year).", &[]),
            ("Set $HOME/bin and $PATH:$HOME, or ${A}$B.", &[]), ("echo $$ gives a number, $$ too", &[]),
            ("`$x^2$` and `\\(a\\)`\n```\n$y^2$ \\[ b \\]\n```\n$z_1$ here", &["z_1"]),
            ("between $5$ and $7$, $O(n)$ or $a+b$", &["5", "7", "O(n)", "a+b"]),
            ("\\[\n\\frac{a}{b}\n\\]\nend", &["!\\frac{a}{b}"]),
            // (still being written)
            ("so \\( x^2 + ", &["x^2 +"]), ("so\n\\[ \\frac{a", &["!\\frac{a"]), ("escape it as \\( here\n\nand more", &[]),
            ("\\begin{aligned} a &= b \\\\ c &= d \\end{aligned} ok", &["!\\begin{aligned} a &= b \\\\ c &= d \\end{aligned}"]),
            ("C:\\Users\\x and \\$5 and \\\\(a", &[]), ("größe $α$ ü \\(ß\\)", &["α", "ß"]), ("$", &[]), ("$$", &[]), ("\\", &[]), ("`", &[]), ("```", &[]),
        ] {
            assert_eq!(found(t), want, "{t}");
        }
    }

    #[test]
    fn as_plain_letters() {
        for (t, want) in [
            ("x^2 + y_1 = 3", "x² + y₁ = 3"), (r"\frac{a+b}{2}", "(a + b)/2"), (r"\frac12 m v^2", "½mv²"), (r"\frac{-b}{2a} \cdot \frac{x}{y}", "(−b/(2a)) · (x/y)"), (r"\sqrt{x^2+1}", "√(x² + 1)"), (r"\sqrt[3]{8}", "∛8"),
            (r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}", "x = (−b ± √(b² − 4ac))/(2a)"), (r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}", "∑ᵢ₌₁ⁿ i = (n(n + 1))/2"),
            (r"\text{Zins} = K \cdot p \%", "Zins = K · p%"), (r"\alpha \le \beta \Rightarrow \neg q", "α ≤ β ⇒ ¬q"), (r"e^{i\pi} + 1 = 0", "e^(iπ) + 1 = 0"),
            (r"\left( \frac{1}{x} \right)", "(1/x)"), (r"\sin x + \log_2 n", "sin x + log₂ n"), (r"\lim_{x \to 0} f(x)", "lim_(x → 0) f(x)"), (r"\mathbb{R}^n", "ℝⁿ"),
            (r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}", "(1, 2; 3, 4)"), (r"f(x) = \begin{cases} 1 & x > 0 \\ 0 & \text{else} \end{cases}", "f(x) = {1, x > 0; 0, else"),
            (r"\begin{aligned} a &= b \\ &= c \end{aligned}", "a = b; = c"), (r"90^\circ", "90°"), (r"f'(x)", "f′(x)"), (r"x''", "x′′"), (r"\hat{y}", "y\u{302}"),
            (r"1{,}000 \times 5", "1,000 × 5"), (r"\unknown{x}", "unknown x"), ("{{{", ""), ("}}}a", "a"), ("^", ""), ("_{", ""), (r"\frac", "/"), (r"\", "\\"), ("a^b^c", "a^(bc)"), (r"\left", ""),
            (r"x = -1", "x = −1"), (r"\%", "%"), (r"\boxed{42}", "42"), (r"\mathbf{F} = m\mathbf{a}", "F = ma"), (r"\vec{F}", "F\u{20d7}"), (r"P(A \mid B)", "P(A ∣ B)"),
        ] {
            assert_eq!(plain(&read(t)), want, "{t}");
        }
    }

    #[test]
    fn as_it_is_said() {
        for (t, want) in [
            ("E = mc^2", "E equals m c squared"), (r"\frac{a+b}{2}", "a plus b over 2"), (r"\sqrt{x}", "the square root of x"), (r"x \le 5", "x is at most 5"),
            (r"\sum_{i=1}^{n} i", "the sum from i equals 1 to n of i"), (r"\lim_{x \to 0} f(x)", "the limit as x to 0 goes of f x"), (r"2^{10}", "2 to the 10"), (r"\frac{1}{2}", "one half"),
        ] {
            assert_eq!(said(&read(t)).as_deref(), Some(want), "{t}");
        }
        assert_eq!(said(&read(r"\begin{pmatrix} 1 \end{pmatrix}")), None);
    }

    /// Whatever a model writes, no panic and an end.
    #[test]
    fn anything_at_all() {
        let bits = ["\\", "{", "}", "^", "_", "$", "\\frac", "\\sqrt[", "]", "\\begin{", "cases}", "\\end{", "&", "\\\\", "a", "ü", " ", "\n", "`", "\\left", "(", "\\text{", "1", "'", "\\(", "\\)", "\\["];
        let mut n = 7u64;
        for _ in 0..20_000 {
            let mut t = String::new();
            for _ in 0..(n % 14) {
                n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                t.push_str(bits[(n >> 33) as usize % bits.len()]);
            }
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let node = read(&t);
            plain(&node);
            said(&node);
            let mut end = 0;
            for f in formulas(&t) {
                assert!(f.at.start >= end && t.get(f.at.clone()).is_some(), "{t:?}");
                end = f.at.end;
            }
        }
        assert!(plain(&read(&"\\frac{".repeat(3000))).len() < 40_000);
        assert!(plain(&read(&"{".repeat(100_000))).len() < 200_000);
    }
}
