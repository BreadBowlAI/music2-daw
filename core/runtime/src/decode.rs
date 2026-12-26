//! What is in an audio file, and decoding it whole (FMT-24): a WAV or a FLAC, told apart by its
//! first bytes ([`kind`], [`kind_of`]), never by its name; a FLAC's ID3v2 tag before it is passed
//! over.
//!
//! [`header_of`] reads what a file's header says before a sample of it is decoded: the one place
//! the budget of a whole decode is checked from ([`WHOLE`], [`budget`]), for a WAV as for a FLAC,
//! since a FLAC of silence can say a long length in few bytes. [`load`] decodes a file whole (a
//! kernel's: a Sampler's recording, a pack's), held to that budget, into memory as big as its
//! frames: a file of 16 bits or fewer as its integers, each scaled as a kernel reads it (ABI-2,
//! WEB-58), another as floats. A FLAC is read by the `claxon` crate, block by block ([`Flac`]); its
//! integers are scaled as a WAV's are ([`scale`]), so a FLAC gives the very bits of the WAV of its
//! samples. A song's own clips stay WAV, which seeks exactly ([`crate::stream`], read in pieces
//! there): a FLAC coming into a song is written as that WAV ([`write_wav`]), and so is an AIFF
//! ([`crate::aiff`]), which nothing here plays.

use std::io::{Chain, Cursor, Read, Seek, Write};
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, bail};

use crate::audio::Asset;
use crate::files::{Files, Opened, Reads};

/// What a file's first bytes say it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wav,
    Flac,
}

/// How many first bytes [`kind`] needs.
pub const HEAD: usize = 12;

/// The kind of audio file whose first bytes are `head`: `RIFF`, then `WAVE` at byte 8, is a WAV;
/// `fLaC` a FLAC. None for anything else, a FLAC behind an ID3v2 tag too: [`kind_of_file`] and
/// [`sniff`] look past one.
pub fn kind(head: &[u8]) -> Option<Kind> {
    if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WAVE" {
        return Some(Kind::Wav);
    }
    (head.len() >= 4 && &head[..4] == b"fLaC").then_some(Kind::Flac)
}

/// The length of the ID3v2 tag `head` (at least its first 10 bytes) starts with, if it does: its
/// header, the size it says (four 7-bit bytes) and its footer when it has one.
fn id3v2_len(head: &[u8]) -> Option<u64> {
    let h = head.get(..10)?;
    if &h[..3] != b"ID3" || h[3] == 0xFF || h[4] == 0xFF || h[6..10].iter().any(|b| b & 0x80 != 0) {
        return None;
    }
    let size = h[6..10].iter().fold(0u64, |n, &b| (n << 7) | b as u64);
    Some(10 + size + if h[5] & 0x10 != 0 { 10 } else { 0 })
}

/// [`kind`] of the open file `f`, from its first bytes: a FLAC behind an ID3v2 tag is a FLAC.
pub fn kind_of_file(f: &std::fs::File) -> std::io::Result<Option<Kind>> {
    kind_by(|buf, at, piece| m2_os::fs::read_full_at(f, buf, at, piece))
}

/// [`kind_of_file`] of a file on the disk or given as bytes ([`crate::files`]).
pub(crate) fn kind_of_opened(f: &Opened) -> std::io::Result<Option<Kind>> {
    kind_by(|buf, at, piece| f.read_full_at(buf, at, piece))
}

/// [`kind`] of what `read_full_at` reads (a file's bytes from an offset, in pieces of a size).
fn kind_by(read_full_at: impl Fn(&mut [u8], u64, usize) -> std::io::Result<usize>) -> std::io::Result<Option<Kind>> {
    let mut head = [0u8; HEAD];
    let n = read_full_at(&mut head, 0, HEAD)?;
    let Some(tag) = id3v2_len(&head[..n]) else { return Ok(kind(&head[..n])) };
    let n = read_full_at(&mut head[..4], tag, 4)?;
    Ok((n == 4 && &head[..4] == b"fLaC").then_some(Kind::Flac))
}

/// [`kind_of_file`] of the file at `path`.
pub fn kind_of(path: &Path) -> std::io::Result<Option<Kind>> {
    kind_of_file(&std::fs::File::open(path)?)
}

/// A stream after [`sniff`] looked at its first bytes: those bytes, then the rest.
pub type Sniffed<R> = Chain<Cursor<Vec<u8>>, R>;

/// What a stream is, from its first bytes, past an ID3v2 tag before a FLAC: its kind, and the
/// stream to read it from (a WAV's from its start; a FLAC's from `fLaC`).
pub fn sniff<R: Read>(mut r: R) -> std::io::Result<(Option<Kind>, Sniffed<R>)> {
    let mut head = vec![0u8; HEAD];
    let n = read_up_to(&mut r, &mut head)?;
    head.truncate(n);
    if let Some(tag) = id3v2_len(&head) {
        std::io::copy(&mut (&mut r).take(tag.saturating_sub(n as u64)), &mut std::io::sink())?;
        let mut after = vec![0u8; 4];
        let n = read_up_to(&mut r, &mut after)?;
        after.truncate(n);
        let k = (after == b"fLaC").then_some(Kind::Flac);
        return Ok((k, Cursor::new(after).chain(r)));
    }
    Ok((kind(&head), Cursor::new(head).chain(r)))
}

