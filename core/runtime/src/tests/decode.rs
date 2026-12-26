//! FMT-24: WAV and FLAC through one door, told apart by their first bytes, a FLAC giving the bits of
//! the WAV of its samples. The fixtures are libsndfile's (`tests/fixtures/flac/make.py`): each FLAC
//! beside the WAV it wrote from the same numbers.

use std::path::{Path, PathBuf};

use crate::decode::{self, Flac, Kind};

/// The fixtures: each FLAC and the WAV of its samples, as `(bits, channels, name)`.
const PAIRS: [(u16, u16, &str); 6] = [
    (8, 1, "8bit-mono"),
    (16, 1, "16bit-mono"),
    (16, 2, "16bit-stereo"),
    (24, 1, "24bit-mono"),
    (24, 2, "24bit-stereo"),
    (16, 3, "16bit-3ch"),
];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/flac").join(name)
}

/// A scratch folder of this test's own.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("m2-decode-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Each channel's samples as their bits.
fn bits(a: &crate::audio::Asset) -> Vec<Vec<u32>> {
    a.floats().iter().map(|c| c.iter().map(|s| s.to_bits()).collect()).collect()
}

/// The FLAC `name` with its bytes changed by `f`, written to `dir`.
fn patched(dir: &Path, name: &str, f: impl FnOnce(&mut Vec<u8>)) -> PathBuf {
    let mut b = std::fs::read(fixture(name)).unwrap();
    f(&mut b);
    let out = dir.join(name);
    std::fs::write(&out, b).unwrap();
    out
}

/// STREAMINFO (bytes 8 to 42): its bits in a sample, 5 bits less one, from byte 20's last bit.
fn set_bits(b: &mut [u8], bits: u8) {
    let v = bits - 1;
    b[20] = (b[20] & 0xFE) | (v >> 4);
    b[21] = (b[21] & 0x0F) | ((v & 0x0F) << 4);
}

/// STREAMINFO's frames: 36 bits, from byte 21's low half.
fn set_frames(b: &mut [u8], frames: u64) {
    b[21] = (b[21] & 0xF0) | ((frames >> 32) as u8 & 0x0F);
    b[22..26].copy_from_slice(&(frames as u32).to_be_bytes());
}

// FMT-24: a FLAC decodes to the very bits of the WAV of the same samples, at 8, 16 and 24 bits,
// mono, stereo and 3 channels (its first two kept, as a WAV's), whole and block by block.
#[test]
fn a_flac_gives_the_bits_of_the_wav_of_its_samples() {
    for (b, ch, name) in PAIRS {
        let flac = decode::load(&fixture(&format!("{name}.flac"))).unwrap();
        let wav = decode::load(&fixture(&format!("{name}.wav"))).unwrap();
        assert_eq!(flac.sample_rate, 48_000.0, "{name}");
        assert_eq!(flac.channels(), ch.min(2) as usize, "{name}: its first two channels");
        assert_eq!(flac.len(), 4_800, "{name}");
        assert!(bits(&flac) == bits(&wav), "{name}: the WAV's bits");
        // The edges of the scale: the loudest and quietest numbers the bits hold.
        assert_eq!(flac.floats()[0][10], 1.0 - decode::scale(b), "{name}");
        assert_eq!(flac.floats()[0][20], -1.0, "{name}");
        let mut f = Flac::new(std::fs::File::open(fixture(&format!("{name}.flac"))).unwrap()).unwrap();
        assert_eq!((f.bits, f.channels, f.rate, f.frames), (b, ch, 48_000, 4_800), "{name}: its header");
        let (mut block, mut all) = (vec![], vec![vec![]; ch as usize]);
        while f.next(&mut block).unwrap() > 0 {
            for (a, c) in all.iter_mut().zip(&block) {
                a.extend(c.iter().map(|&v| v as f32 * decode::scale(b)));
            }
        }
        assert!(all[..ch.min(2) as usize] == flac.floats()[..], "{name}: block by block, the same");
    }
}

