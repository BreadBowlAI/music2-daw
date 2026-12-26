//! FMT-24: an AIFF read for an import, whole numbers only, and written as the WAV of its samples.
//! The fixtures are libsndfile's (`tests/fixtures/aiff/make.py`), each checked against the WAV
//! libsndfile wrote from the same numbers; the rest are made byte by byte here.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use crate::aiff::{self, Aiff};
use crate::decode::{self, Blocks};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A chunk: its name, its size, its bytes, and the byte that makes them even.
fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = [&id[..], &(body.len() as u32).to_be_bytes(), body].concat();
    v.resize(v.len() + body.len() % 2, 0);
    v
}

/// A rate as an AIFF says it: 80 bits, 15 of them the power of two, 64 the number, its top bit set.
fn rate(hz: f64) -> [u8; 10] {
    let power = hz.log2().floor() as i32;
    let number = (hz * 2f64.powi(63 - power)) as u64;
    let mut v = [0; 10];
    v[..2].copy_from_slice(&((power + 16_383) as u16).to_be_bytes());
    v[2..].copy_from_slice(&number.to_be_bytes());
    v
}

/// The header chunk; `packing` makes it an AIFF-C's.
fn comm(channels: u16, frames: u32, bits: u16, rate: [u8; 10], packing: Option<&[u8; 4]>) -> Vec<u8> {
    let mut b = [&channels.to_be_bytes()[..], &frames.to_be_bytes(), &bits.to_be_bytes(), &rate].concat();
    // Its four letters, then its name: a length and as many letters, made even.
    b.extend(packing.into_iter().flat_map(|p| [&p[..], b"\x03any"].concat()));
    chunk(b"COMM", &b)
}

/// The sound chunk: `skip` bytes to pass over, then `samples`.
fn ssnd(skip: u32, samples: &[u8]) -> Vec<u8> {
    let mut b = [&skip.to_be_bytes()[..], &0u32.to_be_bytes()].concat();
    b.resize(b.len() + skip as usize, 0xEE);
    b.extend(samples);
    chunk(b"SSND", &b)
}

/// The file of `chunks`: an `AIFF` or an `AIFC`.
fn form(kind: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
    chunk(b"FORM", &[&kind[..], &chunks.concat()].concat())
}

/// `samples` of `bits` bits, the first byte the biggest.
fn big(samples: &[i32], bits: u16) -> Vec<u8> {
    samples.iter().flat_map(|v| v.to_be_bytes()[4 - bits as usize / 8..].to_vec()).collect()
}

/// A plain mono AIFF of `samples` at 48 kHz.
fn plain(samples: &[i32], bits: u16) -> Vec<u8> {
    form(b"AIFF", &[comm(1, samples.len() as u32, bits, rate(48_000.0), None), ssnd(0, &big(samples, bits))])
}

/// The WAV music2 makes of the AIFF `bytes`: what its header says, and its numbers, in order.
fn wav(bytes: &[u8]) -> anyhow::Result<(hound::WavSpec, Vec<i32>)> {
    let mut out = Cursor::new(vec![]);
    decode::write_wav(Aiff::new(bytes)?, &mut out)?;
    let r = hound::WavReader::new(Cursor::new(out.into_inner()))?;
    Ok((r.spec(), r.into_samples::<i32>().collect::<Result<_, _>>()?))
}

/// Why the AIFF `bytes` is refused.
fn why(bytes: &[u8]) -> String {
    match wav(bytes) {
        Err(e) => format!("{e:#}"),
        Ok((spec, v)) => panic!("read: {spec:?}, {} numbers", v.len()),
    }
}

/// The loudest and quietest numbers of `bits` bits, and some between.
fn edges(bits: u16) -> Vec<i32> {
    let top = i32::MAX >> (32 - bits);
    vec![0, 1, -1, top, -top - 1, top / 3, -top / 5]
}

