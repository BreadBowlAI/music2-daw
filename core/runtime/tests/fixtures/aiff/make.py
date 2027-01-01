#!/usr/bin/env python3
# In short: makes the AIFF files beside it with libsndfile, a writer of AIFF that isn't music2's.
# The tests of FMT-24 bring each in and check its samples against the WAV of the same numbers: the
# ones in `../flac/` (its `make.py` makes the same numbers), and `32bit-mono.wav` here, as a FLAC
# has no 32 bits. Run it again only to change them: `python3 make.py` in this folder.
#
# Each file: 4,800 frames at 48 kHz, a sine with a little noise, and the loudest and quietest
# numbers its bits hold. `float.aifc` and `ima4.aifc` are two kinds music2 refuses.
import ctypes, math, os

sf = ctypes.CDLL("libsndfile.so.1")


class Info(ctypes.Structure):
    _fields_ = [("frames", ctypes.c_int64), ("samplerate", ctypes.c_int), ("channels", ctypes.c_int),
                ("format", ctypes.c_int), ("sections", ctypes.c_int), ("seekable", ctypes.c_int)]


sf.sf_open.restype = ctypes.c_void_p
sf.sf_open.argtypes = [ctypes.c_char_p, ctypes.c_int, ctypes.POINTER(Info)]
sf.sf_writef_int.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_int), ctypes.c_int64]
sf.sf_writef_int.restype = ctypes.c_int64
sf.sf_close.argtypes = [ctypes.c_void_p]
sf.sf_strerror.restype = ctypes.c_char_p
sf.sf_strerror.argtypes = [ctypes.c_void_p]

WRITE, WAV, AIFF, LITTLE = 0x20, 0x010000, 0x020000, 0x10000000
PCM = {8: 0x0001, 16: 0x0002, 24: 0x0003, 32: 0x0004}
FLOAT, IMA4 = 0x0006, 0x0012
FRAMES, RATE = 4800, 48000


def samples(bits, channels, frames=FRAMES):
    top = (1 << (bits - 1)) - 1
    seed, out = 12345, []
    for f in range(frames):
        for c in range(channels):
            seed = (seed * 1103515245 + 12345) & 0x7FFFFFFF
            noise = (seed >> 8) % 33 - 16 if bits > 8 else (seed >> 8) % 3 - 1
            v = int(round(top * 0.5 * math.sin(2 * math.pi * 440 * (c + 1) * f / RATE))) + noise
            if f == 10 + c:
                v = top
            if f == 20 + c:
                v = -top - 1
            out.append(max(-top - 1, min(top, v)))
    return out


def write(name, kind, bits, channels, frames=FRAMES):
    info = Info(0, RATE, channels, kind, 0, 0)
    h = sf.sf_open(os.path.join(os.path.dirname(os.path.abspath(__file__)), name).encode(), WRITE, ctypes.byref(info))
    assert h, (name, sf.sf_strerror(None))
    # libsndfile's int calls take 32-bit numbers: a 16-bit sample is its top 16 bits, exactly.
    values = [v << (32 - bits) for v in samples(bits, channels, frames)]
    assert sf.sf_writef_int(h, (ctypes.c_int * len(values))(*values), frames) == frames, name
    assert sf.sf_close(h) == 0, name


for bits, channels, name in [(8, 1, "8bit-mono"), (16, 2, "16bit-stereo"), (16, 3, "16bit-3ch"), (24, 2, "24bit-stereo"), (32, 1, "32bit-mono")]:
    write(name + ".aiff", AIFF | PCM[bits], bits, channels)
write("32bit-mono.wav", WAV | PCM[32], 32, 1)
write("16bit-stereo-little.aifc", AIFF | LITTLE | PCM[16], 16, 2)
write("float.aifc", AIFF | FLOAT, 16, 1, 128)
write("ima4.aifc", AIFF | IMA4, 16, 1, 128)