// ABI-2, WEB-58: a recording is held in memory as big as its frames, its first two channels: a
// file of 16 bits or fewer as its integers, half the bytes of its floats; a 24-bit one as floats.
// WAV or FLAC, whole or a web bundle's cut. The floats a kernel reads stay the ones above.
#[test]
fn a_recording_of_16_bits_is_held_in_half_the_bytes_of_its_floats() {
    for (b, ch, name) in PAIRS {
        let each = if b <= 16 { 2 } else { 4 };
        let want = |frames: usize| frames * ch.min(2) as usize * each;
        for ext in ["flac", "wav"] {
            let path = fixture(&format!("{name}.{ext}"));
            let (a, held) = super::alloc_count::kept(|| decode::load(&path).unwrap());
            assert!(
                held >= want(4_800) as isize && held <= want(4_800) as isize + 256,
                "{name}.{ext}: {held} bytes held, {} its frames",
                want(4_800)
            );
            drop(a);
            // Its first 4,096 frames, as a bundle cuts it (a FLAC's first frame).
            let bytes = std::fs::read(&path).unwrap();
            let (len, kept) = decode::cut(&bytes, 4_000).unwrap().unwrap();
            let given = part(&bytes, len);
            let cut = cut_of(&format!("{name}.{ext}"), kept);
            let (a, held) = super::alloc_count::kept(|| decode::load_cut(given.clone(), cut, &path).unwrap());
            let w = want(kept as usize) as isize;
            assert!(held >= w && held <= w + 256, "{name}.{ext} cut to {kept} frames: {held} bytes held, {w} its frames");
            drop(a);
        }
    }
}

// GAME-86 (track dogfood-5): a file given as its bytes, as `m2 check-address` downloads it, gives
// the header and the very bits of the file on the disk, a WAV's and a FLAC's; anything else is
// neither.
#[test]
fn a_files_bytes_decode_as_the_file_does() {
    for (b, ch, name) in PAIRS {
        for ext in ["flac", "wav"] {
            let path = fixture(&format!("{name}.{ext}"));
            let bytes: std::sync::Arc<[u8]> = std::fs::read(&path).unwrap().into();
            let (h, a) = decode::load_bytes(bytes, &path).unwrap();
            assert_eq!(h, decode::header_of(&path).unwrap(), "{name}.{ext}: its header");
            assert_eq!((h.bits, h.channels, h.rate, h.frames), (b, ch, 48_000, 4_800), "{name}.{ext}");
            assert!(bits(&a) == bits(&decode::load(&path).unwrap()), "{name}.{ext}: the file's bits");
        }
    }
    let said =
        decode::load_bytes(std::sync::Arc::from(&b"ID3\x04\x00\x00\x00\x00\x00\x00\xff\xfb"[..]), Path::new("roar.mp3")).unwrap_err();
    assert_eq!(said.to_string(), "roar.mp3 isn't a WAV or FLAC file");
}

// FMT-24: the kind is the first bytes', never the name's: a FLAC named `.wav` is a FLAC, a WAV
// named `.flac` a WAV, and anything else is neither.
#[test]
fn the_kind_is_told_by_the_first_bytes() {
    assert_eq!(decode::kind(b"RIFF\0\0\0\0WAVEfmt "), Some(Kind::Wav));
    assert_eq!(decode::kind(b"fLaC\0\0\0\x22"), Some(Kind::Flac));
    for not in [&b"RIFF\0\0\0\0AVI "[..], b"ID3\x04", b"fLa", b"OggS", b""] {
        assert_eq!(decode::kind(not), None, "{not:?}");
    }
    let d = scratch("kind");
    std::fs::copy(fixture("16bit-stereo.flac"), d.join("named.wav")).unwrap();
    std::fs::copy(fixture("16bit-stereo.wav"), d.join("named.flac")).unwrap();
    assert_eq!(decode::kind_of(&d.join("named.wav")).unwrap(), Some(Kind::Flac));
    assert_eq!(decode::kind_of(&d.join("named.flac")).unwrap(), Some(Kind::Wav));
    let want = bits(&decode::load(&fixture("16bit-stereo.wav")).unwrap());
    assert!(bits(&decode::load(&d.join("named.wav")).unwrap()) == want);
    assert!(bits(&decode::load(&d.join("named.flac")).unwrap()) == want);
    std::fs::write(d.join("song.mp3"), b"ID3\x04\0\0\0\0\0\0 not a wav or a flac").unwrap();
    let e = format!("{:#}", decode::load(&d.join("song.mp3")).unwrap_err());
    assert!(e.contains("isn't a WAV or FLAC file"), "{e}");
    std::fs::remove_dir_all(d).ok();
}