// FMT-24: an AIFF libsndfile wrote gives the numbers of the WAV it wrote from the same ones, with
// its bits, its channels and its rate: 8, 16, 24 and 32 bits; mono, stereo and 3 channels; and an
// AIFF-C whose first byte is the smallest.
#[test]
fn an_aiff_written_as_a_wav_keeps_its_samples_and_bits() {
    for (bits, channels, name, theirs) in [
        (8, 1, "8bit-mono.aiff", "flac/8bit-mono.wav"),
        (16, 2, "16bit-stereo.aiff", "flac/16bit-stereo.wav"),
        (16, 2, "16bit-stereo-little.aifc", "flac/16bit-stereo.wav"),
        (16, 3, "16bit-3ch.aiff", "flac/16bit-3ch.wav"),
        (24, 2, "24bit-stereo.aiff", "flac/24bit-stereo.wav"),
        (32, 1, "32bit-mono.aiff", "aiff/32bit-mono.wav"),
    ] {
        let (spec, mine) = wav(&std::fs::read(fixtures().join("aiff").join(name)).unwrap()).unwrap();
        let theirs = hound::WavReader::open(fixtures().join(theirs)).unwrap().into_samples::<i32>().map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!((spec.bits_per_sample, spec.channels, spec.sample_rate), (bits, channels, 48_000), "{name}");
        assert_eq!(spec.sample_format, hound::SampleFormat::Int, "{name}");
        assert!(mine.len() == 4_800 * channels as usize && mine == theirs, "{name}: libsndfile's numbers");
    }
}

// FMT-24: the very numbers put in come out, at the edges of the scale, whichever byte is first.
#[test]
fn known_samples_come_out_exact() {
    for bits in [8, 16, 24, 32] {
        let v = edges(bits);
        let n = v.len() as u32;
        assert_eq!(wav(&plain(&v, bits)).unwrap().1, v, "{bits} bits");
        for packing in [b"NONE", b"twos"] {
            let c = form(b"AIFC", &[comm(1, n, bits, rate(48_000.0), Some(packing)), ssnd(0, &big(&v, bits))]);
            assert_eq!(wav(&c).unwrap().1, v, "{bits} bits, {packing:?}");
        }
        let little: Vec<u8> = big(&v, bits).chunks(bits as usize / 8).flat_map(|s| s.iter().rev().copied().collect::<Vec<_>>()).collect();
        let c = form(b"AIFC", &[comm(1, n, bits, rate(48_000.0), Some(b"sowt")), ssnd(0, &little)]);
        assert_eq!(wav(&c).unwrap().1, v, "{bits} bits, the first byte the smallest");
    }
}

// FMT-24: what stands around the sound is passed over: other chunks before, between and after, of
// odd sizes too; the bytes the sound chunk says to skip; and what follows the frames in it.
#[test]
fn what_stands_around_the_sound_is_passed_over() {
    let v = edges(16);
    let (odd, name) = (chunk(b"ANNO", b"odd"), chunk(b"NAME", b"Alto Sax, B4"));
    let head = comm(1, v.len() as u32, 16, rate(48_000.0), None);
    let more = [big(&v, 16), vec![7; 9]].concat();
    for (what, b) in [
        ("other chunks", form(b"AIFF", &[odd.clone(), head.clone(), name, odd.clone(), ssnd(0, &big(&v, 16)), odd])),
        ("bytes to skip", form(b"AIFF", &[head.clone(), ssnd(5, &big(&v, 16))])),
        ("more than its frames", form(b"AIFF", &[head, ssnd(0, &more)])),
    ] {
        assert_eq!(wav(&b).unwrap().1, v, "{what}");
    }
    // Everything after the frames is left in the stream, for the hash of the whole file.
    let b = form(b"AIFF", &[comm(1, 1, 16, rate(48_000.0), None), ssnd(0, &[1, 2]), chunk(b"ANNO", b"last")]);
    let mut a = Aiff::new(&b[..]).unwrap();
    let mut block = vec![];
    while a.next(&mut block).unwrap() > 0 {}
    assert_eq!(a.into_inner(), &b[b.len() - 12..], "the last chunk, not read yet");
}

