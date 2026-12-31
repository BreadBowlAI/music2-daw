//! An AIFF read as it comes into a song (FMT-24): Apple's file of plain samples, `.aif`, `.aiff`
//! or `.aifc`, told by its first bytes ([`is`]). [`Aiff`] reads one from its start to its end, a
//! block at a time, and [`crate::decode::write_wav`] writes the WAV of its samples, as it does for
//! a FLAC. Nothing plays one: the kinds music2 plays are [`crate::decode::Kind`]'s.
//!
//! The file is chunks, each four letters, a size and its bytes, its numbers written with their
//! first byte the biggest: `COMM`, the header; `SSND`, the sound; and others, passed over. They
//! stand in one more, `FORM`, whose size says where the file ends. An AIFF-C's header also names
//! how its samples are written, by four letters.

use std::io::{Read, Take};

use anyhow::{Error, Result, anyhow, bail};

use crate::decode::{Blocks, HEAD, WAV_BYTES, read_up_to};

/// The most channels one may have: more than any recording has, and few enough for a WAV's header.
const CHANNELS: u16 = 64;
/// Bytes read at a time.
const BLOCK: usize = 64 << 10;
/// What music2 reads, as a refusal says it.
const READS: &str = "music2 reads AIFF files of whole numbers (8, 16, 24 or 32 bits)";

/// Whether a file whose first bytes are `head` is an AIFF: `FORM`, then `AIFF` or `AIFC` at byte 8.
pub fn is(head: &[u8]) -> bool {
    head.len() >= HEAD && &head[..4] == b"FORM" && matches!(&head[8..12], b"AIFF" | b"AIFC")
}

/// What the header chunk says.
#[derive(Clone, Copy)]
struct Said {
    channels: u16,
    rate: u32,
    bits: u16,
    frames: u64,
    /// Each sample's first byte is the smallest (`sowt`).
    little: bool,
}

/// An AIFF at its first frame: its header checked when it is opened, each block as it is read. It
/// ends at the frames its header says: what follows (names, markers) is no audio.
pub struct Aiff<R: Read> {
    /// The file, up to the end it says it has.
    r: Take<R>,
    said: Said,
    /// Bytes of the sound chunk not read yet.
    left: u64,
    /// Frames read so far.
    done: u64,
    /// The last block's bytes, kept for the next.
    buf: Vec<u8>,
}

impl<R: Read> Aiff<R> {
    /// Read the AIFF `r` up to its first frame, and check its header (FMT-24): whole numbers of 8,
    /// 16, 24 or 32 bits, and no more of them than a WAV holds. Why not, in words.
    pub fn new(mut r: R) -> Result<Aiff<R>> {
        let mut head = [0; HEAD];
        if read_up_to(&mut r, &mut head)? < HEAD || !is(&head) {
            bail!("it isn't an AIFF file");
        }
        // The end it says it has: its size counts what follows its first 8 bytes, 4 of them read by
        // now. What stands past that is no part of it: never read as a chunk or a sample.
        let size = u32::from_be_bytes([head[4], head[5], head[6], head[7]]) as u64;
        let mut r = r.take(size.saturating_sub(4));
        let mut said: Option<Said> = None;
        loop {
            let mut next = [0; 8];
            if read_up_to(&mut r, &mut next)? < next.len() {
                match said {
                    // It may leave out its sound chunk when it has no sound.
                    Some(said) if said.frames == 0 => return Ok(Aiff { r, said, left: 0, done: 0, buf: vec![] }),
                    Some(_) => return Err(ends_before(&mut r, "sound")),
                    None => return Err(ends_before(&mut r, "header")),
                }
            }
            let size = u32::from_be_bytes([next[4], next[5], next[6], next[7]]) as u64;
            // A chunk of an odd size has one more byte, that makes it even.
            let whole = size + size % 2;
            match (&next[..4], said) {
                (b"COMM", None) => said = Some(header(&mut r, &head[8..] == b"AIFC", size, whole)?),
                (b"COMM", Some(_)) => bail!("it is damaged: it has two headers"),
                (b"SSND", None) => bail!("it has no header before its sound, which music2 needs to read it"),
                (b"SSND", Some(said)) => {
                    // Bytes to pass over before the first frame, and a block's size, which only a
                    // disk's own layout needs.
                    let mut from = [0; 8];
                    let Some(left) = size.checked_sub(from.len() as u64) else { bail!("it is damaged: its sound chunk is too small") };
                    if size > r.limit() {
                        bail!("it is damaged: its sound chunk goes past the end the file says it has");
                    }
                    if read_up_to(&mut r, &mut from)? < from.len() {
                        bail!("it is cut short: it ends before its sound");
                    }
                    let skip = u32::from_be_bytes([from[0], from[1], from[2], from[3]]) as u64;
                    pass(&mut r, skip.min(left))?;
                    return Ok(Aiff { r, said, left: left.saturating_sub(skip), done: 0, buf: vec![] });
                }
                _ => pass(&mut r, whole)?,
            }
        }
    }
}

impl<R: Read> Blocks for Aiff<R> {
    type From = R;

    fn spec(&self) -> hound::WavSpec {
        let Said { channels, rate: sample_rate, bits: bits_per_sample, .. } = self.said;
        hound::WavSpec { channels, sample_rate, bits_per_sample, sample_format: hound::SampleFormat::Int }
    }

    fn frames(&self) -> u64 {
        self.said.frames
    }

