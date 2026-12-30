# anysplit

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Français** · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![crates.io downloads](https://img.shields.io/crates/d/anysplit?style=social&logo=rust)](https://crates.io/crates/anysplit)
[![docs.rs](https://img.shields.io/docsrs/anysplit?style=social&logo=docsdotrs)](https://docs.rs/anysplit)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/anysplit/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/anysplit/actions/workflows/ci.yml)

Vérifiez dans un test qu'un parseur en flux donne le même résultat, quel que soit l'endroit où son entrée est coupée.

Ce qui arrive d'un réseau vient en morceaux, et peut être coupé n'importe où : au milieu d'un `ñ`, entre `\r` et
`\n`, au milieu d'un nombre. Dans les tests, tout arrive d'un seul morceau. Un parseur qui a ce défaut les réussit,
puis échoue de temps en temps en production.

## Utilisation

```sh
cargo add --dev anysplit
```

Donnez-lui une entrée et la façon de la lire à partir de ses morceaux :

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

Il la lit de nombreuses fois, chaque fois avec d'autres morceaux, et panique si l'un des résultats est différent. Il
montre la coupure la plus simple qu'il trouve :

```text
the result is different if the input is split:
  at byte 15, between \r and \n: "data: un niño\r" | "\ndata: y una niña\r\n\r\nda"…
in one piece: ["un niño\ny una niña", "fin"]
       split: ["un niño", "y una niña", "fin"]
```

(« le résultat est différent si l'entrée est coupée à l'octet 15, entre `\r` et `\n` »)

| Si votre parseur | Utilisez |
|---|---|
| Reçoit des octets | `check` |
| Reçoit du texte | `check_str`, qui ne coupe pas les caractères |
| Lit depuis un `Read` ou un `BufRead` | `check` avec `Reader` |
| Est un `Decoder` de `tokio-util` | `check_codec`, avec la fonctionnalité `tokio-util` |
| Est testé par un fuzzer, ou si vous voulez la coupure | `find`, qui la renvoie et ne panique pas |

Avec un `BufRead` :

```rust
let lines = anysplit::check(input, |pieces| {
    let reader = anysplit::Reader::new(pieces);
    reader.lines().map(Result::unwrap).collect::<Vec<_>>()
});
```

Avec un flux (`Stream`), ici avec les crates `futures` et `eventsource-stream` :

```rust
let events = anysplit::check(input, |pieces| {
    let pieces: Vec<_> = pieces.iter().map(|piece| Ok::<_, Infallible>(piece.to_vec())).collect();
    let events = stream::iter(pieces).eventsource().map(|event| event.unwrap().data);
    block_on(events.collect::<Vec<_>>())
});
```

Avec un `Decoder` :

```rust
let lines = anysplit::check_codec("uno\r\ndos", LinesCodec::new);
```

Il y a un exemple complet dans [events.rs](../examples/events.rs).

## Ce qu'il essaie

- Chaque endroit où l'entrée peut être coupée en deux, si elle a 2 000 octets ou moins.
- Chaque façon de la couper en trois, si elle en a 200 ou moins.
- Un morceau vide à chaque endroit.
- Un octet par morceau.
- Jusqu'à 1 000 découpages à des endroits aléatoires, toujours les mêmes, avec de petits et de grands morceaux.

Une entrée longue en reçoit moins, pour que le test ne prenne pas trop de temps. Si un découpage change le résultat,
il retire les coupures qui ne sont pas nécessaires.

Avec un parseur de server-sent events et sans optimisations, comme dans un test, il a mis :

| Entrée | Nombre de lectures | Temps |
|---:|---:|---:|
| 200 octets | 21 104 | 0,24 s |
| 2 000 octets | 5 003 | 0,58 s |
| 100 000 octets | 125 | 0,79 s |
| 1 000 000 octets | 95 | 6,1 s |

## Ce qu'il a trouvé

Il a été essayé sur 15 parseurs publiés, avec 1 à 5 entrées pour chacun. Il a trouvé que 4 d'entre eux dépendent de
l'endroit où l'entrée est coupée :

| Parseur | Ce qui se passe |
|---|---|
| `vte` 0.15.0 | Avec `ñ 日` coupé au milieu du `ñ`, l'espace est perdue. C'est [corrigé](https://github.com/alacritty/vte/pull/174) dans son dépôt, mais pas encore publié |
| `async-sse` 5.1.0 | Avec `event: a\r\n` coupé entre `\r` et `\n`, le nom de l'événement est perdu |
| `csv` 1.4.0 | Un indicateur d'ordre des octets coupé reste dans le premier champ. Son code le dit |
| `quick-xml` 0.43.0 | Un indicateur d'ordre des octets coupé est renvoyé comme du texte |

Ceux-ci n'ont eu aucun problème avec les mêmes entrées : `sse-core`, `sse-parse`, `rune-sse`, `sse-stream`,
`eventsource-stream`, `utf8-zero`, `tokio-util`, `actix-codec`, `chunked_transfer`, `ndjson-stream` et `multer`.
L'exception est `eventsource-stream` 0.2.3 avec un indicateur d'ordre des octets : il panique même d'un seul morceau.

## Avant de l'utiliser

- **Il n'essaie que les entrées que vous donnez.** Donnez-lui des entrées courtes, avec ce qui peut être coupé : des
  lettres accentuées, `\r\n`, des nombres, des guillemets, des échappements, un indicateur d'ordre des octets et une
  fin incomplète. Pour générer les entrées, utilisez [proptest](https://crates.io/crates/proptest) et appelez ce crate
  à l'intérieur.
- Il ne sait pas si le résultat est correct, seulement s'il est toujours le même. `check` le renvoie, et vous pouvez
  le comparer.
- Renvoyez ce qui a été trouvé dans l'entrée entière, et non après chaque morceau. Si votre parseur renvoie un texte
  en plusieurs parties, réunissez-les d'abord.
- Si un morceau vide marque la fin pour votre parseur, ignorez ceux qui sont vides.
- Il n'essaie tous les découpages à une ou deux coupures que sur les entrées courtes. Sur les autres, une erreur qui
  demande un découpage très rare peut lui échapper.
- Rust écrit chaque essai qui panique dans la sortie du test, avant le message. Si votre parseur ne se termine pas
  avec l'un des découpages, le test non plus.
- Pour tester les erreurs, `WouldBlock` ou ce qui est écrit, utilisez
  [partial-io](https://crates.io/crates/partial-io).

## Comment il est testé

- Il y a un parseur pour chaque erreur : un caractère, une fin de ligne, un nombre et un morceau vide, et un qui
  n'échoue qu'avec deux coupures. Il doit dire exactement où.
- Sur des entrées de 12 octets au plus, le découpage qu'il trouve est comparé à tous ceux qui existent.
- Avec `tokio-util`, les décodeurs corrects doivent réussir.

## Version minimale de Rust prise en charge

Rust 1.88. Sans la fonctionnalité `tokio-util`, il n'a aucune dépendance.

## Contribuer

Les signalements de bugs, les idées et les pull requests sont les bienvenus. Lisez d'abord
[CONTRIBUTING.md](../CONTRIBUTING.md), et utilisez les
[Discussions](https://github.com/fernandodilland/anysplit/discussions) pour vos questions.

## Licence

[anysplit](https://github.com/fernandodilland/anysplit) est distribué sous la [licence MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