// FMT-24: a FLAC of 12, 20 or 32 bits, or one whose header doesn't say how long it is, is refused
// in words before a sample is decoded.
#[test]
fn a_flac_music2_cant_read_is_refused_in_words() {
    let d = scratch("refused");
    for b in [12, 20, 32, 4] {
        let f = patched(&d, "16bit-mono.flac", |x| set_bits(x, b));
        let e = format!("{:#}", decode::load(&f).unwrap_err());
        assert!(e.contains(&format!("it has {b} bits in each sample: music2 reads FLAC files of 8, 16 or 24 bits")), "{e}");
    }
    let f = patched(&d, "16bit-mono.flac", |x| set_frames(x, 0));
    let e = format!("{:#}", decode::load(&f).unwrap_err());
    assert!(e.contains("its header doesn't say how long it is"), "{e}");
    std::fs::remove_dir_all(d).ok();
}

// FMT-24: a damaged FLAC is refused, never played: cut short, a byte changed, more or fewer
// samples than its header says, a block with other channels.
#[test]
fn a_damaged_flac_is_refused_never_played() {
    let d = scratch("damaged");
    let cut = patched(&d, "16bit-stereo.flac", |x| x.truncate(x.len() / 2));
    assert!(decode::load(&cut).is_err(), "cut short");
    // A byte in the audio changed: the frame's check (its CRC) fails.
    let flipped = patched(&d, "16bit-stereo.flac", |x| {
        let at = x.len() - 100;
        x[at] ^= 0x5A;
    });
    assert!(decode::load(&flipped).is_err(), "a byte changed");
    let more = patched(&d, "16bit-stereo.flac", |x| set_frames(x, 4_000));
    let e = format!("{:#}", decode::load(&more).unwrap_err());
    assert!(e.contains("it holds more samples than its header says"), "{e}");
    let fewer = patched(&d, "16bit-stereo.flac", |x| set_frames(x, 5_000));
    let e = format!("{:#}", decode::load(&fewer).unwrap_err());
    assert!(e.contains("it holds 4800 of the 5000 frames its header says"), "{e}");
    // A stereo file whose header says mono: its first block has two channels.
    let channels = patched(&d, "16bit-stereo.flac", |x| x[20] &= !0x0E);
    let e = format!("{:#}", decode::load(&channels).unwrap_err());
    assert!(e.contains("a block of it has 2 channels, not 1"), "{e}");
    // A mono 16-bit file whose header says 8 bits: its samples don't fit them.
    let wider = patched(&d, "16bit-mono.flac", |x| set_bits(x, 8));
    let e = format!("{:#}", decode::load(&wider).unwrap_err());
    assert!(e.contains("a sample is outside its 8 bits"), "{e}");
    std::fs::remove_dir_all(d).ok();
}

// FMT-24: a WAV's limits hold before a sample is decoded: frames × channels × bytes must fit a WAV.
#[test]
fn a_flac_too_big_for_a_wav_is_refused_before_decoding() {
    let d = scratch("big");
    let f = patched(&d, "24bit-stereo.flac", |x| set_frames(x, (decode::WAV_BYTES / 6) + 1));
    let e = format!("{:#}", Flac::new(std::fs::File::open(&f).unwrap()).err().unwrap());
    assert!(e.contains("as a WAV it would be over 4 GiB"), "{e}");
    let fits = patched(&d, "24bit-stereo.flac", |x| set_frames(x, decode::WAV_BYTES / 6));
    assert!(Flac::new(std::fs::File::open(&fits).unwrap()).is_ok(), "just fits: decoding is what finds it short");
    std::fs::remove_dir_all(d).ok();
}

// FMT-24: a FLAC written as a WAV keeps its samples and its bits: the WAV libsndfile wrote from the
// same numbers, sample for sample, and the bits of the FLAC's own decode.
#[test]
fn a_flac_written_as_a_wav_keeps_its_samples_and_bits() {
    let d = scratch("write");
    for (b, ch, name) in PAIRS {
        let out = d.join(format!("{name}.wav"));
        let flac = Flac::new(std::fs::File::open(fixture(&format!("{name}.flac"))).unwrap()).unwrap();
        decode::write_wav(flac, std::io::BufWriter::new(std::fs::File::create(&out).unwrap())).unwrap();
        let mine = hound::WavReader::open(&out).unwrap();
        let theirs = hound::WavReader::open(fixture(&format!("{name}.wav"))).unwrap();
        let spec = mine.spec();
        assert_eq!((spec.bits_per_sample, spec.channels, spec.sample_rate), (b, ch, 48_000), "{name}");
        assert_eq!(spec.sample_format, hound::SampleFormat::Int, "{name}");
        let samples = |r: hound::WavReader<_>| r.into_samples::<i32>().map(Result::unwrap).collect::<Vec<_>>();
        assert!(samples(mine) == samples(theirs), "{name}: libsndfile's numbers");
        assert!(bits(&decode::load(&out).unwrap()) == bits(&decode::load(&fixture(&format!("{name}.flac"))).unwrap()), "{name}");
    }
    std::fs::remove_dir_all(d).ok();
}

