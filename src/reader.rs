//! The input as a `Read`.

use std::io::{BufRead, Read, Result};

/// Some pieces as a [`Read`], for the code that asks for the bytes.
///
/// Each [`read`](Read::read) returns bytes of only one piece, as a socket does. The empty ones are
/// skipped, because in a `Read` they are the end.
///
/// ```
/// use std::io::{BufRead, Read};
///
/// // `read` can return fewer bytes than it is asked for, and this does not check it.
/// fn length(mut input: impl Read) -> u32 {
///     let mut bytes = [0; 4];
///     input.read(&mut bytes).unwrap();
///     u32::from_be_bytes(bytes)
/// }
///
/// let error = anysplit::find([0, 0, 1, 2], |pieces| length(anysplit::Reader::new(pieces)));
/// assert_eq!(error.unwrap_err().cuts, [1]);
/// ```
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    pieces: &'a [&'a [u8]],
    /// How much of the first one was read.
    read: usize,
}

impl<'a> Reader<'a> {
    /// Reads these pieces.
    #[must_use]
    pub fn new(pieces: &'a [&'a [u8]]) -> Self {
        Self { pieces, read: 0 }
    }
}

impl Read for Reader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize> {
        let count = self.fill_buf()?.read(buffer)?;
        self.consume(count);
        Ok(count)
    }
}

impl BufRead for Reader<'_> {
    fn fill_buf(&mut self) -> Result<&[u8]> {
        while let [first, rest @ ..] = self.pieces
            && self.read >= first.len()
        {
            self.pieces = rest;
            self.read = 0;
        }
        Ok(self.pieces.first().map_or(&[], |first| &first[self.read..]))
    }

    fn consume(&mut self, count: usize) {
        self.read += count;
    }
}