pub(crate) fn read_up_to(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// The most bytes of samples a WAV holds: its sizes are 32-bit, less room for its header.
pub const WAV_BYTES: u64 = u32::MAX as u64 - 4096;

/// The most samples (frames × channels) one whole decode may make (FMT-24): 2^27, about 23 minutes
/// of stereo at 48 kHz, 512 MiB as the engine holds it (32-bit floats). A recording longer than
/// that waits for streaming (gaps #22).
pub const WHOLE: u64 = 1 << 27;

/// The most samples a pack's audio files may hold in all (FMT-24, PACK-12): 2^28, 1 GiB as the
/// engine holds them. Std's piano (the lite Salamander grand) holds 102,024,134.
pub const PACK: u64 = 1 << 28;

/// Why a file isn't decoded whole: it holds more samples than [`WHOLE`] (FMT-24).
#[derive(Debug)]
pub struct TooLong {
    pub samples: u64,
}

impl std::fmt::Display for TooLong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "it holds {} samples (frames × channels), more than music2 decodes whole ({WHOLE}, about 23 minutes of stereo at 48 kHz): \
             cut it shorter or into parts; longer recordings wait for music2 to stream them from the disk",
            self.samples
        )
    }
}

impl std::error::Error for TooLong {}

/// What a file's header says, read before a sample of it is decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub kind: Kind,
    pub channels: u16,
    pub rate: u32,
    /// Bits in a sample, as stored (32 for a float WAV).
    pub bits: u16,
    pub frames: u64,
}

impl Header {
    /// Its samples: frames × channels.
    pub fn samples(&self) -> u64 {
        self.frames.saturating_mul(self.channels as u64)
    }
}

/// Whether a file whose header is `h` may be decoded whole: held to [`WHOLE`] (FMT-24).
pub fn budget(h: &Header) -> Result<()> {
    match h.samples() {
        n if n > WHOLE => Err(TooLong { samples: n }.into()),
        _ => Ok(()),
    }
}

/// What the header of the WAV or FLAC file at `path` says (FMT-24): no sample is decoded.
pub fn header_of(path: &Path) -> Result<Header> {
    match kind_of(path)? {
        Some(Kind::Wav) => {
            let r = hound::WavReader::open(path)?;
            let spec = r.spec();
            let frames = r.len() as u64 / spec.channels.max(1) as u64;
            Ok(Header { kind: Kind::Wav, channels: spec.channels, rate: spec.sample_rate, bits: spec.bits_per_sample, frames })
        }
        Some(Kind::Flac) => Ok(Flac::new(std::fs::File::open(path)?)?.header()),
        None => bail!("it isn't a WAV or FLAC file"),
    }
}

/// What an integer sample of `bits` bits is multiplied by to play: `1 / 2^(bits − 1)`, a WAV's
/// scale and a FLAC's, so a full-scale number is ±1.
pub fn scale(bits: u16) -> f32 {
    1.0 / (1u64 << (bits - 1)) as f32
}

/// A float WAV's sample as music2 plays it: one that isn't a number (NaN), or is infinite, is 0
/// (FMT-24), so one in a file can't spread through a kernel and silence a song. Whole decodes and
/// reads in pieces ([`crate::stream::Wav::read`]) both pass every float sample through it.
pub fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

/// Decode the WAV or FLAC file at `path` whole (integer or float, any channels; past the first two
/// dropped), at its own rate: one whose header says more than [`WHOLE`] samples is refused before
/// a sample is decoded ([`TooLong`]).
pub fn load(path: &Path) -> Result<Asset> {
    match kind_of(path).with_context(|| format!("opening {}", path.display()))? {
        Some(Kind::Wav) => load_wav(hound::WavReader::open(path).with_context(|| format!("opening {}", path.display()))?, path),
        Some(Kind::Flac) => load_flac(path),
        None => bail!("{} isn't a WAV or FLAC file", path.display()),
    }
}

/// [`load`] of the file at `path` as `reads` reads it: from the disk, or from the bytes given
/// ([`crate::files`]), decoded by the same code to the same bits; one given as a web bundle's cut, as
/// [`load_cut`] decodes it.
pub(crate) fn load_from(reads: &Reads, path: &Path) -> Result<Asset> {
    match reads.files(path) {
        None => load(path),
        Some(files) => load_given(files, path),
    }
}