    /// One that ends before the frames its header says is damaged: refused.
    fn next(&mut self, out: &mut Vec<Vec<i32>>) -> Result<usize> {
        let (channels, bytes) = (self.said.channels as usize, self.said.bits as usize / 8);
        let frame = channels * bytes;
        let frames = (self.said.frames - self.done).min((BLOCK / frame) as u64) as usize;
        self.buf.resize(frames * frame, 0);
        let there = self.left.min(self.buf.len() as u64) as usize;
        let got = read_up_to(&mut self.r, &mut self.buf[..there])?;
        self.left -= got as u64;
        if got < self.buf.len() {
            bail!("it is cut short: it holds {} of the {} frames its header says", self.done + (got / frame) as u64, self.said.frames);
        }
        self.done += frames as u64;
        out.resize_with(channels, Vec::new);
        for (c, o) in out.iter_mut().enumerate() {
            o.clear();
            o.extend(self.buf.chunks_exact(frame).map(|f| number(&f[c * bytes..][..bytes], self.said.little)));
        }
        Ok(frames)
    }

    fn into_inner(self) -> R {
        self.r.into_inner()
    }
}

/// Why the file has no `what`: its bytes end before it, or the end it says it has comes first, with
/// more bytes after that.
fn ends_before(r: &mut Take<impl Read>, what: &str) -> Error {
    match read_up_to(r.get_mut(), &mut [0]) {
        Ok(1) => anyhow!("it is damaged: it says it ends before its {what}"),
        Ok(_) => anyhow!("it is cut short: it ends before its {what}"),
        Err(e) => e.into(),
    }
}

/// The header chunk of `size` bytes (`whole` with the one that makes it even), read from `r` and
/// checked; `packed`, an AIFF-C's, which also says how its samples are written.
fn header(r: &mut Take<impl Read>, packed: bool, size: u64, whole: u64) -> Result<Said> {
    let mut b = [0; 22];
    let b = &mut b[..if packed { 22 } else { 18 }];
    if size < b.len() as u64 {
        bail!("its header is damaged: it is too small");
    }
    if read_up_to(r, b)? < b.len() {
        return Err(ends_before(r, "header"));
    }
    pass(r, whole - b.len() as u64)?;
    let little = match b.get(18..) {
        Some(b"sowt") => true,
        Some(b"" | b"NONE" | b"twos") | None => false,
        Some(b"fl32" | b"FL32") => bail!("its samples are 32-bit float: {READS}"),
        Some(b"fl64" | b"FL64") => bail!("its samples are 64-bit float: {READS}"),
        // As text in quotes: whatever the four letters are, a terminal shows them and does nothing.
        Some(other) => bail!("its samples are in a form music2 doesn't read ({:?}): {READS}", String::from_utf8_lossy(other)),
    };
    let channels = u16::from_be_bytes([b[0], b[1]]);
    let frames = u32::from_be_bytes([b[2], b[3], b[4], b[5]]) as u64;
    let bits = u16::from_be_bytes([b[6], b[7]]);
    if !matches!(bits, 8 | 16 | 24 | 32) {
        bail!("it has {bits} bits in each sample: music2 reads AIFF files of 8, 16, 24 or 32 bits");
    }
    if channels == 0 {
        bail!("its header is damaged: it says 0 channels");
    }
    if channels > CHANNELS {
        bail!("it has {channels} channels: music2 reads AIFF files of up to {CHANNELS}");
    }
    let Some(rate) = rate(u16::from_be_bytes([b[8], b[9]]), u64::from_be_bytes(b[10..18].try_into()?)) else {
        bail!("its header is damaged: it says no sample rate music2 can read");
    };
    if frames * channels as u64 * (bits as u64 / 8) > WAV_BYTES {
        bail!("it is too long: as a WAV it would be over 4 GiB, more than a WAV can hold");
    }
    Ok(Said { channels, rate, bits, frames, little })
}

/// The whole number of hertz nearest the 80-bit number of `power` (its sign the first bit) and
/// `number`: `number` × 2^(`power` − 16,383 − 63). None when it is nothing, less, in no valid form,
/// or more than a WAV's header holds.
fn rate(power: u16, number: u64) -> Option<u32> {
    // A valid `number` holds its own first 1. Without it these bits are no number (nothing, when
    // `power` is 0 too), not a smaller one.
    if number >> 63 == 0 {
        return None;
    }
    // The bits below the point: as `number` fills its 64, with fewer than 32 of them it is too
    // much, and with more than 64 under a half. A sign makes `power` far too big, and so does what
    // is endless or no number.
    let below = 16_383 + 63 - power as i32;
    let near = (32..=64).contains(&below).then(|| (number as u128 + (1u128 << (below - 1))) >> below)?;
    u32::try_from(near).ok().filter(|&r| r > 0)
}

/// The sample whose bytes are `b`: put in the top of 32 bits, then moved down, so it keeps its sign.
fn number(b: &[u8], little: bool) -> i32 {
    let mut top = [0; 4];
    for (i, t) in top[..b.len()].iter_mut().enumerate() {
        *t = b[if little { b.len() - 1 - i } else { i }];
    }
    i32::from_be_bytes(top) >> (32 - 8 * b.len())
}

/// Pass over the next `n` bytes of `r`, or what is left of it: what is read next finds it short.
fn pass(r: &mut impl Read, n: u64) -> std::io::Result<()> {
    std::io::copy(&mut r.take(n), &mut std::io::sink()).map(|_| ())
}
