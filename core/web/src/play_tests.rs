//! A page's glides without an engine (GAME-6): where a glide starts, each step, and what a set
//! while one runs does.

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