/// [`load`] of the file at `path` among the bytes `files` were given; one given as a web bundle's
/// cut, as [`load_cut`] decodes it.
pub(crate) fn load_given(files: &Files, path: &Path) -> Result<Asset> {
    let bytes = files.bytes(path).with_context(|| format!("opening {}", path.display()))?;
    // A web bundle's cut of a recording (WEB-56): its first part, as its manifest says.
    if let Some(cut) = files.cut_of(path) {
        return load_cut(bytes, cut, path);
    }
    match kind_of_opened(&Opened::Bytes(bytes.clone())).with_context(|| format!("opening {}", path.display()))? {
        Some(Kind::Wav) => {
            load_wav(hound::WavReader::new(Cursor::new(bytes)).with_context(|| format!("opening {}", path.display()))?, path)
        }
        Some(Kind::Flac) => flac_whole(Cursor::new(bytes), path),
        None => bail!("{} isn't a WAV or FLAC file", path.display()),
    }
}

/// A recording a web bundle holds only the first part of (WEB-55, WEB-56), as its manifest says it:
/// its whole length in frames, its rate and channels, and the frames the bundle holds of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cut {
    pub frames: u64,
    pub rate: u32,
    pub channels: u16,
    pub kept: u64,
}

/// Where to cut the WAV or FLAC file `bytes` so that it holds its first `reach` frames at least
/// (WEB-55): how many of its first bytes, and how many frames they hold. A WAV's to the end of its
/// sample frame `reach`; a FLAC's to the end of the FLAC frame that holds it (each FLAC frame decodes
/// alone, so they are the file's own); for `reach` 0, its header alone, to its first audio frame.
/// None when the cut would hold every frame: the whole file. Nothing is decoded.
pub fn cut(bytes: &[u8], reach: u64) -> Result<Option<(usize, u64)>> {
    match kind_of_opened(&Opened::Bytes(Arc::from(bytes)))? {
        Some(Kind::Wav) => {
            let w = wav_data(bytes)?;
            if reach >= w.frames {
                return Ok(None);
            }
            Ok(Some((w.start + (reach * w.align) as usize, reach)))
        }
        Some(Kind::Flac) => flac_cut(bytes, reach),
        None => bail!("it isn't a WAV or FLAC file"),
    }
}

/// Where a WAV's samples are: the first byte of its `data` chunk's, its sample frames (as its chunk's
/// size says) and the bytes of one (its `fmt ` chunk's block align).
struct WavData {
    start: usize,
    frames: u64,
    align: u64,
}

/// [`WavData`] of the WAV `bytes`, from its chunks: `RIFF`, `WAVE`, then each chunk's id and size
/// (an odd one padded to even), its `fmt ` chunk before its `data` chunk.
fn wav_data(bytes: &[u8]) -> Result<WavData> {
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u64);
    let u32_at = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u64);
    let (mut at, mut align) = (12usize, None);
    loop {
        let (Some(id), Some(size)) = (bytes.get(at..at + 4), u32_at(at + 4)) else { bail!("its header is damaged: it has no data chunk") };
        if id == b"fmt " {
            align = u16_at(at + 20).filter(|&a| a > 0);
        }
        if id == b"data" {
            let align = align.ok_or_else(|| anyhow::anyhow!("its header is damaged: its data comes before its format"))?;
            return Ok(WavData { start: at + 8, frames: size / align, align });
        }
        at = at.checked_add(8 + size as usize + (size as usize & 1)).ok_or_else(|| anyhow::anyhow!("its header is damaged"))?;
    }
}

/// [`cut`] of a FLAC: from its first audio frame ([`flac_start`]), frame after frame
/// ([`flac_end`]), until the one that holds frame `reach - 1` ends.
fn flac_cut(bytes: &[u8], reach: u64) -> Result<Option<(usize, u64)>> {
    let (mut at, total) = flac_start(bytes)?;
    if reach >= total {
        return Ok(None);
    }
    if reach == 0 {
        return Ok(Some((at, 0)));
    }
    let (mut done, mut number) = (0u64, 0u64);
    let mut frame = flac_frame(bytes, at, None).ok_or_else(|| anyhow::anyhow!("it is damaged: no audio frame where its header ends"))?;
    loop {
        let next = if frame.variable { done + frame.block } else { number + 1 };
        let end = flac_end(bytes, at, &frame, next);
        done += frame.block;
        // Its last frame, or one whose end can't be found: the whole file.
        let Some(end) = end.filter(|&e| e < bytes.len() && done < total) else { return Ok(None) };
        if done >= reach {
            return Ok(Some((end, done)));
        }
        (at, number) = (end, number + 1);
        frame = flac_frame(bytes, at, Some(next)).expect("found by flac_end");
    }
}

/// Where the FLAC `bytes`' first audio frame starts, past an ID3v2 tag, `fLaC` and its metadata
/// blocks, and the frames its header says it holds.
fn flac_start(bytes: &[u8]) -> Result<(usize, u64)> {
    let start = id3v2_len(bytes).unwrap_or(0) as usize;
    let info = bytes.get(start + 8..start + 42).ok_or_else(|| anyhow::anyhow!("its header is damaged"))?;
    let total = (u64::from(info[13] & 0x0F) << 32) | u64::from(u32::from_be_bytes([info[14], info[15], info[16], info[17]]));
    let mut at = start + 4;
    loop {
        let head = bytes.get(at..at + 4).ok_or_else(|| anyhow::anyhow!("its header is damaged"))?;
        at += 4 + u32::from_be_bytes([0, head[1], head[2], head[3]]) as usize;
        if head[0] & 0x80 != 0 {
            return Ok((at, total));
        }
    }
}

