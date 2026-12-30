# anysplit

[English](../README.md) · [Español](README.es.md) · **Português** · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![crates.io downloads](https://img.shields.io/crates/d/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![docs.rs](https://img.shields.io/docsrs/anysplit?style=social&logo=docsdotrs)](https://docs.rs/anysplit)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/anysplit/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/anysplit/actions/workflows/ci.yml)

Verifique em um teste que um parser por partes dá o mesmo resultado, não importa onde a entrada seja cortada.

O que chega por uma rede vem em pedaços, e pode ser cortado em qualquer lugar: dentro de um `ñ`, entre `\r` e
`\n`, no meio de um número. Nos testes, tudo chega em um pedaço só. Um parser com esse erro passa neles e depois
falha de vez em quando em produção.

## Uso

```sh
cargo add --dev anysplit
```

Passe uma entrada e como lê-la a partir dos pedaços:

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

Ele lê a entrada muitas vezes, cada vez com outros pedaços, e entra em pânico se um dos resultados for diferente.
Mostra o corte mais simples que encontra:

```text
the result is different if the input is split:
  at byte 15, between \r and \n: "data: un niño\r" | "\ndata: y una niña\r\n\r\nda"…
in one piece: ["un niño\ny una niña", "fin"]
       split: ["un niño", "y una niña", "fin"]
```

(“o resultado é diferente se a entrada for cortada no byte 15, entre `\r` e `\n`”)

| Se o seu parser | Use |
|---|---|
| Recebe bytes | `check` |
| Recebe texto | `check_str`, que não corta os caracteres |
| Lê de um `Read` ou de um `BufRead` | `check` com `Reader` |
| É um `Decoder` do `tokio-util` | `check_codec`, com a feature `tokio-util` |
| É testado por um fuzzer, ou você quer o corte | `find`, que o devolve e não entra em pânico |

Com um `BufRead`:

```rust
let lines = anysplit::check(input, |pieces| {
    let reader = anysplit::Reader::new(pieces);
    reader.lines().map(Result::unwrap).collect::<Vec<_>>()
});
```

Com um stream, aqui com os crates `futures` e `eventsource-stream`:

```rust
let events = anysplit::check(input, |pieces| {
    let pieces: Vec<_> = pieces.iter().map(|piece| Ok::<_, Infallible>(piece.to_vec())).collect();
    let events = stream::iter(pieces).eventsource().map(|event| event.unwrap().data);
    block_on(events.collect::<Vec<_>>())
});
```

Com um `Decoder`:

```rust
let lines = anysplit::check_codec("uno\r\ndos", LinesCodec::new);
```

Há um exemplo completo em [events.rs](../examples/events.rs).

## O que ele tenta

- Cada lugar em que a entrada pode ser cortada em duas, se ela tiver 2.000 bytes ou menos.
- Cada forma de cortá-la em três, se tiver 200 ou menos.
- Um pedaço vazio em cada lugar.
- Um byte em cada pedaço.
- Até 1.000 divisões em lugares aleatórios, que são sempre os mesmos, com pedaços pequenos e grandes.

Uma entrada longa recebe menos tentativas, para que o teste não demore demais. Se uma divisão muda o resultado,
ele tira os cortes que não são necessários.

Com um parser de server-sent events e sem otimizações, como em um teste, demorou:

| Entrada | Vezes que a lê | Tempo |
|---:|---:|---:|
| 200 bytes | 21.104 | 0,24 s |
| 2.000 bytes | 5.003 | 0,58 s |
| 100.000 bytes | 125 | 0,79 s |
| 1.000.000 bytes | 95 | 6,1 s |

## O que ele encontrou

Foi testado com 15 parsers publicados, com 1 a 5 entradas para cada um. Descobriu que 4 deles dependem de onde a
entrada é cortada:

| Parser | O que acontece |
|---|---|
| `vte` 0.15.0 | Com `ñ 日` cortado dentro do `ñ`, o espaço se perde. Já está [corrigido](https://github.com/alacritty/vte/pull/174) no repositório dele, mas ainda não foi publicado |
| `async-sse` 5.1.0 | Com `event: a\r\n` cortado entre `\r` e `\n`, o nome do evento se perde |
| `csv` 1.4.0 | Uma marca de ordem de bytes cortada fica no primeiro campo. O próprio código dele avisa |
| `quick-xml` 0.43.0 | Uma marca de ordem de bytes cortada é devolvida como texto |

Estes não tiveram problemas com as mesmas entradas: `sse-core`, `sse-parse`, `rune-sse`, `sse-stream`,
`eventsource-stream`, `utf8-zero`, `tokio-util`, `actix-codec`, `chunked_transfer`, `ndjson-stream` e `multer`. A
exceção é o `eventsource-stream` 0.2.3 com uma marca de ordem de bytes: ele entra em pânico também com um pedaço só.

## Antes de usar

- **Ele só testa as entradas que você passa.** Passe entradas curtas e com o que pode ser cortado: letras com
  acento, `\r\n`, números, aspas, escapes, uma marca de ordem de bytes e um final incompleto. Para gerar as
  entradas, use o [proptest](https://crates.io/crates/proptest) e chame este crate lá dentro.
- Ele não sabe se o resultado está certo, só se é sempre o mesmo. `check` o devolve, e você pode compará-lo.
- Devolva o que foi encontrado na entrada inteira, e não depois de cada pedaço. Se o seu parser devolve um texto em
  partes, junte-as antes.
- Se um pedaço vazio é o fim para o seu parser, pule os vazios.
- Ele só testa todas as divisões com um ou dois cortes em entradas curtas. Nas outras, um erro que precise de uma
  divisão muito rara pode escapar.
- O Rust escreve na saída do teste cada tentativa que entra em pânico, antes da mensagem. Se o seu parser não termina
  com uma das divisões, o teste também não termina.
- Para testar erros, `WouldBlock` ou o que é escrito, use o [partial-io](https://crates.io/crates/partial-io).

## Como é testado

- Há um parser com cada erro: um caractere, um fim de linha, um número e um pedaço vazio, e um que só falha com dois
  cortes. Ele precisa dizer exatamente onde.
- Em entradas de até 12 bytes, a divisão que ele encontra é comparada com todas as que existem.
- Com o `tokio-util`, os decodificadores corretos precisam passar.

## Versão mínima de Rust suportada

Rust 1.88. Sem a feature `tokio-util`, ele não tem dependências.

## Como contribuir

Relatos de bugs, ideias e pull requests são bem-vindos. Leia primeiro o
[CONTRIBUTING.md](../CONTRIBUTING.md) e use as
[Discussions](https://github.com/fernandodilland/anysplit/discussions) para perguntas.

## Licença

O [anysplit](https://github.com/fernandodilland/anysplit) é distribuído sob a [licença MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
