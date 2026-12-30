# anysplit

[English](../README.md) · **Español** · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![crates.io downloads](https://img.shields.io/crates/d/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![docs.rs](https://img.shields.io/docsrs/anysplit?style=social&logo=docsdotrs)](https://docs.rs/anysplit)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/anysplit/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/anysplit/actions/workflows/ci.yml)

Comprueba en una prueba que un lector por partes da el mismo resultado, se corte donde se corte su
entrada.

Lo que llega por una red viene en pedazos, y se puede cortar en cualquier lugar: dentro de una `ñ`, entre
`\r` y `\n`, a la mitad de un número. En las pruebas llega en una pieza. Un lector con ese error las pasa,
y luego falla de vez en cuando en producción.

## Cómo se usa

```sh
cargo add --dev anysplit
```

Dale una entrada y cómo leerla a partir de sus pedazos:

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

La lee muchas veces, cada una con otros pedazos, y falla si uno de los resultados es distinto. Muestra el
corte más simple que encuentra:

```text
the result is different if the input is split:
  at byte 15, between \r and \n: "data: un niño\r" | "\ndata: y una niña\r\n\r\nda"…
in one piece: ["un niño\ny una niña", "fin"]
       split: ["un niño", "y una niña", "fin"]
```

(«el resultado es distinto si la entrada se corta en el byte 15, entre `\r` y `\n`»)

| Si tu lector | Usa |
|---|---|
| Recibe bytes | `check` |
| Recibe texto | `check_str`, que no corta las letras |
| Lee de un `Read` o un `BufRead` | `check` con `Reader` |
| Es un `Decoder` de `tokio-util` | `check_codec`, con la opción `tokio-util` |
| Lo prueba un fuzzer, o quieres el corte | `find`, que lo devuelve sin fallar |

Con un `BufRead`:

```rust
let lines = anysplit::check(input, |pieces| {
    let reader = anysplit::Reader::new(pieces);
    reader.lines().map(Result::unwrap).collect::<Vec<_>>()
});
```

Con un flujo (`Stream`), aquí con las crates `futures` y `eventsource-stream`:

```rust
let events = anysplit::check(input, |pieces| {
    let pieces: Vec<_> = pieces.iter().map(|piece| Ok::<_, Infallible>(piece.to_vec())).collect();
    let events = stream::iter(pieces).eventsource().map(|event| event.unwrap().data);
    block_on(events.collect::<Vec<_>>())
});
```

Con un `Decoder`:

```rust
let lines = anysplit::check_codec("uno\r\ndos", LinesCodec::new);
```

Hay un ejemplo completo en [events.rs](../examples/events.rs).

## Qué intenta

- Cada lugar en que la entrada se puede cortar en dos, si tiene 2,000 bytes o menos.
- Cada forma de cortarla en tres, si tiene 200 o menos.
- Un pedazo vacío en cada lugar.
- Un byte en cada pedazo.
- Hasta 1,000 cortes en lugares al azar, que siempre son los mismos, con pedazos chicos y grandes.

Una entrada larga lleva menos, para que la prueba no tarde demasiado. Si un corte cambia el resultado,
quita los que no hacen falta.

Con un lector de eventos de servidor y sin optimizar, como en una prueba, tardó:

| Entrada | Veces que la lee | Tiempo |
|---:|---:|---:|
| 200 bytes | 21,104 | 0.24 s |
| 2,000 bytes | 5,003 | 0.58 s |
| 100,000 bytes | 125 | 0.79 s |
| 1,000,000 bytes | 95 | 6.1 s |

## Qué encontró

Se probó con 15 lectores publicados, con 1 a 5 entradas en cada uno. Encontró que 4 dependen de dónde se
corta la entrada:

| Lector | Qué pasa |
|---|---|
| `vte` 0.15.0 | Con `ñ 日` cortado dentro de la `ñ`, se pierde el espacio. Ya está [corregido](https://github.com/alacritty/vte/pull/174) en su repositorio, sin publicar todavía |
| `async-sse` 5.1.0 | Con `event: a\r\n` cortado entre `\r` y `\n`, se pierde el nombre del evento |
| `csv` 1.4.0 | Una marca de orden de bytes cortada se queda en el primer campo. Su código lo dice |
| `quick-xml` 0.43.0 | Una marca de orden de bytes cortada sale como texto |

Estos no tuvieron problema con las mismas entradas: `sse-core`, `sse-parse`, `rune-sse`, `sse-stream`,
`eventsource-stream`, `utf8-zero`, `tokio-util`, `actix-codec`, `chunked_transfer`, `ndjson-stream` y
`multer`. La excepción es `eventsource-stream` 0.2.3 con una marca de orden de bytes: entra en pánico
también en una pieza.

## Antes de usarla

- **Solo prueba las entradas que le das.** Dale cortas y con lo que se puede partir: letras con acento,
  `\r\n`, números, comillas, escapes, una marca de orden de bytes y un final incompleto. Para inventar
  entradas, usa [proptest](https://crates.io/crates/proptest) y llama a esta adentro.
- No sabe si el resultado es correcto, solo si siempre es el mismo. `check` lo devuelve, y lo puedes
  comparar.
- Devuelve lo que se encontró en la entrada completa, y no después de cada pedazo. Si tu lector devuelve un
  texto por partes, únelas antes.
- Si un pedazo vacío es el final para tu lector, sáltate los vacíos.
- Prueba todos los cortes de uno o dos lugares solo en entradas cortas. En las demás, se le puede escapar un
  error que necesite un corte muy raro.
- Cada intento que entra en pánico lo escribe Rust en la salida de la prueba, antes del mensaje. Si tu lector
  no termina con uno de los cortes, la prueba tampoco.
- Para probar errores, `WouldBlock` o lo que se escribe, usa
  [partial-io](https://crates.io/crates/partial-io).

## Cómo se prueba

- Hay un lector con cada error: una letra, un fin de línea, un número y un pedazo vacío, y uno que solo falla
  con dos cortes. Tiene que decir exactamente dónde.
- En entradas de hasta 12 bytes, el corte que encuentra se compara con todos los que hay.
- Con `tokio-util`, los decodificadores correctos tienen que pasar.

## Versión mínima de Rust

Rust 1.88. No tiene dependencias sin la opción `tokio-util`.

## Cómo contribuir

Los reportes de errores, las ideas y los pull requests son bienvenidos. Primero lee
[CONTRIBUTING.md](../CONTRIBUTING.md), y usa
[Discussions](https://github.com/fernandodilland/anysplit/discussions) para las preguntas.

## Licencia

[anysplit](https://github.com/fernandodilland/anysplit) se publica bajo la [licencia MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
