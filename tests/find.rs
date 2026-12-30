//! The split that it finds, compared with all the ones that there are.

#![allow(missing_docs)]

use anysplit::{Split, check, check_str, find};
use proptest::prelude::*;
use std::cell::Cell;
use std::collections::HashSet;
use std::panic::catch_unwind;

/// Where the pieces are cut.
fn cuts(pieces: &[&[u8]]) -> Vec<usize> {
    let mut end = 0;
    let ends = pieces.iter().map(|piece| {
        end += piece.len();
        end
    });
    let mut cuts: Vec<usize> = ends.collect();
    cuts.pop();
    cuts
}

/// The simplest cuts that fail: the fewest and, among them, the first ones.
fn simplest(length: usize, fails: impl Fn(&[usize]) -> bool) -> Option<Vec<usize>> {
    let all = (1_u32..1 << (length - 1)).map(|set| {
        (1..length)
            .filter(|cut| set >> (cut - 1) & 1 == 1)
            .collect()
    });
    let failing = all.filter(|cuts: &Vec<usize>| fails(cuts));
    failing.min_by_key(|cuts| (cuts.len(), cuts.clone()))
}

fn found<T: PartialEq>(result: Result<T, Split<T>>) -> Option<Vec<usize>> {
    result.err().map(|split| split.cuts)
}

proptest! {
    /// It fails if it is cut in all of these places.
    #[test]
    fn needed_cuts(length in 2_usize..=12, places in prop::collection::btree_set(1_usize..12, 1..=5)) {
        let places: Vec<usize> = places.into_iter().filter(|&place| place < length).collect();
        prop_assume!(!places.is_empty());
        let fails = |cuts: &[usize]| places.iter().all(|place| cuts.contains(place));
        let result = find(vec![b'a'; length], |pieces| fails(&cuts(pieces)));
        prop_assert_eq!(found(result), Some(places.clone()));
        prop_assert_eq!(simplest(length, fails), Some(places));
    }

    /// It fails if it is cut in some places and not in others.
    #[test]
    fn not_all_of_the_cuts(length in 2_usize..=12, with in 0_u32..1 << 11, without in 0_u32..1 << 11) {
        let is_in = |set: u32, cut: usize| set >> (cut - 1) & 1 == 1;
        let fails = |cuts: &[usize]| {
            cuts.iter().any(|cut| (1..length).contains(cut))
                && (1..length).all(|cut| {
                    let is_cut = cuts.contains(&cut);
                    !(is_in(with, cut) && !is_cut || !is_in(with, cut) && is_in(without, cut) && is_cut)
                })
        };
        let result = found(find(vec![b'a'; length], |pieces| fails(&cuts(pieces))));
        let expected = simplest(length, fails);
        // With three cuts or more, it tries some of them and not all.
        if let Some(found) = &result {
            prop_assert!(fails(found));
            prop_assert_eq!(found.len(), expected.clone().unwrap().len());
        }
        if expected.as_ref().is_some_and(|cuts| cuts.len() <= 2) {
            prop_assert_eq!(result, expected);
        }
    }

    /// Some cuts are only needed because there are others.
    #[test]
    fn all_of_them_are_needed(
        places in prop::collection::btree_set(1_usize..12, 3..=5),
        needs in prop::collection::vec((1_usize..12, 1_usize..12), 0..6),
    ) {
        let fails = |cuts: &[usize]| {
            places.iter().all(|place| cuts.contains(place))
                && needs.iter().all(|(one, other)| !cuts.contains(one) || cuts.contains(other))
        };
        // The one with all the cuts fails.
        let cuts = found(find([b'a'; 12], |pieces| fails(&cuts(pieces)))).unwrap();
        prop_assert!(fails(&cuts));
        for index in 0..cuts.len() {
            let mut fewer = cuts.clone();
            fewer.remove(index);
            prop_assert!(!fails(&fewer), "{:?} and {:?}", cuts, fewer);
        }
    }

    /// It fails if one of the pieces has this length.
    #[test]
    fn a_piece_of_a_length(length in 2_usize..=12, size in 1_usize..12) {
        prop_assume!(size < length);
        let fails = |cuts: &[usize]| {
            let ends = cuts.iter().chain([&length]);
            [0].iter().chain(cuts).zip(ends).any(|(start, end)| end - start == size)
        };
        let result = find(vec![b'a'; length], |pieces| fails(&cuts(pieces)));
        prop_assert_eq!(found(result), simplest(length, fails));
    }

    /// The pieces always are the input.
    #[test]
    fn a_good_reader(input in prop::collection::vec(any::<u8>(), 0..300), text in ".{0,80}") {
        prop_assert_eq!(check(&input, |pieces| pieces.concat()), input);
        prop_assert_eq!(check_str(&text, |pieces| pieces.concat()), text);
    }
}

