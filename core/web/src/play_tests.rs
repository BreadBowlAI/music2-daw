//! A page's glides without an engine (GAME-6): where a glide starts, each step, and what a set
//! while one runs does.

use m2_runtime::{Jump, Run, Runs};

use super::*;

const RATE: f64 = 48_000.0;
/// 6 blocks of 128 frames at 48 kHz.
const SIX: f64 = 768.0 / RATE;

/// Every write `g`'s next `n` block lines make: (cells, value).
fn lines(g: &mut Glides, n: usize) -> Vec<Vec<(Vec<u32>, f64)>> {
    (0..n)
        .map(|_| {
            let mut out = vec![];
            g.step(|cells, v| out.push((cells.iter().map(|c| c.0).collect(), v)));
            out
        })
        .collect()
}

fn cells(ids: &[u32]) -> Vec<CellId> {
    ids.iter().map(|&i| CellId(i)).collect()
}

// GAME-6: a glide starts where its value's cells are (as built, the first time) and steps to its
// end, one step a block line, every cell of the value each time; then it is gone.
#[test]
fn a_glide_steps_every_cell_of_its_value_from_where_they_are() {
    let mut g = Glides::default();
    assert_eq!(g.set(cells(&[3, 7]), 0.0, 1.0, SIX, RATE), None, "no write now: the glide writes");
    let got = lines(&mut g, 7);
    let want: Vec<Vec<(Vec<u32>, f64)>> = (1..=6).map(|k| vec![(vec![3, 7], k as f64 / 6.0)]).chain([vec![]]).collect();
    assert_eq!(got, want);
    // The next starts where it arrived.
    g.set(cells(&[3, 7]), 0.0, 0.0, SIX, RATE);
    assert_eq!(lines(&mut g, 1), [vec![(vec![3, 7], 1.0 - 1.0 / 6.0)]]);
}

// GAME-6: a set while a glide runs starts from where the glide is: another glide from there, or,
// without `over`, the value at the next block line, and the glide ends. Another value's glide goes on.
#[test]
fn a_set_while_a_glide_runs_starts_from_where_it_is() {
    let mut g = Glides::default();
    g.set(cells(&[0]), 0.2, 0.8, SIX, RATE);
    g.set(cells(&[1]), 5.0, 6.0, SIX, RATE);
    lines(&mut g, 2);
    // Two steps of six from 0.2 to 0.8: at 0.4. Back down to 0 over six steps from there.
    g.set(cells(&[0]), 0.2, 0.0, SIX, RATE);
    let next = lines(&mut g, 1);
    let at = 0.2 + (0.8 - 0.2) * (2.0 / 6.0);
    assert_eq!(next, [vec![(vec![1], 5.0 + 3.0 / 6.0), (vec![0], at + (0.0 - at) * (1.0 / 6.0))]]);
    // Without over: the value now, and that glide is over; the other goes on.
    assert_eq!(g.set(cells(&[0]), 0.2, 0.5, 0.0, RATE), Some(0.5));
    assert_eq!(lines(&mut g, 1), [vec![(vec![1], 5.0 + 4.0 / 6.0)]]);
    // And the next glide of it starts at what was set.
    g.set(cells(&[0]), 0.2, 1.0, SIX, RATE);
    assert_eq!(lines(&mut g, 1)[0].iter().find(|(c, _)| c == &[0]).map(|w| w.1), Some(0.5 + 0.5 / 6.0));
}

/// The lines of `runs` (GAME-15) in a song at 120 BPM in 4/4 with parts by frames, from `now`.
fn told(runs: &[Run], parts: &[(u64, u64)], landed: Option<u32>, now: &mut Option<usize>) -> Vec<(u32, LineKind)> {
    let arr = m2_song::Arrangement::default();
    let mut r = Runs::one(runs[0]);
    for run in &runs[1..] {
        r.push(*run);
    }
    let mut out = vec![];
    let tempo = arr.tempo_map();
    lines_of(&r, &Grid { tempo: &tempo, arr: &arr, rate: RATE, parts }, landed, now, &mut |l| out.push((l.off, l.kind)));
    out
}

fn run(off: u32, n: u32, at: u64, jump: Jump) -> Run {
    Run { off, n, at, moving: true, jump }
}

// GAME-15: a block's lines are the grid's in its runs, a bar line a beat line too; a part is told
// where playing starts in one, where the song plays on into the next, and where a move lands, but
// not at a loop's wrap to the start of the part it loops. 120 BPM: a beat is 24,000 frames.
#[test]
fn a_blocks_lines_and_parts_are_told_where_they_play() {
    let parts = [(0, 192_000), (192_000, 384_000)];
    let mut now = None;
    // Play starts at 0: the first part, a bar and a beat, there.
    let first = told(&[run(0, 128, 0, Jump::Start)], &parts, None, &mut now);
    assert_eq!(first, [(0, LineKind::Part(0)), (0, LineKind::Bar(1)), (0, LineKind::Beat(0.0))]);
    assert_eq!(now, Some(0));
    // A beat inside a block, at its frame.
    assert_eq!(told(&[run(0, 128, 23_936, Jump::None)], &parts, None, &mut now), [(64, LineKind::Beat(1.0))]);
    // On into the next part, at its marker: bar 3.
    assert_eq!(
        told(&[run(0, 128, 191_900, Jump::None)], &parts, None, &mut now),
        [(100, LineKind::Part(1)), (100, LineKind::Bar(3)), (100, LineKind::Beat(8.0))]
    );
    // A loop's wrap back to the start of the part it plays: lines, no part.
    assert_eq!(
        told(&[run(0, 28, 383_972, Jump::None), run(28, 100, 192_000, Jump::Wrap)], &parts, None, &mut now),
        [(28, LineKind::Bar(3)), (28, LineKind::Beat(8.0))]
    );
    // A move that lands there, the same part: it is told.
    assert_eq!(
        told(&[run(0, 28, 383_972, Jump::None), run(28, 100, 192_000, Jump::Wrap)], &parts, Some(28), &mut now),
        [(28, LineKind::Part(1)), (28, LineKind::Bar(3)), (28, LineKind::Beat(8.0))]
    );
    // A move to another part, mid-block and between lines.
    assert_eq!(
        told(&[run(0, 50, 200_000, Jump::None), run(50, 78, 1_000, Jump::Wrap)], &parts, Some(50), &mut now),
        [(50, LineKind::Part(0))]
    );
    // Stopped: nothing, and playing again in a part tells it.
    assert_eq!(told(&[Run { off: 0, n: 128, at: 5_000, moving: false, jump: Jump::Stop }], &parts, None, &mut now), []);
    assert_eq!(now, None);
    assert_eq!(told(&[run(0, 128, 5_000, Jump::Start)], &parts, None, &mut now), [(0, LineKind::Part(0))]);
    // Past the last part: none, and nothing told of it.
    now = Some(1);
    assert_eq!(told(&[run(0, 128, 383_950, Jump::None)], &parts, None, &mut now), [(50, LineKind::Bar(5)), (50, LineKind::Beat(16.0))]);
    assert_eq!(now, None);
}
