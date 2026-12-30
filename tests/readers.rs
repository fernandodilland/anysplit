//! Parsers that are wrong, one of each kind, and what is said of them.

#![allow(missing_docs)]

use anysplit::{Reader, check, check_str, find};
use std::io::{BufRead, Read};
use std::panic::{UnwindSafe, catch_unwind};

fn message<T>(check: impl FnOnce() -> T + UnwindSafe) -> String {
    let Err(panic) = catch_unwind(check) else {
        panic!("it did not fail");
    };
    *panic.downcast().unwrap()
}

/// Each piece on its own.
fn lossy(pieces: &[&[u8]]) -> String {
    pieces
        .iter()
        .map(|piece| String::from_utf8_lossy(piece))
        .collect()
}

/// The line ends are `\r`, `\n` and `\r\n`, but it only looks inside of a piece.
fn lines(pieces: &[&[u8]]) -> Vec<String> {
    let mut lines = vec![String::new()];
    for piece in pieces {
        let mut bytes = piece.iter().peekable();
        while let Some(&byte) = bytes.next() {
            match byte {
                b'\r' | b'\n' => {
                    if byte == b'\r' {
                        bytes.next_if_eq(&&b'\n');
                    }
                    lines.push(String::new());
                }
                _ => lines.last_mut().unwrap().push(byte.into()),
            }
        }
    }
    lines
}

/// A piece without bytes is the end.
fn until_empty(pieces: &[&[u8]]) -> usize {
    pieces
        .iter()
        .take_while(|piece| !piece.is_empty())
        .map(|piece| piece.len())
        .sum()
}

