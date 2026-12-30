//! Files. Who may read one is decided by the folder it is in on Windows, and a user's own folder is only theirs (and the
//! administrators'): so a mode is taken and only its "may be written" is kept.

use std::fs::{DirBuilder, File, Metadata, OpenOptions, Permissions};
use std::io::Result;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem;

pub trait PermissionsExt {
    fn mode(&self) -> u32;
    fn set_mode(&mut self, mode: u32);
    fn from_mode(mode: u32) -> Self;
}

impl PermissionsExt for Permissions {
    fn mode(&self) -> u32 {
        if self.readonly() { 0o444 } else { 0o644 }
    }

    fn set_mode(&mut self, mode: u32) {
        self.set_readonly(mode & 0o200 == 0);
    }

    fn from_mode(mode: u32) -> Permissions {
        // (there is no other way to one than from a file that has them: any will do, and this program is one)
        let mut p = std::env::current_exe().and_then(std::fs::metadata).expect("this program is a file").permissions();
        p.set_mode(mode);
        p
    }
}

pub trait OpenOptionsExt {
    fn mode(&mut self, mode: u32) -> &mut Self;
}

impl OpenOptionsExt for OpenOptions {
    fn mode(&mut self, _: u32) -> &mut Self {
        self
    }
}

pub trait DirBuilderExt {
    fn mode(&mut self, mode: u32) -> &mut Self;
}

impl DirBuilderExt for DirBuilder {
    fn mode(&mut self, _: u32) -> &mut Self {
        self
    }
}

pub trait MetadataExt {
    fn mode(&self) -> u32;
    fn size(&self) -> u64;
    /// When it was written last, in seconds since 1970, and what is left of one in billionths.
    fn mtime(&self) -> i64;
    fn mtime_nsec(&self) -> i64;
}

impl MetadataExt for Metadata {
    fn mode(&self) -> u32 {
        let kind = if self.is_symlink() { 0o120_000 } else if self.is_dir() { 0o040_000 } else { 0o100_000 };
        kind | self.permissions().mode() | if self.is_dir() { 0o111 } else { 0 }
    }

    fn size(&self) -> u64 {
        self.len()
    }

    fn mtime(&self) -> i64 {
        (at(self) / 1_000_000_000) as i64
    }

    fn mtime_nsec(&self) -> i64 {
        (at(self) % 1_000_000_000) as i64
    }
}

fn at(m: &Metadata) -> u128 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos())
}

pub trait FileExt {
    fn read_at(&self, b: &mut [u8], from: u64) -> Result<usize>;
    fn read_exact_at(&self, b: &mut [u8], from: u64) -> Result<()>;
    fn write_all_at(&self, b: &[u8], from: u64) -> Result<()>;
}

impl FileExt for File {
    fn read_at(&self, b: &mut [u8], from: u64) -> Result<usize> {
        std::os::windows::fs::FileExt::seek_read(self, b, from)
    }

    fn read_exact_at(&self, mut b: &mut [u8], mut from: u64) -> Result<()> {
        while !b.is_empty() {
            match FileExt::read_at(self, b, from)? {
                0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                n => (b, from) = (&mut std::mem::take(&mut b)[n..], from + n as u64),
            }
        }
        Ok(())
    }

    fn write_all_at(&self, mut b: &[u8], mut from: u64) -> Result<()> {
        while !b.is_empty() {
            match std::os::windows::fs::FileExt::seek_write(self, b, from)? {
                0 => return Err(std::io::ErrorKind::WriteZero.into()),
                n => (b, from) = (&b[n..], from + n as u64),
            }
        }
        Ok(())
    }
}

/// A name that leads to another. (Windows lets only administrators make one, unless "Developer Mode" is on: the error says so.)
pub fn symlink(to: impl AsRef<Path>, at: impl AsRef<Path>) -> Result<()> {
    let (to, at) = (to.as_ref(), at.as_ref());
    let dir = at.parent().map_or_else(|| to.to_path_buf(), |p| p.join(to)).is_dir();
    if dir { std::os::windows::fs::symlink_dir(to, at) } else { std::os::windows::fs::symlink_file(to, at) }
}

/// Holds it for this program alone, for as long as it is open. -> not if another has it
pub fn hold(f: &File) -> bool {
    f.try_lock().is_ok()
}

/// Which file it is: the disk, and its number there. Two names with the same are one file.
pub fn id(f: &File) -> Option<(u64, u64)> {
    // SAFETY: the handle is open for as long as `f` is, and it fills a value of our own
    unsafe {
        let mut i: FileSystem::BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        (FileSystem::GetFileInformationByHandle(f.as_raw_handle(), &mut i) != 0)
            .then(|| (u64::from(i.dwVolumeSerialNumber), u64::from(i.nFileIndexHigh) << 32 | u64::from(i.nFileIndexLow)))
    }
}

/// The same of a path: a link is itself, not what it leads to, and a folder is something as well.
pub fn id_of(p: &Path) -> Option<(u64, u64)> {
    use std::os::windows::fs::OpenOptionsExt;
    id(&OpenOptions::new().access_mode(0).custom_flags(FileSystem::FILE_FLAG_BACKUP_SEMANTICS | FileSystem::FILE_FLAG_OPEN_REPARSE_POINT).open(p).ok()?)
}

/// How many names it has.
pub fn links(p: &Path) -> Option<u64> {
    let f = File::open(p).ok()?;
    // SAFETY: as in `id`
    unsafe {
        let mut i: FileSystem::BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        (FileSystem::GetFileInformationByHandle(f.as_raw_handle(), &mut i) != 0).then(|| u64::from(i.nNumberOfLinks))
    }
}

/// A second name for the same files, in folders of their own; or, not `linked`, a second copy of all of it, its dates with it.
/// It isn't there before. -> done, whole
pub fn twice(from: &Path, to: &Path, linked: bool) -> Result<()> {
    let m = from.symlink_metadata()?;
    if m.is_symlink() {
        return symlink(std::fs::read_link(from)?, to);
    }
    if m.is_file() {
        if linked {
            return std::fs::hard_link(from, to);
        }
        std::fs::copy(from, to)?;
        return set_mtime(to, m.modified()?);
    }
    std::fs::create_dir(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        twice(&e.path(), &to.join(e.file_name()), linked)?;
    }
    set_mtime(to, m.modified()?)
}

/// When it was written last becomes `t`.
pub fn set_mtime(p: &Path, t: std::time::SystemTime) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    // (a folder is opened only when it is asked for as one)
    OpenOptions::new().access_mode(FileSystem::FILE_WRITE_ATTRIBUTES).custom_flags(FileSystem::FILE_FLAG_BACKUP_SEMANTICS).open(p)?.set_modified(t)
}

/// What is free on the disk a path is on, and how big that is, in bytes.
pub fn room(p: &Path) -> Option<(u64, u64)> {
    let at = p.ancestors().find(|p| p.is_dir())?;
    let (mut free, mut all) = (0, 0);
    // SAFETY: the name ends with a 0, and it fills two values of our own
    (unsafe { FileSystem::GetDiskFreeSpaceExW(crate::ffi::wide(at).as_ptr(), &mut free, &mut all, std::ptr::null_mut()) } != 0).then_some((free, all))
}