/// Where the FLAC frame `frame` that starts at `at` in `bytes` ends: where the next frame's header
/// is (its number `next`), the bytes since `at` checked by the frame's CRC-16; or the end of the
/// bytes, when its CRC-16 holds there. None when neither is found.
fn flac_end(bytes: &[u8], at: usize, frame: &FrameHead, next: u64) -> Option<usize> {
    let mut crc = 0u16;
    for (i, &b) in bytes.iter().enumerate().skip(at) {
        if i > at + frame.head && crc == 0 && b == 0xFF && flac_frame(bytes, i, Some(next)).is_some() {
            return Some(i);
        }
        crc = (crc << 8) ^ CRC16[((crc >> 8) as u8 ^ b) as usize];
    }
    (crc == 0 && bytes.len() > at + frame.head).then_some(bytes.len())
}

/// Whether the FLAC `bytes` end at the end of an audio frame, every frame found and checked as
/// [`cut`] finds them, and how many frames they hold.
fn flac_whole_frames(bytes: &[u8]) -> Option<u64> {
    let (mut at, _) = flac_start(bytes).ok()?;
    let (mut done, mut number, mut expect) = (0u64, 0u64, None);
    while at < bytes.len() {
        let frame = flac_frame(bytes, at, expect)?;
        let next = if frame.variable { done + frame.block } else { number + 1 };
        at = flac_end(bytes, at, &frame, next)?;
        (done, number, expect) = (done + frame.block, number + 1, Some(next));
    }
    (at == bytes.len()).then_some(done)
}

/// A FLAC frame's header, as [`flac_frame`] reads it: its bytes, its samples, and whether its
/// number is its first sample's (variable block sizes) or its own.
struct FrameHead {
    head: usize,
    block: u64,
    variable: bool,
}

/// The FLAC frame header at `at` in `bytes`, when one is there: its sync code, values none of which
/// is reserved, its CRC-8, and, when `number` is given, that number (its own, or its first
/// sample's).
fn flac_frame(bytes: &[u8], at: usize, number: Option<u64>) -> Option<FrameHead> {
    let b = bytes.get(at..)?;
    if b.len() < 6 || b[0] != 0xFF || b[1] & 0xFE != 0xF8 {
        return None;
    }
    let (size, rate, assign, bits) = (b[2] >> 4, b[2] & 0x0F, b[3] >> 4, (b[3] >> 1) & 7);
    if size == 0 || rate == 15 || assign > 10 || bits == 3 || b[3] & 1 != 0 {
        return None;
    }
    // Its number, UTF-8's way: one byte, or a first byte with as many high bits set as it has bytes.
    let ones = b[4].leading_ones() as usize;
    let n = match ones {
        0 => 1,
        2..=7 => ones,
        _ => return None,
    };
    let mut value = u64::from(b[4] & (0x7Fu16 >> ones) as u8);
    for &c in b.get(5..4 + n)? {
        if c & 0xC0 != 0x80 {
            return None;
        }
        value = (value << 6) | u64::from(c & 0x3F);
    }
    let mut i = 4 + n;
    let block = match size {
        1 => 192,
        2..=5 => 576 << (size - 2),
        6 => {
            i += 1;
            u64::from(*b.get(i - 1)?) + 1
        }
        7 => {
            i += 2;
            u64::from(u16::from_be_bytes([*b.get(i - 2)?, *b.get(i - 1)?])) + 1
        }
        _ => 256 << (size - 8),
    };
    i += match rate {
        12 => 1,
        13 | 14 => 2,
        _ => 0,
    };
    let crc = b.get(..i)?.iter().fold(0u8, |c, &x| CRC8[(c ^ x) as usize]);
    if *b.get(i)? != crc || number.is_some_and(|n| n != value) {
        return None;
    }
    Some(FrameHead { head: i + 1, block, variable: b[1] & 1 == 1 })
}

/// FLAC's CRC-8 (polynomial x^8 + x^2 + x + 1, from 0), a byte at a time.
const CRC8: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u8;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x80 != 0 { (c << 1) ^ 0x07 } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

/// FLAC's CRC-16 (polynomial x^16 + x^15 + x^2 + 1, from 0), a byte at a time: over a frame and
/// its own CRC-16, it is 0.
const CRC16: [u16; 256] = {
    let mut t = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u16) << 8;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x8005 } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

