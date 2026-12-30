//! What is told when a split changes the result.

use std::fmt::{self, Debug};

/// A split of the input that changes the result. It is the simplest one that was found.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Split<T> {
    /// The input.
    pub input: Vec<u8>,
    /// Where it is cut, in bytes. If a position is repeated, or if it is the start or the end, there
    /// is an empty piece. If there are none, the result is not always the same without a split.
    pub cuts: Vec<usize>,
    /// The result with the input in one piece.
    pub whole: T,
    /// The result with the split, or the message if it panicked.
    pub split: Result<T, String>,
}

/// How many bytes of each side of a cut are shown.
const SIDE: usize = 24;

/// How many letters of a result are shown.
const RESULT: usize = 400;

impl<T: Debug> fmt::Display for Split<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.cuts.is_empty() {
            f.write_str("the result is not always the same, and the input is not split:")?;
        } else {
            f.write_str("the result is different if the input is split:")?;
        }
        let mut start = 0;
        for same in self.cuts.chunk_by(|a, b| a == b) {
            let cut = same[0];
            let after = self.cuts.iter().find(|&&other| other > cut);
            let end = after.map_or(self.input.len(), |&end| end);
            let empty = if same.len() > 1 { " | \"\"" } else { "" };
            let what = if same.len() > 1 || cut == 0 || cut == self.input.len() {
                ", with an empty piece".to_owned()
            } else {
                what_is_at(&self.input, cut)
            };
            let left = &self.input[start.max(cut.saturating_sub(SIDE))..cut];
            let right = &self.input[cut..end.min(cut + SIDE)];
            let before = if cut - start > SIDE { "…" } else { "" };
            let more = if end - cut > SIDE { "…" } else { "" };
            write!(
                f,
                "\n  at byte {cut}{what}: {before}{}{empty} | {}{more}",
                show(left),
                show(right)
            )?;
            start = cut;
        }
        let whole = format!("{:?}", self.whole);
        let split = match &self.split {
            Ok(result) => format!("{result:?}"),
            Err(message) => format!("it panics: {message}"),
        };
        let same = whole
            .chars()
            .zip(split.chars())
            .take_while(|(a, b)| a == b)
            .count();
        write!(f, "\nin one piece: {}", part(&whole, same))?;
        write!(f, "\n       split: {}", part(&split, same))
    }
}

impl<T: Debug> std::error::Error for Split<T> {}

/// As text if it is, or with the bytes that are not.
fn show(bytes: &[u8]) -> String {
    match str::from_utf8(bytes) {
        Ok(text) => format!("{text:?}"),
        Err(_) => format!("\"{}\"", bytes.escape_ascii()),
    }
}

/// What a cut separates, if it is something.
fn what_is_at(input: &[u8], cut: usize) -> String {
    if input[cut - 1] == b'\r' && input[cut] == b'\n' {
        return ", between \\r and \\n".to_owned();
    }
    // A character has 4 bytes or fewer.
    for start in cut.saturating_sub(3)..cut {
        for end in cut + 1..=(start + 4).min(input.len()) {
            if let Ok(text) = str::from_utf8(&input[start..end])
                && let Some(character) = text.chars().next()
                && character.len_utf8() == end - start
            {
                return format!(", inside of {character:?}");
            }
        }
    }
    String::new()
}

/// The part of a long result in which it starts to be different.
fn part(result: &str, same: usize) -> String {
    let skip = if same > RESULT / 2 {
        same - RESULT / 4
    } else {
        0
    };
    let mut letters = result.chars().skip(skip);
    let shown: String = letters.by_ref().take(RESULT).collect();
    let before = if skip > 0 { "…" } else { "" };
    let after = if letters.next().is_some() { "…" } else { "" };
    format!("{before}{shown}{after}")
}