// FMT-24: many frames come out in order, block after block, each no longer than the memory of one
// block, however many channels there are.
#[test]
fn a_long_one_is_read_in_blocks() {
    let v: Vec<i32> = (0..200_001).map(|i| (i * 7919) % 65_536 - 32_768).collect();
    let b = form(b"AIFF", &[comm(3, 66_667, 16, rate(48_000.0), None), ssnd(0, &big(&v, 16))]);
    assert!(wav(&b).unwrap().1 == v);
    let (mut a, mut block, mut blocks) = (Aiff::new(&b[..]).unwrap(), vec![], 0);
    while a.next(&mut block).unwrap() > 0 {
        assert_eq!(block.len(), 3);
        blocks += 1;
    }
    assert!(blocks > 3, "{blocks}");
}

// FMT-24: a rate is said in 80 bits: the usual ones are exact, and one with a part of a hertz (an
// old Mac's 22,254.5454…) becomes the nearest whole one, as a WAV says no other.
#[test]
fn a_rate_is_read_from_its_80_bits() {
    let at = |r: [u8; 10]| {
        let b = form(b"AIFF", &[comm(1, 1, 16, r, None), ssnd(0, &[0, 0])]);
        Aiff::new(&b[..]).map(|a| a.spec().sample_rate).map_err(|e| format!("{e:#}"))
    };
    for hz in [8_000, 11_025, 22_050, 44_100, 48_000, 88_200, 96_000, 192_000, 384_000] {
        assert_eq!(at(rate(hz as f64)), Ok(hz));
    }
    // 44,100 and 48,000 as every program writes them.
    assert_eq!(at([0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]), Ok(44_100));
    assert_eq!(at([0x40, 0x0E, 0xBB, 0x80, 0, 0, 0, 0, 0, 0]), Ok(48_000));
    assert_eq!(at(rate(22_254.545_454)), Ok(22_255));
    assert_eq!(at(rate(44_099.5)), Ok(44_100), "a half goes up");
    // Nothing, less than nothing, no number, and more than a WAV can say.
    let mut less = rate(44_100.0);
    less[0] |= 0x80;
    let none = [0; 10];
    let endless = [0x7F, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0];
    let no_number = [0x7F, 0xFF, 0xC0, 0, 0, 0, 0, 0, 0, 0];
    for r in [none, less, endless, no_number, rate(0.25), rate(5e9), rate(1e300)] {
        assert_eq!(at(r), Err("its header is damaged: it says no sample rate music2 can read".into()), "{r:?}");
    }
}

// FMT-24 (#299): a rate's 64-bit number holds its own first 1. A file whose rate lacks it says no
// number, and is refused, never brought in at half its rate or less. So is every other form that is
// no rate: nothing, too near nothing, endless, no number, and any of them below nothing.
#[test]
fn a_rate_in_no_valid_form_is_refused() {
    let at = |power: u16, number: u64| {
        let mut r = [0; 10];
        r[..2].copy_from_slice(&power.to_be_bytes());
        r[2..].copy_from_slice(&number.to_be_bytes());
        let b = form(b"AIFF", &[comm(1, 1, 16, r, None), ssnd(0, &[0, 0])]);
        Aiff::new(&b[..]).map(|a| a.spec().sample_rate).map_err(|e| format!("{e:#}"))
    };
    let first = 1u64 << 63;
    for (what, power, number) in [
        ("48,000 with its first 1 gone", 0x400E, 0x5DC0 << 48),
        ("48,000 moved down by one", 0x400F, 0x5DC0 << 48),
        ("44,100 moved down by one", 0x400F, 0x5622 << 48),
        ("all but its first 1", 0x400E, first - 1),
        ("a power and nothing", 0x400E, 0),
        ("nothing", 0, 0),
        ("the least there is", 0, 1),
        ("no power, all but a first 1", 0, first - 1),
        ("no power, a first 1", 0, first),
        ("endless", 0x7FFF, first),
        ("endless without its first 1", 0x7FFF, 0),
        ("no number", 0x7FFF, 0xC000 << 48),
        ("no number, a loud one", 0x7FFF, 0xA000 << 48),
        ("no number without its first 1", 0x7FFF, 0x4000 << 48),
    ] {
        for sign in [0, 0x8000] {
            let said = at(power | sign, number);
            assert_eq!(said, Err("its header is damaged: it says no sample rate music2 can read".into()), "{what}, sign {sign:#x}");
        }
    }
    // 48,000's number at every power there is, and the same without its first 1.
    for power in 0..=u16::MAX {
        let hz = (0xBB80 as f64 * 2f64.powi(power as i32 - 16_383 - 15) + 0.5).floor();
        let good = power < 0x8000 && (1.0..=u32::MAX as f64).contains(&hz);
        assert_eq!(at(power, 0xBB80 << 48).ok(), good.then_some(hz as u32), "power {power:#x}");
        assert_eq!(at(power, 0x3B80 << 48).ok(), None, "power {power:#x}, no first 1");
    }
    // What programs write: an old Mac's two rates, a film's, one a hair under 44,100; and the ends.
    for (power, number, hz) in [
        (0x400D, 0xADDD_1746 << 32, 22_255),
        (0x400D, 0xADDD_1745_D174_5D17, 22_255),
        (0x400C, 0xADDD_1746 << 32, 11_127),
        (0x400E, 0xBB50_0C46_0000_0000, 47_952),
        (0x400E, 0xAC43_FFFF_FFFF_FFFF, 44_100),
        (0x400B, 0xFA00 << 48, 8_000),
        (0x3FFF, first, 1),
        (0x401E, u64::MAX << 32, u32::MAX),
    ] {
        assert_eq!(at(power, number), Ok(hz), "{power:#x} {number:#x}");
    }
}

