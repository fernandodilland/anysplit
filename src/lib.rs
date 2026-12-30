//! Checks in a test that a streaming parser gives the same result wherever its input is split.
//!
//! What arrives from a network comes in pieces, and it can be cut in any place: inside of a `ñ`,
//! between `\r` and `\n`, in the middle of a number. In the tests it comes in one piece, and a parser
//! that is wrong passes them.
//!
//! ```should_panic
//! // It is wrong: a character can be in two pieces.
//! fn read(pieces: &[&[u8]]) -> String {
//!     pieces.iter().map(|piece| String::from_utf8_lossy(piece)).collect()
//! }
//!
//! let text = anysplit::check("un niño", read);
//! assert_eq!(text, "un niño");
//! // the result is different if the input is split:
//! //   at byte 6, inside of 'ñ': "un ni\xc3" | "\xb1o"
//! // in one piece: "un niño"
//! //        split: "un ni��o"
//! ```
//!
//! # What it tries
//!
//! - Each place in which the input can be cut in two, if it has 2,000 bytes or fewer.
//! - Each way to cut it in three, if it has 200 or fewer.
//! - An empty piece in each place.
//! - One byte in each piece.
//! - Up to 1,000 splits in random places, which are the same each time that the test runs, with small
//!   and large pieces. A long input has fewer, so that it does not take too much time.
//!
//! If one changes the result, it takes out the cuts that are not needed and shows the others.
//!
//! # What to return
//!
//! What the parser found in the whole input: the events, the lines, the error. It has to be the same
//! wherever the input is split, so do not return what was found after each piece. If it cannot be
//! compared, return its `Debug` text.

#[cfg(feature = "tokio-util")]
mod codec;
mod reader;
mod search;
mod split;

#[cfg(feature = "tokio-util")]
pub use codec::check_codec;
pub use reader::Reader;
pub use split::Split;

use std::any::Any;
use std::fmt::Debug;
use std::iter::once;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Checks that `read` returns the same with any split of the input, and returns it.
///
/// `read` receives all the pieces, in order, and some of them can be empty. If that is the end for the
/// parser, skip them. It is called many times, and each one has to start with a new parser. For the
/// code that asks for the bytes, there is [`Reader`].
///
/// ```
/// let lines = anysplit::check(b"one\ntwo", |pieces| {
///     let (mut lines, mut line) = (Vec::new(), Vec::new());
///     for &byte in pieces.iter().copied().flatten() {
///         match byte {
///             b'\n' => lines.push(std::mem::take(&mut line)),
///             _ => line.push(byte),
///         }
///     }
///     lines.push(line);
///     lines
/// });
/// assert_eq!(lines, [b"one", b"two"]);
/// ```
///
/// # Panics
///
/// If a split changes the result, or if the parser panics with it. The message has the simplest one.
#[track_caller]
pub fn check<T: PartialEq + Debug>(input: impl AsRef<[u8]>, read: impl FnMut(&[&[u8]]) -> T) -> T {
    match find(input, read) {
        Ok(result) => result,
        Err(split) => panic!("{split}"),
    }
}

/// The same as [`check`], for a parser that receives text. The characters are not cut.
///
/// # Panics
///
/// If a split changes the result, or if the parser panics with it. The message has the simplest one.
#[track_caller]
pub fn check_str<T: PartialEq + Debug>(input: &str, mut read: impl FnMut(&[&str]) -> T) -> T {
    let places: Vec<usize> = input
        .char_indices()
        .map(|(start, _)| start)
        .skip(1)
        .collect();
    let result = run(input.as_bytes(), &places, |cuts| {
        let pieces: Vec<&str> = ranges(cuts, input.len())
            .map(|range| &input[range])
            .collect();
        read(&pieces)
    });
    match result {
        Ok(result) => result,
        Err(split) => panic!("{split}"),
    }
}

/// The same as [`check`], but it does not panic: for example, for a fuzzer.
///
/// # Errors
///
/// If a split changes the result, or if the parser panics with it.
pub fn find<T: PartialEq>(
    input: impl AsRef<[u8]>,
    mut read: impl FnMut(&[&[u8]]) -> T,
) -> Result<T, Split<T>> {
    let input = input.as_ref();
    let places: Vec<usize> = (1..input.len()).collect();
    run(input, &places, |cuts| {
        let pieces: Vec<&[u8]> = ranges(cuts, input.len())
            .map(|range| &input[range])
            .collect();
        read(&pieces)
    })
}

/// Searches for a split, with cuts in some of these places.
fn run<T: PartialEq>(
    input: &[u8],
    places: &[usize],
    mut read: impl FnMut(&[usize]) -> T,
) -> Result<T, Split<T>> {
    // If it panics here, it is not because of a split.
    let whole = read(&[]);
    let mut read = |cuts: &[usize]| catch_unwind(AssertUnwindSafe(|| read(cuts))).map_err(message);
    let is_same = |split: &Result<T, String>| split.as_ref().is_ok_and(|split| *split == whole);

    let again = read(&[]);
    let (cuts, split) = if is_same(&again) {
        let Some(cuts) = search::search(places, input.len(), |cuts| !is_same(&read(cuts))) else {
            return Ok(whole);
        };
        let split = read(&cuts);
        (cuts, split)
    } else {
        (Vec::new(), again)
    };
    Err(Split {
        input: input.to_vec(),
        cuts,
        whole,
        split,
    })
}

/// The pieces that these cuts make.
fn ranges(cuts: &[usize], length: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    let ends = cuts.iter().copied().chain(once(length));
    once(0)
        .chain(cuts.iter().copied())
        .zip(ends)
        .map(|(start, end)| start..end)
}

/// The one of a `panic!`, which is one of these two.
fn message(panic: Box<dyn Any + Send>) -> String {
    match panic.downcast::<String>() {
        Ok(text) => *text,
        Err(panic) => panic
            .downcast_ref::<&str>()
            .copied()
            .unwrap_or("without a message")
            .to_owned(),
    }
}
