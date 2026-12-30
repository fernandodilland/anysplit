//! A parser of server-sent events that is wrong, and the same one after it is corrected.
//!
//! ```sh
//! cargo run --example events
//! ```

use std::mem::take;

/// Each event is some lines, and an empty one is the end.
#[derive(Default)]
struct Parser {
    line: Vec<u8>,
    data: Vec<String>,
    /// The last byte was `\r`, and a `\n` after it is a part of the same end of line.
    after_return: bool,
}

impl Parser {
    fn push(&mut self, piece: &[u8], is_correct: bool) -> Vec<String> {
        let mut events = Vec::new();
        for &byte in piece {
            let is_same_end = take(&mut self.after_return) && byte == b'\n';
            match byte {
                _ if is_same_end => {}
                b'\r' | b'\n' => {
                    self.after_return = byte == b'\r';
                    let line = take(&mut self.line);
                    match line.strip_prefix(b"data: ") {
                        Some(data) => self.data.push(String::from_utf8_lossy(data).into_owned()),
                        None if line.is_empty() && !self.data.is_empty() => {
                            events.push(take(&mut self.data).join("\n"));
                        }
                        None => {}
                    }
                }
                _ => self.line.push(byte),
            }
        }
        if !is_correct {
            // The mistake: it forgets it at the end of each piece.
            self.after_return = false;
        }
        events
    }
}

fn main() {
    let input = "data: un niño\r\ndata: y una niña\r\n\r\ndata: fin\r\n\r\n";
    let read = |is_correct: bool| {
        move |pieces: &[&[u8]]| {
            let mut parser = Parser::default();
            let events = pieces
                .iter()
                .flat_map(|piece| parser.push(piece, is_correct));
            events.collect::<Vec<_>>()
        }
    };
    match anysplit::find(input, read(false)) {
        Ok(events) => println!("It is correct: {events:?}"),
        Err(split) => println!("{split}\n"),
    }
    println!(
        "After it is corrected: {:?}",
        anysplit::check(input, read(true))
    );
}
