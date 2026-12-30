//! The decoders of `tokio-util`, and some that are wrong.

#![allow(missing_docs)]
#![cfg(feature = "tokio-util")]

use anysplit::check_codec;
use bytes::{Buf, BytesMut};
use std::io::Error;
use std::panic::catch_unwind;
use tokio_util::codec::{AnyDelimiterCodec, Decoder, LengthDelimitedCodec, LinesCodec};

#[test]
fn the_ones_of_tokio_util() {
    let lines = check_codec("uno\r\ndos ñ\n\nfin\r", LinesCodec::new);
    assert_eq!(
        lines,
        ["uno", "dos ñ", "", "fin"].map(|line| Ok(line.to_owned()))
    );
    let frames = check_codec(
        b"\0\0\0\x03abc\0\0\0\0\0\0\0\x01z",
        LengthDelimitedCodec::new,
    );
    assert_eq!(
        frames
            .into_iter()
            .map(|frame| frame.unwrap().len())
            .collect::<Vec<_>>(),
        [3, 0, 1]
    );
    // The error is the last one.
    let frames = check_codec(b"\0\0\0\x01z\0\0", LengthDelimitedCodec::new);
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1], Err("bytes remaining on stream".to_owned()));
    let words = check_codec("a b;c", || {
        AnyDelimiterCodec::new(b" ;".to_vec(), Vec::new())
    });
    assert_eq!(words.len(), 3);
}

/// The first byte is the length of the frame.
struct Frames {
    waits: bool,
}

impl Decoder for Frames {
    type Item = Vec<u8>;
    type Error = Error;

    fn decode(&mut self, buffer: &mut BytesMut) -> Result<Option<Vec<u8>>, Error> {
        let Some(&length) = buffer.first() else {
            return Ok(None);
        };
        if self.waits && buffer.len() <= length.into() {
            return Ok(None);
        }
        if length == 0 {
            return Err(Error::other("without length"));
        }
        buffer.advance(1);
        let end = buffer.len().min(length.into());
        Ok(Some(buffer.split_to(end).to_vec()))
    }
}

#[test]
fn one_that_does_not_wait() {
    let input = b"\x02ab\x01c";
    let frames = check_codec(input, || Frames { waits: true });
    assert_eq!(
        frames.into_iter().map(Result::unwrap).collect::<Vec<_>>(),
        [b"ab".to_vec(), b"c".to_vec()]
    );
    let panic = catch_unwind(|| check_codec(input, || Frames { waits: false })).unwrap_err();
    let text = panic.downcast::<String>().unwrap();
    assert!(
        text.contains("at byte 1: \"\\u{2}\" | \"ab\\u{1}c\"\n"),
        "{text}"
    );
    assert!(text.contains("split: [Ok([]), "), "{text}");
}

/// It stops at the first one, as `Framed`.
#[test]
fn an_error() {
    let frames = check_codec(b"\x01a\0\x01b", || Frames { waits: true });
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1], Err("without length".to_owned()));
}