/// A web bundle's cut of a recording (WEB-56), `bytes`, `name` naming it in an error's words: its
/// header must say the frames, rate and channels `cut` says, and its bytes hold exactly `cut.kept`
/// frames and end there (a FLAC at the end of a frame, a WAV at the end of a sample frame). Decoded
/// as [`load`] decodes the whole file, to the same bits, and held to the same budget; its length is
/// the whole file's, so a kernel plays it as the whole one. Anything else is damaged.
pub fn load_cut(bytes: Arc<[u8]>, cut: Cut, name: &Path) -> Result<Asset> {
    let reading = || format!("reading {}", name.display());
    let damaged =
        |why: String| anyhow::anyhow!("it is damaged: {why}, where its web bundle says it holds {} of {} frames", cut.kept, cut.frames);
    let said = |h: Header| -> Result<()> {
        match (h.frames, h.rate, h.channels) == (cut.frames, cut.rate, cut.channels) && cut.kept < cut.frames {
            true => budget(&h),
            false => Err(damaged(format!("its header says {} frames, {} Hz, {} channels", h.frames, h.rate, h.channels))),
        }
    };
    let keep = (cut.channels as usize).min(2);
    let asset = match kind_of_opened(&Opened::Bytes(bytes.clone())).with_context(reading)? {
        Some(Kind::Wav) => {
            let w = wav_data(&bytes).with_context(reading)?;
            let r = hound::WavReader::new(Cursor::new(bytes.clone())).with_context(reading)?;
            let spec = r.spec();
            let h =
                Header { kind: Kind::Wav, channels: spec.channels, rate: spec.sample_rate, bits: spec.bits_per_sample, frames: w.frames };
            said(h).with_context(reading)?;
            let held = (bytes.len() - w.start.min(bytes.len())) as u64;
            if held != cut.kept * w.align {
                return Err(damaged(format!("it holds {held} bytes of samples, not {}", cut.kept * w.align))).with_context(reading);
            }
            let ch = spec.channels.max(1) as usize;
            let n = cut.kept as usize * ch;
            let rate = spec.sample_rate as f64;
            match spec.sample_format {
                hound::SampleFormat::Float => floats(r.into_samples::<f32>().take(n), ch, keep, cut.kept, rate),
                hound::SampleFormat::Int if spec.bits_per_sample <= 16 => {
                    deal(r.into_samples::<i32>().take(n).map(|s| s.map(|v| v as i16)), ch, keep, cut.kept)
                        .map(|c| Asset::ints(boxed(c), spec.bits_per_sample, rate))
                }
                hound::SampleFormat::Int => {
                    let scale = scale(spec.bits_per_sample);
                    deal(r.into_samples::<i32>().take(n).map(|s| s.map(|v| v as f32 * scale)), ch, keep, cut.kept)
                        .map(|c| Asset::new(c, rate))
                }
            }
            .map_err(|e| damaged(e.to_string()))
            .with_context(reading)?
        }
        Some(Kind::Flac) => {
            let mut f = Flac::new(Cursor::new(bytes.clone())).with_context(reading)?;
            said(f.header()).with_context(reading)?;
            let rate = f.rate as f64;
            match f.bits <= 16 {
                true => {
                    Asset::ints(boxed(flac_cut_samples::<i16>(&mut f, &bytes, cut, keep, &damaged).with_context(reading)?), f.bits, rate)
                }
                false => Asset::new(flac_cut_samples::<f32>(&mut f, &bytes, cut, keep, &damaged).with_context(reading)?, rate),
            }
        }
        None => bail!("{} isn't a WAV or FLAC file", name.display()),
    };
    Ok(asset.cut(cut.frames as usize))
}

/// The samples of a web bundle's cut of a FLAC, `f` reading its `bytes`, its first `keep`
/// channels, as `T`: exactly `cut.kept` frames, ending where its bytes end; else damaged, in
/// `damaged`'s words.
fn flac_cut_samples<T: Sample>(
    f: &mut Flac<Cursor<Arc<[u8]>>>,
    bytes: &[u8],
    cut: Cut,
    keep: usize,
    damaged: &dyn Fn(String) -> anyhow::Error,
) -> Result<Vec<Vec<T>>> {
    let (scale, top) = (scale(f.bits), 1i32 << (f.bits - 1));
    let mut channels = room::<T>(keep, cut.kept);
    let mut buf = vec![];
    let mut done = 0u64;
    loop {
        let block = f.reader.blocks().read_next_or_eof(buf).map_err(|e| damaged(claxon_said(e, "a frame of it is damaged").to_string()));
        let Some(block) = block? else { break };
        let n = block.duration() as u64;
        if block.channels() != cut.channels as u32 || done + n > cut.kept {
            return Err(damaged(format!("it holds a frame past {done} frames")));
        }
        for (c, o) in channels.iter_mut().enumerate() {
            let samples = block.channel(c as u32);
            if samples.iter().any(|&v| v < -top || v >= top) {
                return Err(damaged(format!("a sample is outside its {} bits", f.bits)));
            }
            o.extend(samples.iter().map(|&v| T::of(v, scale)));
        }
        done += n;
        buf = block.into_buffer();
    }
    // Its bytes end where its last frame does: nothing after it.
    if done != cut.kept || flac_whole_frames(bytes) != Some(done) {
        return Err(damaged(format!("it holds {done} frames and doesn't end where its last frame does")));
    }
    Ok(channels)
}