// FMT-24 (review F1): a whole decode is held to `WHOLE` samples (frames × channels), read from its
// header before a sample is decoded, a WAV's as a FLAC's: a FLAC of silence says a length in few
// bytes, which would decode to GBs. The bomb (29 KB, real FLAC) is refused as too long; a header
// at the most passes, and only the decode then finds that file cut short.
#[test]
fn a_whole_decode_is_held_to_its_budget_before_decoding() {
    let e = decode::load(&fixture("bomb.flac")).unwrap_err();
    assert!(e.downcast_ref::<decode::TooLong>().is_some(), "{e:#}");
    let words = format!("{e:#}");
    assert!(words.contains("it holds 134217729 samples (frames × channels), more than music2 decodes whole (134217728"), "{words}");
    let most = decode::header_of(&fixture("at-the-most.flac")).unwrap();
    assert_eq!((most.kind, most.samples()), (Kind::Flac, decode::WHOLE));
    let e = format!("{:#}", decode::load(&fixture("at-the-most.flac")).unwrap_err());
    assert!(e.contains("cut short"), "the budget passes, so the decode is what refuses it: {e}");
    // A WAV's header that says one sample more: 16-bit mono, its data a sparse file of zeros.
    let d = scratch("budget");
    let data = (decode::WHOLE + 1) * 2;
    let mut head = b"RIFF".to_vec();
    head.extend((36 + data as u32).to_le_bytes());
    head.extend(b"WAVEfmt ");
    head.extend(16u32.to_le_bytes());
    for (v, n) in [(1u32, 2), (1, 2), (48_000, 4), (96_000, 4), (2, 2), (16, 2)] {
        head.extend(&v.to_le_bytes()[..n]);
    }
    head.extend(b"data");
    head.extend((data as u32).to_le_bytes());
    let long = d.join("long.wav");
    std::fs::write(&long, &head).unwrap();
    std::fs::OpenOptions::new().write(true).open(&long).unwrap().set_len(head.len() as u64 + data).unwrap();
    assert_eq!(decode::header_of(&long).unwrap().samples(), decode::WHOLE + 1);
    let e = decode::load(&long).unwrap_err();
    assert!(e.downcast_ref::<decode::TooLong>().is_some(), "{e:#}");
    std::fs::remove_dir_all(d).ok();
}

// FMT-24 (review F4): tags around a FLAC are no audio: a Vorbis comment that isn't UTF-8 (older
// taggers), an ID3v2 tag before `fLaC`, an ID3v1 tag after the last frame. Each reads as the
// file's own audio; an MP3 behind an ID3v2 tag is still no FLAC.
#[test]
fn a_flac_with_tags_around_it_reads_as_its_audio() {
    let want = bits(&decode::load(&fixture("16bit-stereo.wav")).unwrap());
    for name in ["latin1-tag.flac", "id3v1-end.flac", "id3v2-start.flac"] {
        assert_eq!(decode::kind_of(&fixture(name)).unwrap(), Some(Kind::Flac), "{name}");
        assert!(bits(&decode::load(&fixture(name)).unwrap()) == want, "{name}: its audio's bits");
        assert_eq!(decode::header_of(&fixture(name)).unwrap().frames, 4_800, "{name}");
    }
    let d = scratch("id3");
    std::fs::write(d.join("song.mp3"), b"ID3\x04\x00\x00\x00\x00\x00\x04abcd\xFF\xFB\x90\x00 frames of an mp3").unwrap();
    assert_eq!(decode::kind_of(&d.join("song.mp3")).unwrap(), None);
    std::fs::remove_dir_all(d).ok();
}

// FMT-24 (review F4): a FLAC that uses a part of the format claxon 0.4.3 doesn't decode (numbers
// written plainly in an "escaped" partition; a frame that takes its bits from the header) is told
// so in its own words: not "damaged", which it isn't.
#[test]
fn a_flac_with_a_part_claxon_cant_decode_is_told_so() {
    for name in ["escape.flac", "bits-from-header.flac"] {
        let e = format!("{:#}", decode::load(&fixture(name)).unwrap_err());
        assert!(e.contains("it uses a part of FLAC that music2 can't decode yet"), "{name}: {e}");
        assert!(!e.contains("damaged"), "{name}: {e}");
    }
}