#[test]
fn a_character() {
    let text = "un niño y una niña";
    let expected = "the result is different if the input is split:
  at byte 6, inside of 'ñ': \"un ni\\xc3\" | \"\\xb1o y una ni\\xc3\\xb1a\"
in one piece: \"un niño y una niña\"
       split: \"un ni\u{fffd}\u{fffd}o y una niña\"";
    assert_eq!(message(|| check(text, lossy)), expected);
    assert_eq!(check("un nino", lossy), "un nino");
    for (text, what) in [
        ("a\u{feff}", r"inside of '\u{feff}'"),
        ("😀", "inside of '😀'"),
        ("日本", "inside of '日'"),
    ] {
        assert!(message(|| check(text, lossy)).contains(what), "{text}");
    }
    for cut in 1..4 {
        let split = find("a😀b", |pieces| pieces[0].len() == cut + 1).unwrap_err();
        let expected = format!("at byte {}, inside of '😀'", cut + 1);
        assert!(split.to_string().contains(&expected), "{split}");
    }
    // The bytes that are not a character do not have a name.
    let split = find(b"\xc3\xff", |pieces| pieces.len()).unwrap_err();
    assert!(
        split.to_string().contains(r#"at byte 1: "\xc3" | "\xff""#),
        "{split}"
    );
}

#[test]
fn the_end_of_a_line() {
    let expected = "the result is different if the input is split:
  at byte 4, between \\r and \\n: \"one\\r\" | \"\\ntwo\"
in one piece: [\"one\", \"two\"]
       split: [\"one\", \"\", \"two\"]";
    assert_eq!(message(|| check("one\r\ntwo", lines)), expected);
    assert_eq!(check("one\rtwo\n", lines), ["one", "two", ""]);
}

#[test]
fn an_empty_piece() {
    let expected = "the result is different if the input is split:
  at byte 0, with an empty piece: \"\" | \"ab\"
in one piece: 2
       split: 0";
    assert_eq!(message(|| check("ab", until_empty)), expected);
    let text = message(|| check("ab", |pieces| !pieces.last().unwrap().is_empty()));
    assert!(
        text.contains("  at byte 2, with an empty piece: \"ab\" | \"\"\n"),
        "{text}"
    );
    // In the middle, and not at the start.
    let in_the_middle = |pieces: &[&[u8]]| {
        if pieces[0].is_empty() {
            2
        } else {
            until_empty(pieces)
        }
    };
    let expected = "  at byte 1, with an empty piece: \"a\" | \"\" | \"b\"";
    assert!(message(|| check("ab", in_the_middle)).contains(expected));
    assert_eq!(
        check("ab", |pieces| until_empty(
            &pieces
                .iter()
                .copied()
                .filter(|piece| !piece.is_empty())
                .collect::<Vec<_>>()
        )),
        2
    );
}

/// It keeps only the last piece that did not have a whole number.
#[test]
fn two_cuts() {
    let read = |pieces: &[&[u8]]| {
        let (mut numbers, mut before) = (Vec::new(), "");
        for piece in pieces.iter().map(|piece| str::from_utf8(piece).unwrap()) {
            let Some((end, rest)) = piece.split_once(' ') else {
                before = piece;
                continue;
            };
            numbers.push(format!("{before}{end}"));
            numbers.extend(rest.split(' ').map(str::to_owned));
            before = "";
        }
        numbers.join(" ")
    };
    let text = message(|| check("1234 ", read));
    let expected = "
  at byte 1: \"1\" | \"2\"
  at byte 2: \"2\" | \"34 \"
in one piece: \"1234 \"
       split: \"234 \"";
    assert!(text.ends_with(expected), "{text}");
}

#[test]
fn a_long_result() {
    let input = (0..500).fold(String::new(), |text, number| text + &format!("{number},"));
    let text = message(|| check(input + "ñ" + &"z".repeat(900), lossy));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[1],
        r#"  at byte 1891, inside of 'ñ': …"94,495,496,497,498,499,\xc3" | "\xb1zzzzzzzzzzzzzzzzzzzzzzz"…"#
    );
    for (line, letter) in lines[2..].iter().zip(["499,ñzz", "499,\u{fffd}\u{fffd}zz"]) {
        assert!(
            line.contains(letter) && line.contains(": …") && line.ends_with("z…"),
            "{line}"
        );
        assert!(line.chars().count() < 420, "{line}");
    }
    // It says if there is more.
    for (size, more) in [(24, ""), (25, "…")] {
        let half = "a".repeat(size);
        let split = find(half.clone() + &half, |pieces| pieces[0].len() == size).unwrap_err();
        let shown = "a".repeat(24);
        let expected = format!("\n  at byte {size}: {more}\"{shown}\" | \"{shown}\"{more}\n");
        assert!(split.to_string().contains(&expected), "{split}");
    }
    // The part that is the same is short.
    let text = message(|| check("ñ".to_owned() + &"z".repeat(900), lossy));
    assert!(text.contains("in one piece: \"ñzz"), "{text}");
}

#[test]
fn it_panics() {
    let expected = "in one piece: ()\n       split: it panics: incomplete";
    assert!(
        message(|| check("ñ", |pieces| pieces
            .iter()
            .for_each(|piece| assert!(str::from_utf8(piece).is_ok(), "incomplete"))))
        .ends_with(expected)
    );
}

#[test]
fn it_is_not_always_the_same() {
    let mut count = 0;
    let split = find("ñ", |_| {
        count += 1;
        count
    })
    .unwrap_err();
    assert_eq!(
        split.to_string(),
        "the result is not always the same, and the input is not split:\nin one piece: 1\n       split: 2"
    );
}

#[test]
fn text() {
    // It is right with bytes too, because the characters are not cut.
    let words = |pieces: &[&str]| {
        pieces
            .concat()
            .split(' ')
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(check_str("un niño", words), ["un", "niño"]);
    // It tries the empty pieces later.
    assert!(message(|| check_str("ab", |pieces| pieces.len())).contains("  at byte 1: "));
    assert!(
        message(|| check_str("", |pieces| pieces.len()))
            .contains("  at byte 0, with an empty piece: ")
    );
    // With an accent on its own.
    let letters = |pieces: &[&str]| {
        pieces
            .iter()
            .map(|piece| piece.replace("e\u{301}", "é"))
            .collect::<String>()
    };
    let text = message(|| check_str("ñ cafe\u{301}", letters));
    assert!(
        text.contains(r#"  at byte 7: "ñ cafe" | "\u{301}""#),
        "{text}"
    );
}

#[test]
fn a_reader() {
    let parts: [&[u8]; 5] = [b"", b"abc", b"", b"d\ne", b""];
    let mut reader = Reader::new(&parts);
    let mut buffer = [0; 2];
    let mut sizes = Vec::new();
    let mut all = Vec::new();
    loop {
        let size = reader.read(&mut buffer).unwrap();
        sizes.push(size);
        all.extend_from_slice(&buffer[..size]);
        if size == 0 {
            break;
        }
    }
    assert_eq!(
        (sizes.as_slice(), all.as_slice()),
        ([2, 1, 2, 1, 0].as_slice(), b"abcd\ne".as_slice())
    );
    assert_eq!(
        Reader::new(&parts)
            .lines()
            .map(Result::unwrap)
            .collect::<Vec<_>>(),
        ["abcd", "e"]
    );
    assert_eq!(Reader::new(&[]).read(&mut buffer).unwrap(), 0);

    let read_all = |pieces: &[&[u8]]| std::io::read_to_string(Reader::new(pieces)).unwrap();
    assert_eq!(check("un niño\r\n", read_all), "un niño\r\n");
    // `read` and not `read_exact`.
    let header = |pieces: &[&[u8]]| {
        let mut bytes = [0; 4];
        let _ = Reader::new(pieces).read(&mut bytes).unwrap();
        u32::from_be_bytes(bytes)
    };
    assert_eq!(find([0, 0, 1, 2], header).unwrap_err().cuts, [1]);
}
