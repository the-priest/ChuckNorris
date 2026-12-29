//! What Chuck's hands do on a page, without an AI: `hands <url|file> [turns.txt]`. Turns are action lines parted by an empty
//! line (from the file, or typed); after each comes what the AI would read.
use chuck_web::browser::{self, Engine, Options, Session};
use std::io::Read;

fn main() {
    let mut args = std::env::args().skip(1);
    let url = args.next().expect("hands <url|file> [turns.txt]");
    let text = match args.next() { Some(f) => std::fs::read_to_string(f).expect("the turns"), None => { let mut s = String::new(); std::io::stdin().read_to_string(&mut s).unwrap(); s } };
    let mut o = Options::new(Engine::Chromium(browser::find("auto").expect("a browser")));
    (o.elements, o.screenshot, o.base) = (std::env::var("HANDS_ELEMENTS").ok().and_then(|n| n.parse().ok()).unwrap_or(120), false, std::env::current_dir().ok());
    let mut s = Session::start(&o).expect("the browser starts");
    let mut to = Some(url.as_str());
    let brief = std::env::var_os("HANDS_BRIEF").is_some();
    for turn in text.split("\n\n").map(str::trim).filter(|t| !t.is_empty()) {
        let acts: Vec<String> = turn.lines().filter(|l| !l.starts_with('#')).map(String::from).collect();
        match s.turn(to.take(), &acts, &o, &mut |_| Ok(None)) {
            Ok(r) if brief => r.steps.iter().for_each(|s| println!("{s}")),
            Ok(r) => println!("{}\n────────", browser::report(&r, 3000)),
            Err(e) => println!("ERROR {e}"),
        }
    }
}