// FMT-24 (review B2): a float WAV's sample that isn't a number, or is infinite, reads as 0, decoded
// whole and read in pieces from the disk alike; the numbers around it are kept bit for bit.
#[test]
fn a_float_wavs_samples_that_arent_numbers_read_as_0() {
    let dir = scratch("finite");
    let path = dir.join("bad.wav");
    let left = vec![0.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.25, -f32::NAN];
    let right = vec![f32::INFINITY, 0.75, 0.0, f32::NAN, 1.0, -1.0];
    crate::audio::write_wav(&path, &[left, right], 48_000).unwrap();
    let want = [vec![0.5, 0.0, 0.0, 0.0, -0.25, 0.0], vec![0.0, 0.75, 0.0, 0.0, 1.0, -1.0]];
    let whole = decode::load(&path).unwrap();
    assert_eq!(
        bits(&whole),
        want.iter().map(|c| c.iter().map(|s: &f32| s.to_bits()).collect()).collect::<Vec<Vec<u32>>>(),
        "decoded whole"
    );
    let wav = crate::stream::Wav::open(&path).unwrap();
    let (mut buf, mut out) = (vec![], vec![vec![], vec![]]);
    wav.read(1, 6, &mut buf, &mut out).unwrap();
    assert_eq!(out, [want[0][1..].to_vec(), want[1][1..].to_vec()], "read in pieces from the disk");
    std::fs::remove_dir_all(dir).ok();
}

// FMT-24 (#296): how many samples of a float WAV weren't numbers is known after it is decoded, so
// that a measure can say so: of the channels kept alone, from a file and from its bytes alike.
#[test]
fn a_float_wavs_samples_that_arent_numbers_are_counted() {
    let dir = scratch("counted");
    let path = dir.join("bad.wav");
    let (nan, inf) = (f32::NAN, f32::INFINITY);
    for (channels, want) in [
        (vec![vec![0.5, nan, inf, -0.25]], 2),
        (vec![vec![0.5, nan, -inf, -0.25], vec![0.0, nan, 1.0, 1.0]], 3),
        (vec![vec![0.5; 4], vec![0.0, nan, 1.0, 1.0], vec![nan; 4]], 1),
        (vec![vec![0.5, -1.0, 1.5, 0.0]], 0),
    ] {
        crate::audio::write_wav(&path, &channels, 48_000).unwrap();
        assert_eq!(decode::load(&path).unwrap().not_numbers(), want, "{channels:?}");
        let bytes = std::fs::read(&path).unwrap().into();
        assert_eq!(decode::load_bytes(bytes, &path).unwrap().1.not_numbers(), want, "{channels:?}, from its bytes");
    }
    for name in ["16bit-stereo.wav", "24bit-stereo.wav", "24bit-stereo.flac"] {
        assert_eq!(decode::load(&fixture(name)).unwrap().not_numbers(), 0, "{name}");
    }
    std::fs::remove_dir_all(dir).ok();
}

/// What `bytes`' header says, a FLAC's or a WAV's, as [`decode::Cut`] names it with `kept` frames.
fn cut_of(name: &str, kept: u64) -> decode::Cut {
    let h = decode::header_of(&fixture(name)).unwrap();
    decode::Cut { frames: h.frames, rate: h.rate, channels: h.channels, kept }
}

/// The first `n` frames of `a`'s channels, as their bits.
fn first(a: &crate::audio::Asset, n: usize) -> Vec<Vec<u32>> {
    a.floats().iter().map(|c| c[..n].iter().map(|s| s.to_bits()).collect()).collect()
}

/// `bytes[..n]`, given as a file's bytes are.
fn part(bytes: &[u8], n: usize) -> std::sync::Arc<[u8]> {
    std::sync::Arc::from(&bytes[..n])
}