/// How a decoded sample is held (ABI-2): a file's integer of 16 bits or fewer as itself; any other
/// as its float, scaled as [`scale`] says.
trait Sample: Copy {
    fn of(v: i32, scale: f32) -> Self;
}

impl Sample for i16 {
    fn of(v: i32, _: f32) -> i16 {
        v as i16
    }
}

impl Sample for f32 {
    fn of(v: i32, scale: f32) -> f32 {
        v as f32 * scale
    }
}

/// Frames a decode makes room for before it starts, at most, of the length its header says: a
/// header can say any length in a few bytes (a FLAC of silence), so one longer grows as it decodes.
const ROOM: u64 = 1 << 20;

/// `keep` channels with room for the `frames` a header says, [`ROOM`] at most.
fn room<T>(keep: usize, frames: u64) -> Vec<Vec<T>> {
    (0..keep).map(|_| Vec::with_capacity(frames.min(ROOM) as usize)).collect()
}

/// Channels held in memory as big as their frames.
fn boxed<T>(channels: Vec<Vec<T>>) -> Vec<Box<[T]>> {
    channels.into_iter().map(Vec::into_boxed_slice).collect()
}

/// `samples`, interleaved in `ch` channels, dealt into their first `keep`, with room for the
/// `frames` a header says.
fn deal<T, E>(samples: impl Iterator<Item = Result<T, E>>, ch: usize, keep: usize, frames: u64) -> Result<Vec<Vec<T>>, E> {
    let mut out = room::<T>(keep, frames);
    for (i, s) in samples.enumerate() {
        let s = s?;
        if let Some(o) = out.get_mut(i % ch) {
            o.push(s);
        }
    }
    Ok(out)
}

/// A float WAV's `samples`, dealt as [`deal`] does, each [`finite`]; and how many of those kept
/// weren't.
fn floats<E>(samples: impl Iterator<Item = Result<f32, E>>, ch: usize, keep: usize, frames: u64, rate: f64) -> Result<Asset, E> {
    let mut odd = 0;
    let each = samples.enumerate().map(|(i, s)| {
        s.map(|x| {
            odd += u64::from(!x.is_finite() && i % ch < keep);
            finite(x)
        })
    });
    let kept = deal(each, ch, keep, frames)?;
    Ok(Asset::new(kept, rate).with_not_numbers(odd))
}

/// A WAV or FLAC file given as its `bytes` (a download: `m2 check-address`, GAME-86), its header
/// and its samples decoded whole by the code that decodes [`load`]'s, to the same bits, held to the
/// same budget; `name` names it in the words of an error.
pub fn load_bytes(bytes: Arc<[u8]>, name: &Path) -> Result<(Header, Asset)> {
    let opening = || format!("opening {}", name.display());
    match kind_of_opened(&Opened::Bytes(bytes.clone())).with_context(opening)? {
        Some(Kind::Wav) => {
            let r = hound::WavReader::new(Cursor::new(bytes)).with_context(opening)?;
            let spec = r.spec();
            let frames = r.len() as u64 / spec.channels.max(1) as u64;
            let h = Header { kind: Kind::Wav, channels: spec.channels, rate: spec.sample_rate, bits: spec.bits_per_sample, frames };
            Ok((h, load_wav(r, name)?))
        }
        Some(Kind::Flac) => {
            let h = Flac::new(Cursor::new(bytes.clone())).with_context(opening)?.header();
            Ok((h, flac_whole(Cursor::new(bytes), name)?))
        }
        None => bail!("{} isn't a WAV or FLAC file", name.display()),
    }
}

/// The WAV `r` reads, the file at `path`, decoded whole (see [`load`]).
fn load_wav<R: Read>(mut r: hound::WavReader<R>, path: &Path) -> Result<Asset> {
    let spec = r.spec();
    let ch = spec.channels.max(1) as usize;
    let frames = r.len() as u64 / ch as u64;
    let h = Header { kind: Kind::Wav, channels: spec.channels, rate: spec.sample_rate, bits: spec.bits_per_sample, frames };
    budget(&h).with_context(|| format!("reading {}", path.display()))?;
    let (keep, rate, bits) = (ch.min(2), spec.sample_rate as f64, spec.bits_per_sample);
    Ok(match spec.sample_format {
        hound::SampleFormat::Float => floats(r.samples::<f32>(), ch, keep, frames, rate)?,
        hound::SampleFormat::Int if bits <= 16 => {
            Asset::ints(boxed(deal(r.samples::<i32>().map(|s| s.map(|v| v as i16)), ch, keep, frames)?), bits, rate)
        }
        hound::SampleFormat::Int => {
            let scale = scale(bits);
            Asset::new(deal(r.samples::<i32>().map(|s| s.map(|v| v as f32 * scale)), ch, keep, frames)?, rate)
        }
    })
}

