# anysplit

**English** · [Español](docs/README.es.md) · [Português](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](LICENSE)
[![crates.io version](https://img.shields.io/crates/v/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![crates.io downloads](https://img.shields.io/crates/d/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![docs.rs](https://img.shields.io/docsrs/anysplit?style=social&logo=docsdotrs)](https://docs.rs/anysplit)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/anysplit/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/anysplit/actions/workflows/ci.yml)

Check in a test that a streaming parser gives the same result wherever its input is split.

What arrives from a network comes in pieces, and it can be cut in any place: inside of a `ñ`, between
`\r` and `\n`, in the middle of a number. In the tests it comes in one piece. A parser that is wrong
passes them, and then it fails sometimes in production.

## Usage

```sh
cargo add --dev anysplit
```

Give it an input and how to read it from its pieces:

```rust
let events = anysplit::check("data: un niño\r\n\r\n", |pieces| {
    let mut parser = Parser::new();
    let mut events = Vec::new();
    for piece in pieces {
        events.extend(parser.push(piece));
    }
    events
});
assert_eq!(events, ["un niño"]);
```

It reads it many times, each one with other pieces, and it panics if one of the results is different.
It shows the simplest split that it finds:

```text
the result is different if the input is split:
  at byte 15, between \r and \n: "data: un niño\r" | "\ndata: y una niña\r\n\r\nda"…
in one piece: ["un niño\ny una niña", "fin"]
       split: ["un niño", "y una niña", "fin"]
```

| If your parser | Use |
|---|---|
| Receives bytes | `check` |
| Receives text | `check_str`, which does not cut the characters |
| Reads from a `Read` or a `BufRead` | `check` with `Reader` |
| Is a `Decoder` of `tokio-util` | `check_codec`, with the feature `tokio-util` |
| Is tested by a fuzzer, or you want the split | `find`, which returns it and does not panic |

With a `BufRead`:

```rust
let lines = anysplit::check(input, |pieces| {
    let reader = anysplit::Reader::new(pieces);
    reader.lines().map(Result::unwrap).collect::<Vec<_>>()
});
```

With a stream, here with the crates `futures` and `eventsource-stream`:

```rust
let events = anysplit::check(input, |pieces| {
    let pieces: Vec<_> = pieces.iter().map(|piece| Ok::<_, Infallible>(piece.to_vec())).collect();
    let events = stream::iter(pieces).eventsource().map(|event| event.unwrap().data);
    block_on(events.collect::<Vec<_>>())
});
```

With a `Decoder`:

```rust
let lines = anysplit::check_codec("uno\r\ndos", LinesCodec::new);
```

There is a complete example in [events.rs](examples/events.rs).

## What it tries

- Each place in which the input can be cut in two, if it has 2,000 bytes or fewer.
- Each way to cut it in three, if it has 200 or fewer.
- An empty piece in each place.
- One byte in each piece.
- Up to 1,000 splits in random places, which are always the same, with small and large pieces.

A long input has fewer, so that a test does not take too much time. If a split changes the result, it
takes out the cuts that are not needed.

With a parser of server-sent events and without optimizations, as in a test, it took:

| Input | Times that it reads it | Time |
|---:|---:|---:|
| 200 bytes | 21,104 | 0.24 s |
| 2,000 bytes | 5,003 | 0.58 s |
| 100,000 bytes | 125 | 0.79 s |
| 1,000,000 bytes | 95 | 6.1 s |

## What it found

It was tried on 15 parsers that are published, with 1 to 5 inputs for each one. It found that 4 of them
depend on where the input is split:

| Parser | What happens |
|---|---|
| `vte` 0.15.0 | With `ñ 日` cut inside of the `ñ`, the space is lost. It is [fixed](https://github.com/alacritty/vte/pull/174) in its repository, but not published yet |
| `async-sse` 5.1.0 | With `event: a\r\n` cut between `\r` and `\n`, the name of the event is lost |
| `csv` 1.4.0 | A byte order mark that is cut stays in the first field. Its code says it |
| `quick-xml` 0.43.0 | A byte order mark that is cut is returned as text |

These had no problem with the same inputs: `sse-core`, `sse-parse`, `rune-sse`, `sse-stream`,
`eventsource-stream`, `utf8-zero`, `tokio-util`, `actix-codec`, `chunked_transfer`, `ndjson-stream` and
`multer`. The exception is `eventsource-stream` 0.2.3 with a byte order mark: it panics in one piece too.

## Before you use it

- **It only tries the inputs that you give.** Give it short ones with what can be cut: letters with an
  accent, `\r\n`, numbers, quotes, escapes, a byte order mark, and an end that is incomplete. To make
  the inputs, use [proptest](https://crates.io/crates/proptest) and call this inside.
- It does not know if the result is right, only if it is always the same. `check` returns it, and you
  can compare it.
- Return what was found in the whole input, and not after each piece. If your parser returns a text in
  parts, join them first.
- If an empty piece is the end for your parser, skip the ones that are empty.
- It tries all the splits with one or two cuts only in short inputs. In the others, a mistake that needs a
  very rare split can be missed.
- Each trial that panics is written by Rust in the output of the test, before the message. If your parser
  does not end with one of the splits, the test does not end either.
- To test errors, `WouldBlock` or what is written, use [partial-io](https://crates.io/crates/partial-io).

## How it is tested

- There is a parser with each mistake: a character, an end of line, a number and an empty piece, and one
  that only fails with two cuts. It has to say exactly where.
- In inputs of up to 12 bytes, the split that it finds is compared with all the ones that there are.
- With `tokio-util`, the decoders that are right have to pass.

## Minimum supported Rust version

Rust 1.88. It has no dependencies without the feature `tokio-util`.

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and use
[Discussions](https://github.com/fernandodilland/anysplit/discussions) for questions.

## License

[anysplit](https://github.com/fernandodilland/anysplit) is released under the [MIT license](LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
