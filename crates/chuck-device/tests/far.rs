//! Another computer over ssh, for real: a server of its own on this one, reached the way Chuck reaches any. However long
//! the name of the folder Chuck keeps its things in is, it connects, commands arrive as they were written, and files come
//! and go whole. (Without an ssh server on the computer it says so, and only that.)
//! (Its stand-ins are scripts, which Windows starts no program from.)
#![cfg(unix)]

use chuck_device::{Device, Hands, Link, Os};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Server {
    dir: PathBuf,
    port: u16,
    child: Child,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn server() -> Option<Server> {
    let sshd = ["/usr/sbin/sshd", "/usr/bin/sshd", "/usr/local/sbin/sshd"].iter().map(Path::new).find(|p| p.exists())?;
    let dir = std::env::temp_dir().join(format!("chuck-far-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for k in ["host", "mine"] {
        assert!(Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"]).arg(dir.join(k)).status().ok()?.success());
    }
    if unsafe { libc::geteuid() } == 0 {
        let _ = std::fs::create_dir_all("/run/sshd");
    }
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let child = Command::new(sshd).args(["-D", "-f", "/dev/null", "-p", &port.to_string(), "-h"]).arg(dir.join("host"))
        .args(["-o", &format!("AuthorizedKeysFile={}", dir.join("mine.pub").display())])
        .args(["-o", "ListenAddress=127.0.0.1", "-o", "StrictModes=no", "-o", "UsePAM=no", "-o", "PidFile=none", "-o", "PermitRootLogin=yes"])
        .args(["-o", "Subsystem=sftp internal-sftp"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let s = Server { dir, port, child };
    let t = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(t.elapsed() < Duration::from_secs(20), "the ssh server doesn't answer");
        std::thread::sleep(Duration::from_millis(30));
    }
    Some(s)
}

#[test]
fn over_ssh_however_long_the_folders_name_is() {
    let Some(s) = server() else {
        eprintln!("there is no ssh server on this computer: nothing tried");
        return;
    };
    let me = String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout).unwrap().trim().to_string();
    let mut d = Device::ssh("box", &format!("{me}@127.0.0.1"), Some(s.port), Os::Linux);
    if let Link::Ssh { options, .. } = &mut d.link {
        options.extend([format!("IdentityFile={}", s.dir.join("mine").display()), "IdentitiesOnly=yes".into(), "UserKnownHostsFile=/dev/null".into(), "LogLevel=ERROR".into()]);
    }
    // (a home of any length: /home/ and a name of 15 letters was too long once, and it never connected)
    let short = Path::new("/tmp").join(format!("cf{}", std::process::id()));
    // (from 21 letters on ssh didn't connect; from 28 on the connection wasn't shared)
    for (n, runs) in [(19, true), (20, true), (21, true), (22, true), (27, true), (28, true), (60, true), (150, true), (20, false), (21, false), (27, false), (28, false), (150, false)] {
        let mut data = short.join("h").into_os_string();
        while data.len() < n {
            data.push("e");
        }
        let data = PathBuf::from(data);
        assert_eq!(data.as_os_str().len(), n);
        let run = short.join("run");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&run).unwrap();
        std::env::set_var("HOME", &data);
        if runs { std::env::set_var("XDG_RUNTIME_DIR", &run) } else { std::env::remove_var("XDG_RUNTIME_DIR") }
        let h = Hands { timeout: Duration::from_secs(60), ..Hands::new(&d) };
        for i in 0..2 {
            let r = h.run("echo \"it's\" there; printf '%s|' 'a  b' '$HOME' '*' \"\\\"\"; exit 7").unwrap();
            assert_eq!((r.exit, r.output.trim()), (7, "it's there\na  b|$HOME|*|\"|"), "folder of {} letters, time {i}: {r:?}", data.as_os_str().len());
        }
        // a file there and back, with a name nobody would choose
        let (a, b) = (short.join("one 'way'.bin"), short.join("back"));
        let bytes: Vec<u8> = (0..200_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        std::fs::write(&a, &bytes).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let there = short.join("the other $side & back.bin");
        let r = h.copy(true, &a, there.to_str().unwrap()).unwrap();
        assert_eq!(r.exit, 0, "{r:?}");
        let r = h.copy(false, &b, there.to_str().unwrap()).unwrap();
        assert_eq!(r.exit, 0, "{r:?}");
        assert!(std::fs::read(b.join("the other $side & back.bin")).unwrap() == bytes, "it isn't the same file");
        // what it shares its connection by is nobody else's
        for dir in [data.join(".local/share/chucknorris/ssh"), run.join("chuck-ssh")].iter().filter(|d| d.is_dir()) {
            assert_eq!(std::fs::metadata(dir).unwrap().permissions().mode() & 0o777, 0o700);
            for sock in std::fs::read_dir(dir).unwrap().flatten() {
                let _ = Command::new("ssh").args(["-O", "exit", "-o"]).arg(format!("ControlPath={}", sock.path().display())).arg("x").stderr(Stdio::null()).status();
            }
        }
    }
    let _ = std::fs::remove_dir_all(&short);
}