/// A FLAC's stream as claxon is given it: its Vorbis comment and application blocks read as padding,
/// which claxon passes over. music2 reads neither, and claxon refuses a comment that isn't UTF-8,
/// as older taggers write them (review F4).
struct Meta<R> {
    inner: R,
    at: u64,
    /// Where the next metadata block's header starts; none once the last block began.
    next: Option<u64>,
    /// A block header read and changed, still to give.
    pending: Vec<u8>,
}

impl<R: Read> Read for Meta<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pending.is_empty()
            && let Some(next) = self.next.filter(|&n| n == self.at)
        {
            let mut h = [0u8; 4];
            let n = read_up_to(&mut self.inner, &mut h)?;
            if n == 4 {
                let (last, kind) = (h[0] & 0x80, h[0] & 0x7F);
                if kind == 2 || kind == 4 {
                    h[0] = last | 1;
                }
                let len = u32::from_be_bytes([0, h[1], h[2], h[3]]) as u64;
                self.next = (last == 0).then_some(next + 4 + len);
            } else {
                self.next = None;
            }
            self.pending = h[..n].to_vec();
        }
        if !self.pending.is_empty() {
            let n = buf.len().min(self.pending.len());
            buf[..n].copy_from_slice(&self.pending[..n]);
            self.pending.drain(..n);
            self.at += n as u64;
            return Ok(n);
        }
        let most = match self.next {
            Some(next) => buf.len().min((next - self.at) as usize),
            None => buf.len(),
        };
        let n = self.inner.read(&mut buf[..most])?;
        self.at += n as u64;
        Ok(n)
    }
}

