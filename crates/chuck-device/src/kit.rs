//! A checker on a USB stick, for a PC with no network or one that won't take
//! connections: run it there, bring the stick back, read the result here.

use std::path::{Path, PathBuf};

/// Write it into `dir`. -> what was written.
pub fn write(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let (unix, windows) = crate::health::scripts();
    let kit = dir.join("chuck-kit");
    std::fs::create_dir_all(&kit)?;
    let sh = format!("#!/bin/sh\n# Checks this computer and writes the result next to this file. It changes nothing.\n\
        cd \"$(dirname \"$0\")\" || exit 1\nOUT=\"result-$(uname -n).txt\"\nHERE=$(pwd)\n(\n{unix}\n) > \"$HERE/$OUT\"\necho \"Done: $OUT\"\n");
    let bat = "@echo off\r\ncd /d \"%~dp0\"\r\necho Checking this computer (nothing is changed)...\r\n\
        powershell -NoProfile -ExecutionPolicy Bypass -File check.ps1 > \"result-%COMPUTERNAME%.txt\"\r\necho Done.\r\npause\r\n";
    let readme = "Linux or Mac:  open a terminal in this folder and run   sh check.sh\nWindows:       double-click check.bat\n\n\
        It looks at the computer, changes nothing, and writes result-NAME.txt here.\nThen, back on your own computer:   chuck check --read result-NAME.txt\n";
    let ps = format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8\r\n{}\r\n", windows.replace('\n', "\r\n"));
    let files: [(&str, String); 4] = [("check.sh", sh), ("check.bat", bat.into()), ("check.ps1", ps), ("README.txt", readme.into())];
    files.iter().map(|(n, t)| {
        let p = kit.join(n);
        std::fs::write(&p, t).map(|_| p)
    }).collect()
}

/// A result brought back.
pub fn read(file: &Path) -> Result<crate::health::Report, String> {
    let b = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    // PowerShell 5 writes `>` as UTF-16
    let text = if b.starts_with(&[0xff, 0xfe]) {
        String::from_utf16_lossy(&b[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()
    };
    let name = file.file_stem().map(|s| s.to_string_lossy().trim_start_matches("result-").to_string()).unwrap_or_default();
    crate::health::judge(&name, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stick_checks_a_pc_and_its_result_is_read_back() {
        let d = std::env::temp_dir().join(format!("chuck-kit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(write(&d).unwrap().len(), 4);
        let r = std::process::Command::new("sh").arg(d.join("chuck-kit/check.sh")).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        let res = std::fs::read_dir(d.join("chuck-kit")).unwrap().flatten().map(|e| e.path())
            .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("result-")).unwrap();
        assert!(!read(&res).unwrap().findings.is_empty());
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain("chuck-check|windows\r\nos|Windows 11|windows|\r\ndefender|False|3\r\nend|\r\n".encode_utf16()
            .flat_map(u16::to_le_bytes)).collect();
        std::fs::write(d.join("result-PC.txt"), wide).unwrap();
        let w = read(&d.join("result-PC.txt")).unwrap();
        assert_eq!((w.device.as_str(), w.findings[0].level), ("PC", crate::health::Level::Bad));
        let _ = std::fs::remove_dir_all(&d);
    }
}