// WEB-55, WEB-56: a FLAC is cut at the end of the FLAC frame that holds the last frame reached (the
// fixtures' frames are 4,096 samples, then 704), and read back it holds exactly the frames its cut
// names, the file's own first ones, while the kernel is told the whole length. Its header alone is a
// recording no note reaches. A cut that would hold every frame is the whole file. A byte short, a
// byte more, or a header that isn't the one the bundle names, is damaged.
#[test]
fn a_flac_cut_on_a_frame_reads_as_the_frames_named() {
    for name in ["16bit-stereo.flac", "24bit-mono.flac", "8bit-mono.flac", "16bit-3ch.flac"] {
        let bytes = std::fs::read(fixture(name)).unwrap();
        let whole = decode::load(&fixture(name)).unwrap();
        for reach in [1, 1_000, 4_096] {
            let (len, kept) = decode::cut(&bytes, reach).unwrap().unwrap_or_else(|| panic!("{name}: a cut at {reach}"));
            assert_eq!(kept, 4_096, "{name}: to the end of the first FLAC frame");
            assert!(len < bytes.len() && bytes[len] == 0xFF && bytes[len + 1] & 0xFE == 0xF8, "{name}: the next frame starts there");
            let a = decode::load_cut(part(&bytes, len), cut_of(name, kept), Path::new(name)).unwrap();
            assert_eq!((a.len(), a.held(), a.sample_rate), (4_800, 4_096, 48_000.0), "{name}: its whole length, the frames held");
            assert!(bits(&a) == first(&whole, 4_096), "{name}: the file's own first frames");
        }
        let (len, kept) = decode::cut(&bytes, 0).unwrap().unwrap();
        assert_eq!(kept, 0, "{name}");
        assert!(bytes[len] == 0xFF && bytes[len + 1] & 0xFE == 0xF8, "{name}: its header alone, to its first frame");
        let a = decode::load_cut(part(&bytes, len), cut_of(name, 0), Path::new(name)).unwrap();
        assert_eq!((a.len(), a.held(), a.channels()), (4_800, 0, whole.channels()), "{name}: no frame, its length and channels");
        for reach in [4_097, 4_800, 10_000] {
            assert_eq!(decode::cut(&bytes, reach).unwrap(), None, "{name}: {reach} needs the last frame: the whole file");
        }
        let (len, kept) = decode::cut(&bytes, 1_000).unwrap().unwrap();
        let damaged = |n: usize, cut: decode::Cut| format!("{:#}", decode::load_cut(part(&bytes, n), cut, Path::new(name)).unwrap_err());
        for (n, cut, why) in [
            (len - 1, cut_of(name, kept), "a byte short"),
            (len + 1, cut_of(name, kept), "a byte more"),
            (len, cut_of(name, kept - 1), "fewer frames than it holds"),
            (len, decode::Cut { frames: 4_801, ..cut_of(name, kept) }, "another length"),
            (len, decode::Cut { rate: 44_100, ..cut_of(name, kept) }, "another rate"),
            (len, decode::Cut { channels: 5, ..cut_of(name, kept) }, "other channels"),
        ] {
            let e = damaged(n, cut);
            assert!(e.contains("damaged"), "{name}, {why}: {e}");
        }
    }
}

// WEB-55, WEB-56: a WAV is cut at the end of the last sample frame reached, and read back it holds
// exactly those frames, the file's own; its header alone is a recording no note reaches; a byte short
// or more is damaged.
#[test]
fn a_wav_cut_on_a_sample_frame_reads_as_the_frames_named() {
    for (name, align) in [("16bit-stereo.wav", 4), ("24bit-mono.wav", 3), ("8bit-mono.wav", 1), ("16bit-3ch.wav", 6)] {
        let bytes = std::fs::read(fixture(name)).unwrap();
        let whole = decode::load(&fixture(name)).unwrap();
        let (head, _) = decode::cut(&bytes, 0).unwrap().unwrap();
        assert_eq!(&bytes[head - 8..head - 4], b"data", "{name}: its header ends with the data chunk's");
        for reach in [1, 1_000, 4_799] {
            let (len, kept) = decode::cut(&bytes, reach).unwrap().unwrap();
            assert_eq!((len, kept), (head + reach as usize * align, reach), "{name}: on a sample frame");
            let a = decode::load_cut(part(&bytes, len), cut_of(name, kept), Path::new(name)).unwrap();
            assert_eq!((a.len(), a.held()), (4_800, reach as usize), "{name}");
            assert!(bits(&a) == first(&whole, reach as usize), "{name}: the file's own first frames");
            for n in [len - 1, len + 1] {
                let e = format!("{:#}", decode::load_cut(part(&bytes, n), cut_of(name, kept), Path::new(name)).unwrap_err());
                assert!(e.contains("damaged"), "{name}, {n} bytes: {e}");
            }
        }
        let a = decode::load_cut(part(&bytes, head), cut_of(name, 0), Path::new(name)).unwrap();
        assert_eq!((a.len(), a.held()), (4_800, 0), "{name}: its header alone");
        assert_eq!(decode::cut(&bytes, 4_800).unwrap(), None, "{name}: every frame is the whole file");
    }
}
