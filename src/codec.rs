//! For the `Decoder` of `tokio-util`.

use bytes::BytesMut;
use std::fmt::{Debug, Display};
use tokio_util::codec::Decoder;

/// Checks a [`Decoder`], which receives the input as [`Framed`](tokio_util::codec::Framed) gives it:
/// [`decode`](Decoder::decode) after each piece, while it returns something, and
/// [`decode_eof`](Decoder::decode_eof) at the end.
///
/// `new` makes a decoder, and it is called once for each split. Returns the result with the input in one
/// piece: the frames and, if there is an error, its message at the end.
///
/// # Panics
///
/// If a split changes the result. The message has the simplest one.
#[track_caller]
pub fn check_codec<D>(
    input: impl AsRef<[u8]>,
    mut new: impl FnMut() -> D,
) -> Vec<Result<D::Item, String>>
where
    D: Decoder,
    D::Item: PartialEq + Debug,
    D::Error: Display,
{
    crate::check(input, |pieces| {
        let mut codec = new();
        let mut buffer = BytesMut::new();
        let mut frames = Vec::new();
        for index in 0..=pieces.len() {
            if let Some(piece) = pieces.get(index) {
                buffer.extend_from_slice(piece);
            }
            loop {
                let frame = if index < pieces.len() {
                    codec.decode(&mut buffer)
                } else {
                    codec.decode_eof(&mut buffer)
                };
                match frame {
                    Ok(Some(frame)) => frames.push(Ok(frame)),
                    Ok(None) => break,
                    Err(error) => {
                        frames.push(Err(error.to_string()));
                        return frames;
                    }
                }
            }
        }
        frames
    })
}
