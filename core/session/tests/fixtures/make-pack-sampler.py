#!/usr/bin/env python3
# In short: makes the recordings of the test pack `packs/recorded` (`@test/recorded`), which the
# fixtures `pack-sampler` and `pack-cut` play. Run it again only to change them:
# `python3 core/session/tests/fixtures/make-pack-sampler.py`.
#
# Recorded keys (`pack-sampler`): the five WAVs of `sampler-regions/assets` (themselves made by
# make-sampler-regions.mjs), the same numbers, three of them as FLAC. soft-1.wav and release.wav are
# the WAVs' very bytes; soft-2.flac, hard.flac and pad.flac hold the numbers of soft-2.wav, hard.wav
# and pad.wav (24 kHz mono 16-bit), written by libsndfile (a real encoder: libFLAC inside it). So
# the pack has a WAV and a FLAC, a take in each format, a loop (pad.flac) and a release sound
# (release.wav).
#
# Long keys (`pack-cut`, WEB-55): three long tones made here, 24 kHz mono 16-bit, that `pack-cut`'s
# short notes reach only the first part of: long-low.wav (1.2 s), long-high.flac (1.5 s, looped in
# the instrument; its FLAC frames are libFLAC's 4,096 samples) and long-top.flac (0.3 s), for keys
# no note of the song plays. It prints each file's SHA-256 to compare.
import ctypes, hashlib, math, os, shutil

sf = ctypes.CDLL("libsndfile.so.1")


class Info(ctypes.Structure):
    _fields_ = [("frames", ctypes.c_int64), ("samplerate", ctypes.c_int), ("channels", ctypes.c_int),
                ("format", ctypes.c_int), ("sections", ctypes.c_int), ("seekable", ctypes.c_int)]


sf.sf_open.restype = ctypes.c_void_p
sf.sf_open.argtypes = [ctypes.c_char_p, ctypes.c_int, ctypes.POINTER(Info)]
sf.sf_readf_int.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_int), ctypes.c_int64]
sf.sf_readf_int.restype = ctypes.c_int64
sf.sf_writef_int.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_int), ctypes.c_int64]
sf.sf_writef_int.restype = ctypes.c_int64
sf.sf_close.argtypes = [ctypes.c_void_p]
sf.sf_strerror.restype = ctypes.c_char_p
sf.sf_strerror.argtypes = [ctypes.c_void_p]

READ, WRITE = 0x10, 0x20
WAV_16, FLAC_16 = 0x010002, 0x170002

here = os.path.dirname(os.path.abspath(__file__))
src = os.path.join(here, "sampler-regions", "assets")
out = os.path.join(here, "packs", "recorded", "samples")
os.makedirs(out, exist_ok=True)


def flac(name):
    """`name`.wav's numbers, as `name`.flac: 16-bit, its channels and rate."""
    info = Info()
    h = sf.sf_open(os.path.join(src, name + ".wav").encode(), READ, ctypes.byref(info))
    assert h and info.format == WAV_16, name
    buf = (ctypes.c_int * (info.frames * info.channels))()
    assert sf.sf_readf_int(h, buf, info.frames) == info.frames, name
    sf.sf_close(h)
    w = Info(0, info.samplerate, info.channels, FLAC_16, 0, 0)
    h = sf.sf_open(os.path.join(out, name + ".flac").encode(), WRITE, ctypes.byref(w))
    assert h, (name, sf.sf_strerror(None))
    # libsndfile's int calls take 32-bit numbers: a 16-bit sample is its top 16 bits, exactly.
    assert sf.sf_writef_int(h, buf, info.frames) == info.frames, name
    sf.sf_close(h)


def tone(name, frames, hz, fmt):
    """A decaying tone of `frames` 24 kHz mono 16-bit frames at `hz`, with its octave, as `name` in
    `fmt` (WAV_16 or FLAC_16)."""
    rate = 24000
    data = []
    for t in range(frames):
        x = math.exp(-t / (rate * 0.6)) * (math.sin(2 * math.pi * hz * t / rate) + 0.3 * math.sin(4 * math.pi * hz * t / rate))
        data.append(int(round(x * 0.6 * 32767)) * 65536)
    buf = (ctypes.c_int * frames)(*data)
    w = Info(0, rate, 1, fmt, 0, 0)
    h = sf.sf_open(os.path.join(out, name).encode(), WRITE, ctypes.byref(w))
    assert h, (name, sf.sf_strerror(None))
    assert sf.sf_writef_int(h, buf, frames) == frames, name
    sf.sf_close(h)


for name in ["soft-1", "release"]:
    shutil.copyfile(os.path.join(src, name + ".wav"), os.path.join(out, name + ".wav"))
for name in ["soft-2", "hard", "pad"]:
    flac(name)
tone("long-low.wav", 28800, 130.81, WAV_16)
tone("long-high.flac", 36000, 523.25, FLAC_16)
tone("long-top.flac", 7200, 2093.0, FLAC_16)
for f in sorted(os.listdir(out)):
    data = open(os.path.join(out, f), "rb").read()
    print(f"{hashlib.sha256(data).hexdigest()}  {f} ({len(data)} bytes)")
