# The web-load suite's MP3

**In short:** `tone.mp3` is the plain file the browser suite `web-load` decodes and plays as a sound's take (GAME-80): a 440 Hz sine, 0.5 s long, half full scale, mono, at 48 kHz. Made for music2 on 2026-12-10, from numbers alone, and given away: CC0.

How it was made: the sine's 24,000 samples, as 16-bit numbers, encoded by LAME 3.100 (Ubuntu's `libmp3lame.so.0`, called from a few lines of Python) at 64 kbit/s, constant bit rate, mono, quality 2, with its LAME tag, which tells a decoder the encoder's delay and padding, so a browser gives back exactly 24,000 frames. 4,416 bytes.

The suite writes its WAVs itself, as 32-bit floats, which every browser decodes to the same bits. An MP3 can't be made by the repo without an encoder, so this one is kept.