#[test]
fn an_empty_piece() {
    let last_is_empty = |pieces: &[&[u8]]| pieces.last().unwrap().is_empty();
    assert_eq!(found(find("abc", last_is_empty)), Some(vec![3]));
    let first_is_empty = |pieces: &[&[u8]]| pieces[0].is_empty();
    assert_eq!(found(find("abc", first_is_empty)), Some(vec![0]));
    let one_is_empty = |pieces: &[&[u8]]| pieces.windows(3).any(|three| three[1].is_empty());
    assert_eq!(found(find("abc", one_is_empty)), Some(vec![1, 1]));
    // There is always only one piece, and it is empty.
    assert_eq!(found(find("", |pieces| pieces.len())), Some(vec![0]));
    assert_eq!(find("", |pieces| pieces.concat()), Ok(vec![]));
}

/// The cuts that are needed are far from each other, in an input for which it does not try all of them.
#[test]
fn a_long_input() {
    let input = vec![b'a'; 50_000];
    for places in [vec![41_017], vec![3, 41_017], vec![9, 10, 20_000, 49_999]] {
        let result = find(&input, |pieces| {
            let cuts = cuts(pieces);
            places.iter().all(|place| cuts.binary_search(place).is_ok())
        });
        assert_eq!(found(result), Some(places));
    }
    // It fails only with large pieces.
    let result = find(&input, |pieces| {
        pieces.len() > 1 && pieces.iter().any(|piece| piece.len() > 20_000)
    });
    assert_eq!(found(result).unwrap().len(), 1);
    // Or only with small ones, and if there are not two together.
    let result = find(&input, |pieces| {
        pieces
            .windows(3)
            .any(|three| three[0].len() > 1 && three[1].len() == 1 && three[2].len() > 1)
    });
    let cuts = found(result).unwrap();
    assert_eq!((cuts.len(), cuts[1] - cuts[0]), (2, 1));
}

/// It has to try pieces of all the sizes, and some that are empty.
#[test]
fn a_long_input_with_other_sizes() {
    let input = vec![b'a'; 50_000];
    let result = find(&input, |pieces| (10..=40).contains(&pieces.len()));
    assert_eq!(found(result).unwrap().len(), 9);
    let result = find(&input, |pieces| {
        pieces.len() > 5 && pieces.iter().filter(|piece| piece.is_empty()).count() == 1
    });
    assert_eq!(found(result).unwrap().len(), 5);
    // It shows one of the first ones.
    let cuts = found(find(&input, |pieces| pieces[0].len() % 7 == 3)).unwrap();
    assert!(cuts.len() == 1 && cuts[0] < 5_000, "{cuts:?}");
}

/// What it promises in the documentation.
#[test]
fn what_it_tries() {
    let tried = |length: usize| {
        let mut all = Vec::new();
        check(vec![b'a'; length], |pieces| all.push(cuts(pieces)));
        all
    };
    let all: HashSet<_> = tried(200).into_iter().collect();
    for first in 1..200 {
        assert!(all.contains(&vec![first]), "{first}");
        assert!(
            (first..200).all(|second| all.contains(&vec![first, second])),
            "{first}"
        );
    }
    assert!(all.contains(&(1..200).collect::<Vec<_>>()));
    let all: HashSet<_> = tried(2_000).into_iter().collect();
    assert!((1..2_000).all(|cut| all.contains(&vec![cut]) && all.contains(&vec![cut, cut])));
    assert!(all.contains(&vec![0]) && all.contains(&vec![2_000]));
    // The same each time.
    assert_eq!(tried(300), tried(300));
    // A long one has fewer.
    assert!((100..200).contains(&tried(100_000).len()));
}

#[test]
fn it_panics() {
    let read = |pieces: &[&[u8]]| {
        assert!(pieces.len() < 2, "there are {}", pieces.len());
        1
    };
    let split = find("abc", read).unwrap_err();
    assert_eq!(
        (split.cuts, split.whole, split.split),
        (vec![1], 1, Err("there are 2".to_owned()))
    );
    let split = find("abc", |pieces| assert!(pieces.len() < 2, "fixed")).unwrap_err();
    assert_eq!(split.split, Err("fixed".to_owned()));
    // It is not because of a split.
    let whole = catch_unwind(|| find("abc", |_| -> u8 { panic!("always") }));
    assert_eq!(whole.unwrap_err().downcast_ref::<&str>(), Some(&"always"));
}

#[test]
fn it_is_not_always_the_same() {
    let count = Cell::new(0);
    let split = find("abc", |_| count.replace(count.get() + 1)).unwrap_err();
    assert_eq!((split.cuts, split.whole, split.split), (vec![], 0, Ok(1)));
    assert_eq!(found(find("abc", |_| f64::NAN)), Some(vec![]));
}