// FMT-24: samples that are no plain whole numbers are refused in words that name them, never
// played as noise: fractions and packed kinds (libsndfile's own files too), and other bits.
#[test]
fn an_aiff_music2_cant_read_is_refused_in_words() {
    let packed = |p: &[u8; 4], bits| form(b"AIFC", &[comm(1, 1, bits, rate(48_000.0), Some(p)), ssnd(0, &[0; 8])]);
    let fractions = "its samples are 32-bit float: music2 reads AIFF files of whole numbers (8, 16, 24 or 32 bits)";
    assert_eq!(why(&packed(b"fl32", 32)), fractions);
    assert_eq!(why(&std::fs::read(fixtures().join("aiff/float.aifc")).unwrap()), fractions);
    assert!(why(&packed(b"fl64", 64)).contains("64-bit float"));
    let ima = "its samples are in a form music2 doesn't read (\"ima4\"): music2 reads AIFF files of whole numbers (8, 16, 24 or 32 bits)";
    assert_eq!(why(&packed(b"ima4", 16)), ima);
    assert_eq!(why(&std::fs::read(fixtures().join("aiff/ima4.aifc")).unwrap()), ima);
    assert!(why(&packed(b"ulaw", 16)).contains("\"ulaw\""));
    // Letters that would do something to a terminal are shown as what they are.
    let odd = why(&packed(b"\x1b[2J", 16));
    assert!(!odd.contains('\x1b') && odd.contains("in a form"), "{odd:?}");
    for bits in [0, 1, 12, 20, 40, 64] {
        let b = form(b"AIFF", &[comm(1, 1, bits, rate(48_000.0), None), ssnd(0, &[0; 8])]);
        assert_eq!(why(&b), format!("it has {bits} bits in each sample: music2 reads AIFF files of 8, 16, 24 or 32 bits"));
    }
    let many = form(b"AIFF", &[comm(65, 1, 16, rate(48_000.0), None), ssnd(0, &[0; 130])]);
    assert_eq!(why(&many), "it has 65 channels: music2 reads AIFF files of up to 64");
    let none = form(b"AIFF", &[comm(0, 1, 16, rate(48_000.0), None), ssnd(0, &[0; 2])]);
    assert_eq!(why(&none), "its header is damaged: it says 0 channels");
}

