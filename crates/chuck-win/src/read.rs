//! The words on a picture, as Windows itself reads them: its reader comes with Windows 10 and 11, in the user's languages.

use std::path::Path;
use windows::core::Result;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

/// A word, and where it is: in points of the picture, from its top left corner.
pub struct Word {
    pub t: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

fn engine() -> Result<OcrEngine> {
    OcrEngine::TryCreateFromUserProfileLanguages()
}

/// Can it read here? (Windows has a reader for most languages; for a few there is none.)
pub fn reads() -> bool {
    static CAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CAN.get_or_init(|| engine().is_ok())
}

/// The plainest grey picture (P5), as Chuck's own come: width, height, points.
fn grey(b: &[u8]) -> Option<(usize, usize, &[u8])> {
    let (mut i, mut n) = (2, [0usize; 3]);
    for n in &mut n {
        while b.get(i)?.is_ascii_whitespace() {
            i += 1;
        }
        while b.get(i)?.is_ascii_digit() {
            *n = n.checked_mul(10)?.checked_add(usize::from(b[i] - b'0'))?;
            i += 1;
        }
    }
    let dots = b.get(i + 1..i + 1 + n[0].checked_mul(n[1])?)?;
    (b.starts_with(b"P5") && n[2] == 255).then_some((n[0], n[1], dots))
}

fn picture(b: &[u8]) -> Result<SoftwareBitmap> {
    let w = DataWriter::new()?;
    if let Some((wide, high, dots)) = grey(b) {
        w.WriteBytes(dots)?;
        return SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Gray8, wide as i32, high as i32);
    }
    let s = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&s)?;
    w.WriteBytes(b)?;
    w.StoreAsync()?.join()?;
    w.DetachStream()?;
    s.Seek(0)?;
    BitmapDecoder::CreateAsync(&s)?.join()?.GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?.join()
}

/// Line by line, the words on it. None: it can't be read.
pub fn words(file: &Path) -> Option<Vec<Vec<Word>>> {
    let b = std::fs::read(file).ok()?;
    let read = || -> Result<Vec<Vec<Word>>> {
        let mut all = Vec::new();
        for l in engine()?.RecognizeAsync(&picture(&b)?)?.join()?.Lines()? {
            let mut line = Vec::new();
            for w in l.Words()? {
                let r = w.BoundingRect()?;
                line.push(Word { t: w.Text()?.to_string(), x: r.X.into(), y: r.Y.into(), w: r.Width.into(), h: r.Height.into() });
            }
            all.push(line);
        }
        Ok(all)
    };
    read().ok()
}
