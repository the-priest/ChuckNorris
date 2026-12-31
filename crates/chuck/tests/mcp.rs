//! `chuck mcp` as a person and a script use it: a server put in, tried, looked at, switched off, trusted, taken out; one
//! on the web signed in to; and what goes wrong said in plain words.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

const NEAR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../chuck-mcp/tests/fake_server.py");
const FAR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../chuck-mcp/tests/fake_web.py");

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn new(tag: &str) -> Home {
        let h = std::env::temp_dir().join(format!("chuck-cli-mcp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(h.join("work")).unwrap();
        Home(h.canonicalize().unwrap())
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_chuck"));
        c.arg("mcp").args(args).current_dir(self.0.join("work")).env("HOME", &self.0).env("XDG_CONFIG_HOME", self.0.join(".config"))
            .env("XDG_DATA_HOME", self.0.join(".local/share")).env_remove("COLUMNS").env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY").stdin(Stdio::null());
        c
    }

    #[track_caller]
    fn says(&self, args: &[&str], code: i32, has: &[&str]) -> String {
        let o = self.command(args).output().unwrap();
        let t = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert_eq!(o.status.code(), Some(code), "chuck mcp {args:?}: {t}");
        for h in has {
            assert!(t.contains(h), "chuck mcp {args:?} doesn't say {h:?}: {t}");
        }
        assert!(!t.contains("panicked"), "{t}");
        t
    }

    fn written(&self) -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(self.0.join(".config/chucknorris/mcp.json")).unwrap()).unwrap()["mcpServers"].clone()
    }
}

struct Ends(Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn python() -> bool {
    chuck_mcp::which("python3").is_some()
}

#[test]
fn a_program_is_put_in_used_and_taken_out() {
    if !python() {
        return;
    }
    let h = Home::new("near");
    h.says(&[], 0, &["No tool servers are set up", "chuck mcp add https://"]);
    h.says(&["add", "notes", "--env", "WHO=me", "python3", NEAR], 0, &["notes: 7 tools: echo, write_note", "✓"]);
    assert_eq!((&h.written()["notes"]["command"], &h.written()["notes"]["env"]["WHO"]), (&"python3".into(), &"me".into()));
    h.says(&[], 0, &["✓ notes", "7 tools"]);
    h.says(&["notes"], 0, &["echo", "(only reads)", "(may change things)"]);
    h.says(&["off", "notes"], 0, &["notes is off"]);
    h.says(&[], 0, &["off (chuck mcp on notes)"]);
    h.says(&["on", "notes"], 0, &["7 tools"]);
    h.says(&["trust", "notes"], 0, &["isn't asked about any more"]);
    assert_eq!(h.written()["notes"]["trust"], true);
    h.says(&["ask", "notes"], 0, &["Chuck asks before notes changes something"]);
    // one that is there isn't written over by a script
    h.says(&["add", "notes", "no-such-program"], 1, &["give it another name"]);
    assert_eq!(h.written()["notes"]["command"], "python3");
    h.says(&["login", "notes"], 1, &["nothing to sign in to"]);
    h.says(&["remove", "notes"], 0, &["notes is out."]);
    assert_eq!(h.written(), serde_json::json!({}));
    h.says(&["remove", "notes"], 1, &["there is no server notes"]);
}

#[test]
fn what_goes_wrong_is_said_plainly() {
    let h = Home::new("wrong");
    h.says(&["add"], 1, &["give its address or its command"]);
    h.says(&["add", "--what", "x"], 1, &["there is no option --what"]);
    h.says(&["add", "broken", "no-such-program", "-x"], 1, &["broken is in, but it doesn't work: there is no program no-such-program", "chuck mcp remove broken"]);
    h.says(&[], 1, &["✗ broken", "no-such-program"]);
    h.says(&["nonsense"], 1, &["I don't know `nonsense`"]);
    h.says(&["services"], 0, &["notion", "deepwiki", "(no sign-in)"]);
    h.says(&["login", "nobody"], 1, &["there is no server nobody: there are broken"]);
    // a damaged file is left alone
    let f = h.0.join(".config/chucknorris/mcp.json");
    std::fs::write(&f, "{\"mcpServers\": {").unwrap();
    h.says(&["add", "x", "sh"], 1, &["mcp.json"]);
    h.says(&[], 1, &["mcp.json"]);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "{\"mcpServers\": {");
}

#[test]
fn what_other_programs_know_is_taken_over() {
    if !python() {
        return;
    }
    let h = Home::new("import");
    std::fs::create_dir_all(h.0.join(".cursor")).unwrap();
    std::fs::write(h.0.join(".cursor/mcp.json"), format!(r#"{{"mcpServers": {{"notes": {{"command": "python3", "args": ["{}"]}}}}}}"#, NEAR.replace('\\', "/"))).unwrap();
    h.says(&[], 0, &["notes (Cursor)", "chuck mcp import NAME"]);
    h.says(&["import"], 0, &["notes", "(Cursor)"]);
    h.says(&["import", "nope"], 1, &["no program here knows a server nope"]);
    h.says(&["import", "notes"], 0, &["notes: 7 tools"]);
    h.says(&["import"], 0, &["No other program here has a server that Chuck doesn't have"]);
}

/// (the browser is somebody on another computer: here it is this test)
#[test]
fn one_on_the_web_is_signed_in_to() {
    if !python() {
        return;
    }
    let h = Home::new("far");
    let mut web = Ends(Command::new("python3").arg(FAR).stdout(Stdio::piped()).spawn().unwrap());
    let mut port = String::new();
    BufReader::new(web.0.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let at = format!("http://127.0.0.1:{}/mcp", port.trim());
    h.says(&["add", "team", &at], 0, &["team is in. You have to sign in to it once: chuck mcp login team"]);
    h.says(&[], 0, &["! team", "chuck mcp login team"]);
    let mut c = Ends(h.command(&["login", "team"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap());
    let mut out = BufReader::new(c.0.stdout.take().unwrap());
    let url = loop {
        let mut l = String::new();
        assert!(out.read_line(&mut l).unwrap() > 0, "it shows no address");
        if l.starts_with("http") {
            break l.trim().to_string();
        }
    };
    let get = |url: &str| {
        let (host, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
        let mut s = std::net::TcpStream::connect(host).unwrap();
        write!(s, "GET /{path} HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\n\r\n").unwrap();
        let mut t = String::new();
        let _ = s.read_to_string(&mut t);
        t
    };
    let door = get(&url);
    let back = door.lines().find_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case("location")).map(|x| x.1.trim().to_string())).unwrap_or_else(|| panic!("{door}"));
    assert!(get(&back).contains("signed in"));
    let mut said = String::new();
    out.read_to_string(&mut said).unwrap();
    let ok = c.0.wait().unwrap().success();
    let mut e = String::new();
    c.0.stderr.take().unwrap().read_to_string(&mut e).unwrap();
    assert!(ok && format!("{said}{e}").contains("team: one tool: who_am_i"), "{said}{e}");
    h.says(&["team"], 0, &["who_am_i", "Says who is signed in."]);
    h.says(&["logout", "team"], 0, &["Signed out of team."]);
    h.says(&["logout", "team"], 0, &["You weren't signed in to team."]);
    h.says(&["remove", "team"], 0, &["team is out."]);
}
