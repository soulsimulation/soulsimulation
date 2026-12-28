//! Chance (#2785): which outcome of a weighted list the world draws as an effect lands. A draw is asked under an id
//! nothing else in the world's life has (one minted for it), at the instant of its effect, so no two are the same and
//! the same world run again draws the same. What it wrote is in the log: a restart and a replay read it and draw nothing.

use replica::ids::Id;
use replica::roam::mix;
use replica::time::Micros;

/// What a draw is mixed with, that it is no other thing's of the same numbers.
const DRAW: u64 = 0x6472_6177;

/// A whole number below `n` (above zero), each as likely as any other, for the draw named `key` at `at`.
pub(super) fn below(key: Id, at: Micros, n: u64) -> u64 {
    let scope = u128::from_be_bytes(key.scope().0);
    let seed = (scope >> 64) as u64 ^ scope as u64;
    let counter = key.counter().cast_signed();
    // The numbers past the last whole round of `n` would favour the first ones: such a one is drawn again.
    let rounds = u64::MAX - u64::MAX % n;
    let mut r = mix(seed, counter, at, DRAW);
    while r >= rounds {
        r = mix(r, counter, at, DRAW);
    }
    r % n
}

/// The first of `weights` whose running total passes `r`, a number below their total.
pub(super) fn pick(weights: &[u64], r: u64) -> Option<usize> {
    let mut total = 0u64;
    weights.iter().position(|w| {
        total = total.saturating_add(*w);
        r < total
    })
}

#[cfg(test)]
mod tests {
    use replica::ids::{Minter, Scope};

    use super::*;

    /// Ten thousand throws of a die with one heavy side: each side comes as often as it weighs (chi-square at 5 sides
    /// under 20.5, one in a thousand), and the same ids draw the same again.
    #[test]
    fn i11548_ten_thousand_draws_come_as_they_weigh() {
        let weights = [1u64, 1, 1, 1, 1, 5];
        let throws = || {
            let mut m = Minter::new(Scope([7; 16]));
            let mut came = [0u64; 6];
            for t in 0..10_000 {
                let r = below(m.mint().unwrap(), t * 50_000, 10);
                came[pick(&weights, r).unwrap()] += 1;
            }
            came
        };
        let came = throws();
        let chi: f64 = weights
            .iter()
            .zip(came)
            .map(|(w, n)| {
                let due = *w as f64 * 1_000.0;
                (n as f64 - due).powi(2) / due
            })
            .sum();
        println!("#11548: {came:?} of 10,000, chi-square {chi:.2}");
        assert!(chi < 20.5, "{came:?}");
        assert_eq!(came, throws());
        assert_eq!(pick(&[0, 3, 0], 0), Some(1), "nothing that weighs nothing");
        assert_eq!(pick(&[0, 0], 0), None);
    }
}
