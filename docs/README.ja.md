# anysplit

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **日本語** · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![crates.io downloads](https://img.shields.io/crates/d/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![docs.rs](https://img.shields.io/docsrs/anysplit?style=social&logo=docsdotrs)](https://docs.rs/anysplit)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/anysplit/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/anysplit/actions/workflows/ci.yml)

ストリーミングパーサーの結果が、入力をどこで分割しても同じになることをテストで確認します。

ネットワークから届くデータは分割されていて、`ñ` の途中、`\r` と `\n` の間、数値の途中など、どこで切れてもおかしくありません。テストでは全体が 1 つにまとまって届きます。間違いのあるパーサーはテストに通り、その後、本番でときどき失敗します。

## 使い方

```sh
cargo add --dev anysplit
```

入力と、分割された断片からそれを読む方法を渡します。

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

分割の仕方を変えながら入力を何度も読み、結果が 1 つでも違えばパニックします。見つけた中で最も単純な分割を表示します。

```text
the result is different if the input is split:
  at byte 15, between \r and \n: "data: un niño\r" | "\ndata: y una niña\r\n\r\nda"…
in one piece: ["un niño\ny una niña", "fin"]
       split: ["un niño", "y una niña", "fin"]
```

（「入力を 15 バイト目、`\r` と `\n` の間で分割すると、結果が変わります」という意味です）

| パーサーの種類 | 使うもの |
|---|---|
| バイト列を受け取る | `check` |
| テキストを受け取る | 文字の途中では切らない `check_str` |
| `Read` や `BufRead` から読む | `check` と `Reader` |
| `tokio-util` の `Decoder` である | `check_codec`（フィーチャー `tokio-util` が必要） |
| ファザーでテストする、または分割の情報が欲しい | パニックせずに分割を返す `find` |

`BufRead` の場合：

```rust
let lines = anysplit::check(input, |pieces| {
    let reader = anysplit::Reader::new(pieces);
    reader.lines().map(Result::unwrap).collect::<Vec<_>>()
});
```

ストリームの場合（ここでは `futures` クレートと `eventsource-stream` クレートを使用）：

```rust
let events = anysplit::check(input, |pieces| {
    let pieces: Vec<_> = pieces.iter().map(|piece| Ok::<_, Infallible>(piece.to_vec())).collect();
    let events = stream::iter(pieces).eventsource().map(|event| event.unwrap().data);
    block_on(events.collect::<Vec<_>>())
});
```

`Decoder` の場合：

```rust
let lines = anysplit::check_codec("uno\r\ndos", LinesCodec::new);
```

完全な例は [events.rs](../examples/events.rs) にあります。

## 試す内容

- 入力が 2,000 バイト以下なら、2 つに切れるすべての位置。
- 200 バイト以下なら、3 つに切るすべての方法。
- それぞれの位置に空の断片を入れたもの。
- 1 バイトずつの断片。
- ランダムな位置での分割を最大 1,000 通り。位置は毎回同じで、小さい断片も大きい断片も試します。

長い入力では、テストに時間がかかりすぎないように回数を減らします。分割によって結果が変わったら、必要のない切れ目を取り除きます。

server-sent events のパーサーを、テストと同じく最適化なしで動かしたときの時間は次のとおりです。

| 入力 | 読む回数 | 時間 |
|---:|---:|---:|
| 200 バイト | 21,104 | 0.24 秒 |
| 2,000 バイト | 5,003 | 0.58 秒 |
| 100,000 バイト | 125 | 0.79 秒 |
| 1,000,000 バイト | 95 | 6.1 秒 |

## 見つかったもの

公開されている 15 個のパーサーを、それぞれ 1～5 個の入力で試しました。そのうち 4 個は、入力をどこで分割するかによって結果が変わりました。

| パーサー | 起きること |
|---|---|
| `vte` 0.15.0 | `ñ 日` を `ñ` の途中で切ると、空白が失われます。リポジトリでは[修正済み](https://github.com/alacritty/vte/pull/174)ですが、まだ公開されていません |
| `async-sse` 5.1.0 | `event: a\r\n` を `\r` と `\n` の間で切ると、イベント名が失われます |
| `csv` 1.4.0 | 途中で切れたバイト順マークが最初のフィールドに残ります。コードにもそう書かれています |
| `quick-xml` 0.43.0 | 途中で切れたバイト順マークがテキストとして返されます |

次のものは、同じ入力で問題がありませんでした。`sse-core`、`sse-parse`、`rune-sse`、`sse-stream`、`eventsource-stream`、`utf8-zero`、`tokio-util`、`actix-codec`、`chunked_transfer`、`ndjson-stream`、`multer`。例外は、バイト順マークがある場合の `eventsource-stream` 0.2.3 で、分割しなくてもパニックします。

## 使う前に

- **試すのは、渡された入力だけです。** 切れる可能性のあるものを含む短い入力を渡してください。アクセント付きの文字、`\r\n`、数値、引用符、エスケープ、バイト順マーク、途中で終わる末尾などです。入力を生成するには [proptest](https://crates.io/crates/proptest) を使い、その中でこのクレートを呼び出してください。
- 結果が正しいかどうかは分かりません。分かるのは、いつも同じかどうかだけです。`check` は結果を返すので、それを比較できます。
- 断片ごとの結果ではなく、入力全体から見つかったものを返してください。パーサーがテキストを分けて返すなら、先につなげてください。
- パーサーにとって空の断片が終わりを意味するなら、空の断片は飛ばしてください。
- 切れ目が 1 つか 2 つの分割をすべて試すのは、短い入力だけです。それ以外では、ごくまれな分割でしか起きない間違いを見逃すことがあります。
- パニックした試行は、メッセージの前に、Rust がテストの出力へ 1 つずつ書き出します。ある分割でパーサーが終わらなければ、テストも終わりません。
- エラーや `WouldBlock`、書き込みをテストするには [partial-io](https://crates.io/crates/partial-io) を使ってください。

## テスト方法

- 間違いの種類ごとにパーサーがあります。文字、行末、数値、空の断片、そして切れ目が 2 つあるときだけ失敗するものです。どこで失敗するかを正確に示せなければなりません。
- 12 バイトまでの入力では、見つけた分割を、ありうるすべての分割と比較します。
- `tokio-util` については、正しいデコーダーが合格しなければなりません。

## サポートする最小の Rust バージョン

Rust 1.88 です。フィーチャー `tokio-util` を使わなければ、依存クレートはありません。

## コントリビューション

バグ報告、アイデア、プルリクエストを歓迎します。まず [CONTRIBUTING.md](../CONTRIBUTING.md) をお読みください。質問には [Discussions](https://github.com/fernandodilland/anysplit/discussions) をご利用ください。

## ライセンス

[anysplit](https://github.com/fernandodilland/anysplit) は [MIT ライセンス](../LICENSE)の下で公開されています。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
