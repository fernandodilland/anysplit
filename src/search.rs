//! Which cuts are tried, and how the ones that fail are made simpler.
//!
//! A list of cuts has positions of the input, in order. One that is repeated makes an empty piece.

/// Up to this many bytes, each cut in two pieces is tried.
const EACH_CUT: usize = 2_000;

/// Up to this many, each cut in three pieces too.
const EACH_PAIR: usize = 200;

/// How many bytes are given to the reader in each kind of trial, more or less.
const WORK: usize = EACH_CUT * EACH_CUT;

/// The trials with cuts in random places.
const MOST_TRIALS: usize = 1_000;
const FEWEST_TRIALS: usize = 30;

/// Looks for the simplest cuts that fail. `inner` are the places in which it can be cut, without the
/// start and the end, and `length` is the one of the input.
pub(crate) fn search(
    inner: &[usize],
    length: usize,
    mut fails: impl FnMut(&[usize]) -> bool,
) -> Option<Vec<usize>> {
    let mut random = Random(0);
    let trials = |most: usize| (WORK / length.max(1)).clamp(FEWEST_TRIALS, most);

    let singles: Vec<usize> = if length <= EACH_CUT {
        inner.to_vec()
    } else {
        let mut some: Vec<_> = (0..trials(EACH_CUT))
            .map(|_| inner[random.below(inner.len())])
            .collect();
        some.sort_unstable();
        some
    };
    if let Some(&cut) = singles.iter().find(|&&cut| fails(&[cut])) {
        return Some(vec![cut]);
    }
    if length <= EACH_PAIR {
        for (index, &first) in inner.iter().enumerate() {
            for &second in &inner[index + 1..] {
                if fails(&[first, second]) {
                    return Some(vec![first, second]);
                }
            }
        }
    }
    let pairs = singles.iter().map(|&cut| vec![cut, cut]);
    let mut empty = [vec![0], vec![length]].into_iter().chain(pairs);
    if let Some(cuts) = empty.find(|cuts| fails(cuts)) {
        return Some(cuts);
    }
    if fails(inner) {
        return Some(reduce(inner.to_vec(), fails));
    }
    // From pieces of 2 bytes to pieces as large as the input, more or less.
    let sizes = length.max(4).ilog2() as usize;
    for trial in 0..trials(MOST_TRIALS) {
        let size = 2 << (trial % sizes);
        let has_empty = trial % 4 == 3;
        let mut cuts = Vec::new();
        for &cut in inner {
            if random.below(size) == 0 {
                cuts.push(cut);
                if has_empty && random.below(4) == 0 {
                    cuts.push(cut);
                }
            }
        }
        if fails(&cuts) {
            return Some(reduce(cuts, fails));
        }
    }
    None
}

/// Takes out cuts, first many and then one by one, until all the ones that are left are needed.
///
/// It is the idea of A. Zeller and R. Hildebrandt, "Simplifying and Isolating Failure-Inducing
/// Input", IEEE Transactions on Software Engineering 28 (2), 2002, <https://doi.org/10.1109/32.988498>.
fn reduce(mut cuts: Vec<usize>, mut fails: impl FnMut(&[usize]) -> bool) -> Vec<usize> {
    let mut size = cuts.len().div_ceil(2);
    loop {
        let before = cuts.len();
        let mut start = 0;
        while start < cuts.len() {
            let end = (start + size).min(cuts.len());
            let fewer = [&cuts[..start], &cuts[end..]].concat();
            if fails(&fewer) {
                cuts = fewer;
            } else {
                start = end;
            }
        }
        if size > 1 {
            size = size.div_ceil(2);
        } else if cuts.len() == before {
            return cuts;
        }
    }
}

/// `SplitMix64`: G. L. Steele, D. Lea and C. H. Flood, "Fast Splittable Pseudorandom Number
/// Generators", OOPSLA 2014, <https://doi.org/10.1145/2660193.2660195>. It always starts with the same
/// number, so that a test always does the same.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= mixed >> 31;
        // The limit is not zero, and the rest is smaller than it.
        usize::try_from(mixed % limit as u64).unwrap_or(0)
    }
}
