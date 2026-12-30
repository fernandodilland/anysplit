# anysplit

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · **简体中文**

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![crates.io downloads](https://img.shields.io/crates/d/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![docs.rs](https://img.shields.io/docsrs/anysplit?style=social&logo=docsdotrs)](https://docs.rs/anysplit)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/anysplit/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/anysplit/actions/workflows/ci.yml)

在测试中检查：无论输入在哪里被切开，流式解析器得到的结果都相同。

从网络到达的数据是一块一块的，可能在任何地方被切开：在 `ñ` 的内部、在 `\r` 和 `\n` 之间、在一个数字的中间。而在测试中，数据是一整块到达的。有错误的解析器能通过测试，之后却会在生产环境中偶尔出错。

## 用法

```sh
cargo add --dev anysplit
```

给它一个输入，以及如何从各个数据块读取这个输入：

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

它会多次读取这个输入，每次的切分方式都不同，只要有一个结果不一样就会 panic。它会显示找到的最简单的切分：

```text
the result is different if the input is split:
  at byte 15, between \r and \n: "data: un niño\r" | "\ndata: y una niña\r\n\r\nda"…
in one piece: ["un niño\ny una niña", "fin"]
       split: ["un niño", "y una niña", "fin"]
```

（意思是：“如果输入在第 15 个字节处、`\r` 和 `\n` 之间被切开，结果就会不同”）

| 如果你的解析器 | 请用 |
|---|---|
| 接收字节 | `check` |
| 接收文本 | `check_str`，它不会切开字符 |
| 从 `Read` 或 `BufRead` 读取 | `check` 配合 `Reader` |
| 是 `tokio-util` 的 `Decoder` | `check_codec`，需要启用 feature `tokio-util` |
| 由模糊测试工具测试，或者你想得到切分位置 | `find`，它返回切分而不会 panic |

使用 `BufRead`：

```rust
let lines = anysplit::check(input, |pieces| {
    let reader = anysplit::Reader::new(pieces);
    reader.lines().map(Result::unwrap).collect::<Vec<_>>()
});
```

使用流（stream），这里用到了 `futures` 和 `eventsource-stream` 这两个 crate：

```rust
let events = anysplit::check(input, |pieces| {
    let pieces: Vec<_> = pieces.iter().map(|piece| Ok::<_, Infallible>(piece.to_vec())).collect();
    let events = stream::iter(pieces).eventsource().map(|event| event.unwrap().data);
    block_on(events.collect::<Vec<_>>())
});
```

使用 `Decoder`：

```rust
let lines = anysplit::check_codec("uno\r\ndos", LinesCodec::new);
```

完整的例子见 [events.rs](../examples/events.rs)。

## 它会尝试什么

- 如果输入不超过 2,000 字节，尝试把它切成两块的每一个位置。
- 如果不超过 200 字节，尝试把它切成三块的每一种方式。
- 在每个位置放一个空块。
- 每块只有一个字节。
- 最多 1,000 种随机位置的切分，每次运行都相同，块有大有小。

较长的输入尝试次数会少一些，以免测试花费太多时间。如果某种切分改变了结果，它会去掉不必要的切口。

使用一个 server-sent events 解析器，并且像在测试中那样不开启优化，所需时间如下：

| 输入 | 读取次数 | 时间 |
|---:|---:|---:|
| 200 字节 | 21,104 | 0.24 秒 |
| 2,000 字节 | 5,003 | 0.58 秒 |
| 100,000 字节 | 125 | 0.79 秒 |
| 1,000,000 字节 | 95 | 6.1 秒 |

## 它发现了什么

它在 15 个已发布的解析器上试过，每个用了 1 到 5 个输入。结果发现其中 4 个的结果取决于输入在哪里被切开：

| 解析器 | 会发生什么 |
|---|---|
| `vte` 0.15.0 | `ñ 日` 在 `ñ` 内部被切开时，空格会丢失。它的仓库中已经[修复](https://github.com/alacritty/vte/pull/174)，但还没有发布 |
| `async-sse` 5.1.0 | `event: a\r\n` 在 `\r` 和 `\n` 之间被切开时，事件的名称会丢失 |
| `csv` 1.4.0 | 被切开的字节顺序标记会留在第一个字段中。它的代码里写明了这一点 |
| `quick-xml` 0.43.0 | 被切开的字节顺序标记会作为文本返回 |

下面这些在同样的输入下没有问题：`sse-core`、`sse-parse`、`rune-sse`、`sse-stream`、`eventsource-stream`、`utf8-zero`、`tokio-util`、`actix-codec`、`chunked_transfer`、`ndjson-stream` 和 `multer`。例外是带有字节顺序标记时的 `eventsource-stream` 0.2.3：即使不切分，它也会 panic。

## 使用之前

- **它只尝试你给的输入。** 请给它简短的输入，并包含可能被切开的内容：带重音的字母、`\r\n`、数字、引号、转义、字节顺序标记，以及不完整的结尾。要生成输入，请使用 [proptest](https://crates.io/crates/proptest)，并在其中调用本 crate。
- 它不知道结果是否正确，只知道结果是否始终相同。`check` 会返回结果，你可以拿它来比较。
- 请返回在整个输入中找到的内容，而不是每一块之后的内容。如果你的解析器分几部分返回一段文本，请先把它们拼起来。
- 如果空块对你的解析器意味着结束，请跳过空块。
- 只有在输入较短时，它才会尝试一个或两个切口的所有切分。对于其他输入，它可能会漏掉需要非常罕见的切分才会出现的错误。
- 每次 panic 的尝试，Rust 都会在最终消息之前写到测试的输出中。如果你的解析器在某种切分下无法结束，测试也不会结束。
- 要测试错误、`WouldBlock` 或写入的内容，请使用 [partial-io](https://crates.io/crates/partial-io)。

## 它是如何测试的

- 每种错误都有一个对应的解析器：字符、行尾、数字和空块，还有一个只在有两个切口时才会失败。它必须准确说出位置。
- 对于不超过 12 字节的输入，会把它找到的切分与所有可能的切分进行比较。
- 对于 `tokio-util`，正确的解码器必须通过。

## 最低支持的 Rust 版本

Rust 1.88。不启用 feature `tokio-util` 时，它没有任何依赖。

## 参与贡献

欢迎提交 bug 报告、想法和 pull request。请先阅读 [CONTRIBUTING.md](../CONTRIBUTING.md)，有问题请到 [Discussions](https://github.com/fernandodilland/anysplit/discussions) 提问。

## 许可证

[anysplit](https://github.com/fernandodilland/anysplit) 基于 [MIT 许可证](../LICENSE)发布。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland)。