/// claxon's error in music2's words: a part of FLAC it doesn't decode is just that; anything else
/// is a damaged file.
fn claxon_said(e: claxon::Error, damaged: &str) -> anyhow::Error {
    match e {
        claxon::Error::Unsupported(what) => anyhow::anyhow!("it uses a part of FLAC that music2 can't decode yet ({what})"),
        claxon::Error::IoError(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => anyhow::anyhow!("it is cut short ({e})"),
        claxon::Error::IoError(e) => anyhow::Error::new(e),
        e => anyhow::anyhow!("{damaged} ({e})"),
    }
}

/// A FLAC read from its start to its end, a block at a time: its header checked when it is opened,
/// each block as it is decoded. It ends at the frames its header says: what follows (an ID3v1 tag)
/// is no audio.
pub struct Flac<R: Read> {
    reader: claxon::FlacReader<Meta<Sniffed<R>>>,
    pub channels: u16,
    pub rate: u32,
    pub bits: u16,
    /// Frames, as its header says: what it must hold.
    pub frames: u64,
    /// Frames decoded so far.
    done: u64,
    /// The last block's buffer, kept for the next.
    buf: Vec<i32>,
}

impl<R: Read> Flac<R> {
    /// Read the FLAC's header from `r` (past an ID3v2 tag before it), and check it (FMT-24): 8, 16
    /// or 24 bits in a sample, its length said, and no more samples than a WAV holds. Why not, in
    /// words.
    pub fn new(r: R) -> Result<Flac<R>> {
        let (_, r) = sniff(r)?;
        let meta = Meta { inner: r, at: 0, next: Some(4), pending: vec![] };
        let opts = claxon::FlacReaderOptions { metadata_only: false, read_vorbis_comment: false };
        let reader = claxon::FlacReader::new_ext(meta, opts).map_err(|e| claxon_said(e, "its header is damaged"))?;
        let info = reader.streaminfo();
        let bits = info.bits_per_sample;
        if !matches!(bits, 8 | 16 | 24) {
            bail!("it has {bits} bits in each sample: music2 reads FLAC files of 8, 16 or 24 bits");
        }
        let Some(frames) = info.samples else { bail!("its header doesn't say how long it is, which music2 needs to read a FLAC") };
        let bytes = frames.saturating_mul(info.channels as u64).saturating_mul(bits as u64 / 8);
        if bytes > WAV_BYTES {
            bail!("it is too long: as a WAV it would be over 4 GiB, more than a WAV can hold");
        }
        Ok(Flac { reader, channels: info.channels as u16, rate: info.sample_rate, bits: bits as u16, frames, done: 0, buf: vec![] })
    }

    /// What its header says.
    pub fn header(&self) -> Header {
        Header { kind: Kind::Flac, channels: self.channels, rate: self.rate, bits: self.bits, frames: self.frames }
    }

    /// The next block's samples into `out`, one list for each channel (each cleared first): how many
    /// frames, 0 at the end: once the frames its header says are read, or the stream ends. One
    /// that ends before them, a block past them or with other channels, or a sample outside its
    /// bits is damaged: refused, never played.
    pub fn next(&mut self, out: &mut Vec<Vec<i32>>) -> Result<usize> {
        if self.done == self.frames {
            return Ok(0);
        }
        let buf = std::mem::take(&mut self.buf);
        let block = self.reader.blocks().read_next_or_eof(buf).map_err(|e| claxon_said(e, "it is damaged"))?;
        let Some(block) = block else {
            bail!("it is cut short: it holds {} of the {} frames its header says", self.done, self.frames);
        };
        if block.channels() != self.channels as u32 {
            bail!("it is damaged: a block of it has {} channels, not {}", block.channels(), self.channels);
        }
        let n = block.duration() as usize;
        self.done += n as u64;
        if self.done > self.frames {
            bail!("it is damaged: it holds more samples than its header says");
        }
        let top = 1i32 << (self.bits - 1);
        out.resize_with(self.channels as usize, Vec::new);
        for (c, o) in out.iter_mut().enumerate() {
            let samples = block.channel(c as u32);
            if samples.iter().any(|&v| v < -top || v >= top) {
                bail!("it is damaged: a sample is outside its {} bits", self.bits);
            }
            o.clear();
            o.extend_from_slice(samples);
        }
        self.buf = block.into_buffer();
        Ok(n)
    }

    /// The stream it was read from, past what it read (a tag after the frames, still to read).
    pub fn into_inner(self) -> R {
        self.reader.into_inner().inner.into_inner().1
    }
}

fn load_flac(path: &Path) -> Result<Asset> {
    let file = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    flac_whole(file, path)
}

/// The FLAC `r` reads, the file at `path`, decoded whole (see [`load`]).
fn flac_whole<R: Read>(r: R, path: &Path) -> Result<Asset> {
    let mut f = Flac::new(r).with_context(|| format!("reading {}", path.display()))?;
    budget(&f.header()).with_context(|| format!("reading {}", path.display()))?;
    let rate = f.rate as f64;
    Ok(match f.bits <= 16 {
        true => Asset::ints(boxed(flac_samples::<i16, R>(&mut f, path)?), f.bits, rate),
        false => Asset::new(flac_samples::<f32, R>(&mut f, path)?, rate),
    })
}

/// Every sample of the FLAC `f` reads, the file at `path`, its first two channels, as `T`: room
/// made for what its header says, [`ROOM`] at most, never more on the header's word alone.
fn flac_samples<T: Sample, R: Read>(f: &mut Flac<R>, path: &Path) -> Result<Vec<Vec<T>>> {
    let scale = scale(f.bits);
    let mut channels = room::<T>((f.channels as usize).min(2), f.frames);
    let mut block = vec![];
    while f.next(&mut block).with_context(|| format!("reading {}", path.display()))? > 0 {
        for (c, b) in channels.iter_mut().zip(&block) {
            c.extend(b.iter().map(|&v| T::of(v, scale)));
        }
    }
    Ok(channels)
}

/// An audio file read from its start to its end, a block at a time, that comes into a song as the
/// WAV of its samples ([`write_wav`]): a [`Flac`] or an [`crate::aiff::Aiff`].
pub trait Blocks {
    /// The stream it is read from.
    type From;
    /// The WAV its samples make: its channels, its rate, its bits.
    fn spec(&self) -> hound::WavSpec;
    /// Frames, as its header says: what it must hold.
    fn frames(&self) -> u64;
    /// The next block's samples into `out`, one list for each channel (each cleared first): how
    /// many frames, 0 at the end.
    fn next(&mut self, out: &mut Vec<Vec<i32>>) -> Result<usize>;
    /// The stream it was read from, past what it read.
    fn into_inner(self) -> Self::From;
}

impl<R: Read> Blocks for Flac<R> {
    type From = R;

    fn spec(&self) -> hound::WavSpec {
        let Flac { channels, rate: sample_rate, bits: bits_per_sample, .. } = *self;
        hound::WavSpec { channels, sample_rate, bits_per_sample, sample_format: hound::SampleFormat::Int }
    }

    fn frames(&self) -> u64 {
        self.frames
    }

    fn next(&mut self, out: &mut Vec<Vec<i32>>) -> Result<usize> {
        Flac::next(self, out)
    }

    fn into_inner(self) -> R {
        Flac::into_inner(self)
    }
}

/// Write `from` to `out` as the WAV of its samples (FMT-24): its channels, its rate and its bits
/// (8 → 8, 16 → 16, 24 → 24, an AIFF's 32 → 32), so the WAV decodes to a FLAC's very bits. `out` is
/// finished, not pushed to the disk. `from` is given back, read to its last frame.
pub fn write_wav<B: Blocks, W: Write + Seek>(mut from: B, out: W) -> Result<B> {
    let mut w = hound::WavWriter::new(out, from.spec())?;
    let mut block = vec![];
    loop {
        let n = from.next(&mut block)?;
        if n == 0 {
            break;
        }
        for i in 0..n {
            for c in &block {
                w.write_sample(c[i])?;
            }
        }
    }
    w.finalize()?;
    Ok(from)
}