// FMT-24: a damaged AIFF is refused, never half brought in: cut anywhere, a size that says more
// than is there, a sound chunk of fewer frames than the header says, no header, two of them, or
// the sound before it.
#[test]
fn a_damaged_aiff_is_refused() {
    let v = edges(16);
    let whole = plain(&v, 16);
    for cut in 12..whole.len() {
        let said = why(&whole[..cut]);
        assert!(said.starts_with("it is cut short") || said.starts_with("its header is"), "cut at {cut}: {said}");
    }
    let short = form(b"AIFF", &[comm(1, 9, 16, rate(48_000.0), None), ssnd(0, &big(&v, 16))]);
    assert_eq!(why(&short), "it is cut short: it holds 7 of the 9 frames its header says");
    assert_eq!(why(&whole[..whole.len() - 3]), "it is cut short: it holds 5 of the 7 frames its header says");
    let head = comm(1, v.len() as u32, 16, rate(48_000.0), None);
    let sound = ssnd(0, &big(&v, 16));
    // A size of 4 GiB on a chunk before the sound, and on the sound itself.
    let mut far = chunk(b"ANNO", b"even");
    far[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(why(&form(b"AIFF", &[head.clone(), far, sound.clone()])), "it is cut short: it ends before its sound");
    let mut long = sound.clone();
    long[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(why(&form(b"AIFF", &[head.clone(), long])), "it is damaged: its sound chunk goes past the end the file says it has");
    // A sound chunk too small for its own first 8 bytes, or that skips past its end.
    assert_eq!(why(&form(b"AIFF", &[head.clone(), chunk(b"SSND", &[0; 4])])), "it is damaged: its sound chunk is too small");
    let mut past = sound.clone();
    past[8..12].copy_from_slice(&1_000u32.to_be_bytes());
    assert_eq!(why(&form(b"AIFF", &[head.clone(), past])), "it is cut short: it holds 0 of the 7 frames its header says");
    assert_eq!(why(&form(b"AIFF", &[chunk(b"COMM", &[0; 10]), sound.clone()])), "its header is damaged: it is too small");
    let bare = [&comm(1, 1, 16, rate(48_000.0), None)[..8], &[0; 18]].concat();
    assert_eq!(why(&form(b"AIFC", &[bare, sound.clone()])), "its header is damaged: it is too small", "an AIFF-C says how it is packed");
    let after = "it has no header before its sound, which music2 needs to read it";
    assert_eq!(why(&form(b"AIFF", &[sound.clone(), head.clone()])), after);
    assert_eq!(why(&form(b"AIFF", std::slice::from_ref(&sound))), after);
    assert_eq!(why(&form(b"AIFF", &[chunk(b"ANNO", b"hi")])), "it is cut short: it ends before its header");
    assert_eq!(why(&form(b"AIFF", &[head.clone(), head, sound])), "it is damaged: it has two headers");
}

/// `b` with its first size saying `size`.
fn sized(mut b: Vec<u8>, size: u32) -> Vec<u8> {
    b[4..8].copy_from_slice(&size.to_be_bytes());
    b
}

/// What comes out of the AIFF `bytes`: its spec, and its numbers in order.
fn facts(bytes: &[u8]) -> anyhow::Result<(hound::WavSpec, Vec<i32>)> {
    let (mut a, mut block, mut v) = (Aiff::new(bytes)?, vec![], vec![]);
    loop {
        let n = a.next(&mut block)?;
        if n == 0 {
            return Ok((a.spec(), v));
        }
        v.extend((0..n).flat_map(|i| block.iter().map(move |c| c[i])));
    }
}

/// What the AIFF `b` truly says, worked out with all its bytes in hand; none when it is damaged or
/// music2 doesn't read its kind. A second reading of the format, to hold the reader to.
fn truth(b: &[u8]) -> Option<(hound::WavSpec, Vec<i32>)> {
    let word = |at: usize| b.get(at..at + 4).map(|w| u32::from_be_bytes(w.try_into().unwrap()) as usize);
    let half = |at: usize| u16::from_be_bytes(b[at..at + 2].try_into().unwrap());
    let packed = match (b.get(..4)?, b.get(8..12)?) {
        (b"FORM", b"AIFF") => false,
        (b"FORM", b"AIFC") => true,
        _ => return None,
    };
    // Where it says it ends, and where what is there of it does.
    let end = 8 + word(4)?;
    let there = end.min(b.len());
    let mut said: Option<(hound::WavSpec, usize, bool)> = None;
    let mut at = 12;
    while at + 8 <= there {
        let (id, size, body) = (&b[at..at + 4], word(at + 4)?, at + 8);
        match id {
            b"COMM" => {
                let need = if packed { 22 } else { 18 };
                if said.is_some() || size < need || body + need > there {
                    return None;
                }
                let little = packed && &b[body + 18..body + 22] == b"sowt";
                if packed && !little && !matches!(&b[body + 18..body + 22], b"NONE" | b"twos") {
                    return None;
                }
                let number = u64::from_be_bytes(b[body + 10..body + 18].try_into().unwrap());
                // 2 to its power, times its number: with no first 1, or a sign, it is no rate.
                let hz = (number as f64 * 2f64.powi(half(body + 8) as i32 - 16_383 - 63) + 0.5).floor();
                let spec = hound::WavSpec {
                    channels: half(body),
                    sample_rate: hz as u32,
                    bits_per_sample: half(body + 6),
                    sample_format: hound::SampleFormat::Int,
                };
                let good = number >> 63 == 1 && half(body + 8) < 0x8000 && (1.0..=u32::MAX as f64).contains(&hz);
                if !good || !(1..=64).contains(&spec.channels) || ![8, 16, 24, 32].contains(&spec.bits_per_sample) {
                    return None;
                }
                let frames = word(body + 2)?;
                let bytes = frames as u64 * spec.channels as u64 * (spec.bits_per_sample / 8) as u64;
                if bytes > decode::WAV_BYTES {
                    return None;
                }
                said = Some((spec, bytes as usize, little));
            }
            b"SSND" => {
                let (spec, bytes, little) = said?;
                if size < 8 || body + size > end || body + 8 > b.len() {
                    return None;
                }
                let (from, stop) = (body + 8 + word(body)?, (body + size).min(b.len()));
                if bytes > 0 && from + bytes > stop {
                    return None;
                }
                let samples = if bytes == 0 { &[] } else { &b[from..from + bytes] };
                let number = |s: &[u8]| {
                    let mut s = s.to_vec();
                    if !little {
                        s.reverse();
                    }
                    let below = if s[s.len() - 1] >= 0x80 { -1i64 } else { 0 };
                    s.iter().rev().fold(below, |n, &x| n << 8 | x as i64) as i32
                };
                return Some((spec, samples.chunks(spec.bits_per_sample as usize / 8).map(number).collect()));
            }
            _ => {}
        }
        at = body + size + size % 2;
    }
    // Only one of no frames may leave out its sound.
    said.filter(|s| s.1 == 0).map(|s| (s.0, vec![]))
}

// FMT-24 (#299): its first size says where it ends. One whose sound chunk goes past that end is
// damaged, with every one of its bytes there or not, and so is one that ends before its header or
// its sound: refused at any size too small, whole at any that holds it.
#[test]
fn an_aiff_ends_where_its_first_size_says() {
    // As the finding made it: 4,800 frames, and a first size of 58 bytes.
    let many: Vec<i32> = (0..4_800).collect();
    let past = "it is damaged: its sound chunk goes past the end the file says it has";
    assert_eq!(why(&sized(plain(&many, 16), 58)), past);
    let v = edges(16);
    let whole = plain(&v, 16);
    let all = whole.len() as u32 - 8;
    // The header takes the bytes up to 38, the sound's name and size those up to 46.
    for size in 0..all {
        let said = match size + 8 {
            0..38 => "it is damaged: it says it ends before its header",
            38..46 => "it is damaged: it says it ends before its sound",
            _ => past,
        };
        assert_eq!(why(&sized(whole.clone(), size)), said, "a first size of {size}");
    }
    for size in [all, all + 1, 2 * all, i32::MAX as u32, u32::MAX] {
        assert_eq!(wav(&sized(whole.clone(), size)).unwrap().1, v, "a first size of {size}");
    }
    // A size of 4 GiB on the sound and on the file, or on another chunk in front of the sound.
    let head = comm(1, v.len() as u32, 16, rate(48_000.0), None);
    let mut far = chunk(b"ANNO", b"even");
    far[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
    let b = form(b"AIFF", &[head.clone(), far, ssnd(0, &big(&v, 16))]);
    assert_eq!(why(&[&b[..], b"after it"].concat()), "it is damaged: it says it ends before its sound");
    let mut long = ssnd(0, &big(&v, 16));
    long[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(why(&sized(form(b"AIFF", &[head, long]), u32::MAX)), past);
}

// FMT-24 (#299): what loses no sound is no damage: anything after the end, a first size that counts
// a last byte left out (as the sample files of McGill's list have it), the byte that makes an odd
// chunk even not there or not counted, a size never filled in, a last chunk cut short, a block's
// size, and bytes around the frames in their own chunk.
#[test]
fn an_aiff_whose_sound_is_all_there_comes_in() {
    let v = vec![1, -2, 3];
    let (head, sound) = (comm(1, 3, 8, rate(48_000.0), None), ssnd(0, &big(&v, 8)));
    let whole = form(b"AIFF", &[head.clone(), sound.clone()]);
    let end = whole.len() as u32 - 8;
    let mut blocks = ssnd(5, &[big(&v, 8), vec![9; 4]].concat());
    blocks[12..16].copy_from_slice(&512u32.to_be_bytes());
    let named = form(b"AIFF", &[chunk(b"ANNO", b"odd"), head, sound, chunk(b"NAME", b"Alto Sax, B4")]);
    for (what, b) in [
        ("junk after it", [&whole[..], b"\x01junk after it"].concat()),
        ("another file after it", [&whole[..], &plain(&[7], 16)].concat()),
        ("its last byte neither there nor counted", sized(whole[..whole.len() - 1].to_vec(), end - 1)),
        ("its last byte there, not counted", sized(whole.clone(), end - 1)),
        ("its last byte counted, not there", whole[..whole.len() - 1].to_vec()),
        ("a size of 4 GiB, never filled in", sized(whole.clone(), u32::MAX)),
        ("a block's size, and bytes around the frames", form(b"AIFF", &[comm(1, 3, 8, rate(48_000.0), None), blocks])),
        ("chunks around it, the first odd", named.clone()),
        ("its last chunk cut short", named[..named.len() - 5].to_vec()),
    ] {
        assert_eq!(wav(&b).map(|w| w.1).map_err(|e| format!("{what}: {e:#}")), Ok(v.clone()));
    }
    // What stands after the end is left in the stream, for the hash of the whole file.
    let b = [&whole[..], b"junk"].concat();
    let mut a = Aiff::new(&b[..]).unwrap();
    while a.next(&mut vec![]).unwrap() > 0 {}
    assert_eq!(a.into_inner(), b"\0junk", "the byte that makes the sound even, and what follows");
}

// FMT-24 (#299): a size a damaged file claims reads nothing more than the file says it is: a chunk
// of 4 GiB in one of 60 bytes doesn't read on through what follows, however much that is.
#[test]
fn a_damaged_aiff_is_read_no_further_than_its_end() {
    let mut far = chunk(b"ANNO", b"even");
    far[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
    let b = form(b"AIFF", &[comm(1, 1, 16, rate(48_000.0), None), far]);
    let after = 1 << 20;
    let mut r = std::io::Read::chain(&b[..], std::io::Read::take(std::io::repeat(0), after));
    assert!(Aiff::new(&mut r).is_err());
    let read = after - r.get_ref().1.limit();
    assert!(read <= 1, "{read} bytes read past its end: one tells that more is there");
}

// FMT-24 (#299): change any one byte of an AIFF to any other, or cut it anywhere, and it is refused
// or gives just what its bytes then say: held to a second reading of the format, `truth`. Then its
// three sizes together, each from nothing to past the file's end.
#[test]
fn a_changed_byte_is_refused_or_says_what_it_says() {
    let small = plain(&[1, -2, 300], 16);
    let little = [comm(2, 2, 24, rate(44_100.0), Some(b"sowt")), ssnd(3, &[9, 8, 7, 0x86, 5, 4, 3, 2, 0x91, 0, 0xFF, 6, 0xAA])];
    let around = form(b"AIFC", &[&[chunk(b"ANNO", b"odd")], &little[..], &[chunk(b"NAME", b"B4")]].concat());
    let odd = plain(&[1, -2, 3], 8);
    let (mut read, mut refused) = (0, 0);
    let mut hold = |b: &[u8], what: &dyn Fn() -> String| match (facts(b), truth(b)) {
        (Ok(got), Some(want)) if got == want => read += 1,
        (Err(e), None) => {
            assert!(format!("{e:#}").starts_with("it"), "{}: {e:#}", what());
            refused += 1;
        }
        (got, want) => panic!("{}: read as {got:?}, and it says {want:?}", what()),
    };
    for (name, b) in [("small", small.clone()), ("around", [&around[..], b"junk"].concat()), ("odd", odd[..odd.len() - 1].to_vec())] {
        assert!(truth(&b).is_some_and(|t| !t.1.is_empty()), "{name}");
        for cut in 0..=b.len() {
            hold(&b[..cut], &|| format!("{name} cut at {cut}"));
        }
        for at in 0..b.len() {
            for to in 0..=u8::MAX {
                let mut b = b.clone();
                b[at] = to;
                hold(&b, &|| format!("{name}, byte {at} to {to:#04x}"));
            }
        }
    }
    let size = |b: &mut [u8], at: usize, n: u32| b[at..at + 4].copy_from_slice(&n.to_be_bytes());
    for whole in 0..small.len() as u32 + 4 {
        for sound in 0..24 {
            for skip in 0..12 {
                let mut b = small.clone();
                size(&mut b, 4, whole);
                size(&mut b, 42, sound);
                size(&mut b, 46, skip);
                hold(&b, &|| format!("a file of {whole}, a sound of {sound}, {skip} to skip"));
            }
        }
    }
    assert!(read > 10_000 && refused > 10_000, "{read} read, {refused} refused");
}

// FMT-24: one with no frames, with a sound chunk or without one, holds no sound: the import says
// so in its own words.
#[test]
fn an_aiff_of_no_frames_is_empty_not_damaged() {
    let head = comm(2, 0, 16, rate(48_000.0), None);
    for b in [form(b"AIFF", std::slice::from_ref(&head)), form(b"AIFF", &[head.clone(), ssnd(0, &[])])] {
        let mut a = Aiff::new(&b[..]).unwrap();
        assert_eq!((a.frames(), a.next(&mut vec![]).unwrap()), (0, 0));
    }
}

// FMT-24: a WAV's limits hold before a sample is read: frames × channels × bytes must fit a WAV.
#[test]
fn an_aiff_too_big_for_a_wav_is_refused_before_reading() {
    let of = |frames| form(b"AIFF", &[comm(64, frames, 32, rate(48_000.0), None), ssnd(0, &[0; 256])]);
    let most = (decode::WAV_BYTES / 256) as u32;
    let e = format!("{:#}", Aiff::new(&of(most + 1)[..]).err().unwrap());
    assert_eq!(e, "it is too long: as a WAV it would be over 4 GiB, more than a WAV can hold");
    assert!(Aiff::new(&of(most)[..]).is_ok(), "just fits: reading is what finds it short");
}

// FMT-24: an AIFF is told by its first bytes, and stays none of the kinds music2 plays.
#[test]
fn an_aiff_is_told_by_its_first_bytes_and_plays_nowhere() {
    let b = plain(&[0], 16);
    assert!(aiff::is(&b) && aiff::is(&form(b"AIFC", &[])) && aiff::is(&b[..decode::HEAD]));
    assert!(!aiff::is(&b[..11]) && !aiff::is(b"FORM\0\0\0\x048SVX") && !aiff::is(b"RIFF\0\0\0\x04AIFF"));
    assert_eq!(decode::kind(&b), None);
    let e = format!("{:#}", decode::load(&fixtures().join("aiff/16bit-stereo.aiff")).err().unwrap());
    assert!(e.contains("WAV") && e.contains("FLAC"), "{e}");
}
