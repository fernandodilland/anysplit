# anysplit

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · **Deutsch** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![crates.io downloads](https://img.shields.io/crates/d/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![docs.rs](https://img.shields.io/docsrs/anysplit?style=social&logo=docsdotrs)](https://docs.rs/anysplit)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/anysplit/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/anysplit/actions/workflows/ci.yml)

Prüfe in einem Test, dass ein Streaming-Parser immer dasselbe Ergebnis liefert, egal wo seine Eingabe geteilt wird.

Was aus einem Netzwerk ankommt, kommt in Stücken und kann überall zerschnitten sein: mitten in einem `ñ`, zwischen
`\r` und `\n`, mitten in einer Zahl. In den Tests kommt alles in einem Stück. Ein Parser mit diesem Fehler besteht sie
und versagt dann ab und zu in Produktion.

## Verwendung

```sh
cargo add --dev anysplit
```

Gib ihm eine Eingabe und wie man sie aus ihren Stücken liest:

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

Es liest sie viele Male, jedes Mal mit anderen Stücken, und löst eine Panic aus, wenn eines der Ergebnisse abweicht.
Es zeigt die einfachste Teilung, die es findet:

```text
the result is different if the input is split:
  at byte 15, between \r and \n: "data: un niño\r" | "\ndata: y una niña\r\n\r\nda"…
in one piece: ["un niño\ny una niña", "fin"]
       split: ["un niño", "y una niña", "fin"]
```

(„das Ergebnis ist anders, wenn die Eingabe bei Byte 15 geteilt wird, zwischen `\r` und `\n`“)

| Wenn dein Parser | Nimm |
|---|---|
| Bytes bekommt | `check` |
| Text bekommt | `check_str`, das keine Zeichen zerschneidet |
| Aus einem `Read` oder `BufRead` liest | `check` mit `Reader` |
| Ein `Decoder` von `tokio-util` ist | `check_codec`, mit dem Feature `tokio-util` |
| Von einem Fuzzer getestet wird oder du die Teilung willst | `find`, das sie zurückgibt und keine Panic auslöst |

Mit einem `BufRead`:

```rust
let lines = anysplit::check(input, |pieces| {
    let reader = anysplit::Reader::new(pieces);
    reader.lines().map(Result::unwrap).collect::<Vec<_>>()
});
```

Mit einem Stream, hier mit den Crates `futures` und `eventsource-stream`:

```rust
let events = anysplit::check(input, |pieces| {
    let pieces: Vec<_> = pieces.iter().map(|piece| Ok::<_, Infallible>(piece.to_vec())).collect();
    let events = stream::iter(pieces).eventsource().map(|event| event.unwrap().data);
    block_on(events.collect::<Vec<_>>())
});
```

Mit einem `Decoder`:

```rust
let lines = anysplit::check_codec("uno\r\ndos", LinesCodec::new);
```

Ein vollständiges Beispiel steht in [events.rs](../examples/events.rs).

## Was es ausprobiert

- Jede Stelle, an der sich die Eingabe in zwei Teile schneiden lässt, wenn sie höchstens 2.000 Bytes hat.
- Jede Art, sie in drei Teile zu schneiden, wenn sie höchstens 200 hat.
- Ein leeres Stück an jeder Stelle.
- Ein Byte pro Stück.
- Bis zu 1.000 Teilungen an zufälligen Stellen, die immer dieselben sind, mit kleinen und großen Stücken.

Bei einer langen Eingabe sind es weniger, damit der Test nicht zu lange dauert. Ändert eine Teilung das Ergebnis,
entfernt es die Schnitte, die nicht nötig sind.

Mit einem Parser für Server-Sent Events und ohne Optimierungen, wie in einem Test, dauerte es:

| Eingabe | So oft gelesen | Zeit |
|---:|---:|---:|
| 200 Bytes | 21.104 | 0,24 s |
| 2.000 Bytes | 5.003 | 0,58 s |
| 100.000 Bytes | 125 | 0,79 s |
| 1.000.000 Bytes | 95 | 6,1 s |

## Was es gefunden hat

Es wurde an 15 veröffentlichten Parsern ausprobiert, mit jeweils 1 bis 5 Eingaben. Bei 4 davon hängt das Ergebnis davon
ab, wo die Eingabe geteilt wird:

| Parser | Was passiert |
|---|---|
| `vte` 0.15.0 | Wird `ñ 日` mitten im `ñ` geteilt, geht das Leerzeichen verloren. Das ist im Repository [behoben](https://github.com/alacritty/vte/pull/174), aber noch nicht veröffentlicht |
| `async-sse` 5.1.0 | Wird `event: a\r\n` zwischen `\r` und `\n` geteilt, geht der Name des Events verloren |
| `csv` 1.4.0 | Eine geteilte Byte-Reihenfolge-Markierung bleibt im ersten Feld. Das steht auch in seinem Code |
| `quick-xml` 0.43.0 | Eine geteilte Byte-Reihenfolge-Markierung wird als Text zurückgegeben |

Diese hatten mit denselben Eingaben kein Problem: `sse-core`, `sse-parse`, `rune-sse`, `sse-stream`,
`eventsource-stream`, `utf8-zero`, `tokio-util`, `actix-codec`, `chunked_transfer`, `ndjson-stream` und `multer`. Die
Ausnahme ist `eventsource-stream` 0.2.3 mit einer Byte-Reihenfolge-Markierung: Da kommt es auch in einem Stück zu einer
Panic.

## Bevor du es verwendest

- **Es probiert nur die Eingaben aus, die du ihm gibst.** Gib ihm kurze mit allem, was zerschnitten werden kann:
  Buchstaben mit Akzent, `\r\n`, Zahlen, Anführungszeichen, Escapes, eine Byte-Reihenfolge-Markierung und ein
  unvollständiges Ende. Um Eingaben zu erzeugen, nimm [proptest](https://crates.io/crates/proptest) und rufe dieses
  Crate darin auf.
- Es weiß nicht, ob das Ergebnis richtig ist, nur, ob es immer dasselbe ist. `check` gibt es zurück, und du kannst es
  vergleichen.
- Gib zurück, was in der ganzen Eingabe gefunden wurde, und nicht das nach jedem Stück. Liefert dein Parser einen Text
  in Teilen, füge sie vorher zusammen.
- Bedeutet ein leeres Stück für deinen Parser das Ende, überspringe die leeren.
- Alle Teilungen mit einem oder zwei Schnitten probiert es nur bei kurzen Eingaben aus. Bei den anderen kann ihm ein
  Fehler entgehen, der eine sehr seltene Teilung braucht.
- Rust schreibt jeden Versuch mit einer Panic in die Ausgabe des Tests, vor der Meldung. Wird dein Parser bei einer der
  Teilungen nicht fertig, wird es der Test auch nicht.
- Um Fehler, `WouldBlock` oder das Schreiben zu testen, nimm [partial-io](https://crates.io/crates/partial-io).

## Wie es getestet wird

- Es gibt einen Parser mit jedem Fehler: ein Zeichen, ein Zeilenende, eine Zahl und ein leeres Stück, und einen, der nur
  bei zwei Schnitten versagt. Es muss genau sagen, wo.
- Bei Eingaben bis 12 Bytes wird die gefundene Teilung mit allen verglichen, die es gibt.
- Mit `tokio-util` müssen die korrekten Decoder bestehen.

## Minimal unterstützte Rust-Version

Rust 1.88. Ohne das Feature `tokio-util` hat es keine Abhängigkeiten.

## Mitwirken

Fehlerberichte, Ideen und Pull Requests sind willkommen. Lies zuerst [CONTRIBUTING.md](../CONTRIBUTING.md) und
nutze die [Discussions](https://github.com/fernandodilland/anysplit/discussions) für Fragen.

## Lizenz

[anysplit](https://github.com/fernandodilland/anysplit) wird unter der [MIT-Lizenz](../LICENSE) veröffentlicht.
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
