# Audio from an agent’s listen

**In short** — Save the mix that reaches the meters. An agent with audio input can hear one passage or compare it with a proposed edit. Only the musician controls playback.

## One passage

`m2 listen . --bars 5-8 --audio ../verse.wav` writes a fresh stereo WAV outside the project. Use the same 24-bit writer as export. Pass it only the frames the mix meter counts, after latency, excluding warm-up. A long listen streams in blocks. Metering alone keeps its old path and output.

## Two takes

`m2 listen . --bars 5-8 --with idea.json --compare ../test` makes a fresh folder with `before.wav` and `after.wav`. Each uses the same bars in its own revision, including any tempo change. The JSON report names the files and gives the frame counts and rates alongside the existing measurements and exactness flags. A failed listen cleans up its own outputs. Neither command changes the song or undo history.

Keep the recorded levels. Match playback gain outside the song for a preference test. Check the original levels too. Blind order and automatic level matching can come later.

## Boundaries

Use the existing offline taps and checked transaction (AGENT-7). Keep the two bars of preroll and report approximate tails (RENDER-4 and RENDER-5). A full export still starts at zero. All interpretation happens in the agent’s environment. When it cannot receive audio, report measurements and ask the musician to listen.
