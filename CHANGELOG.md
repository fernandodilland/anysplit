# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres
to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.0.0] - 2026-12-29

First release.

### Added

- `check`, `check_str` and `find`, which read an input split in many ways and compare the results.
- `Split`, the simplest split that changes the result, with a message that says what it cuts.
- `Reader`, the pieces as a `Read` and a `BufRead`.
- `check_codec`, for the decoders of `tokio-util`, with the feature `tokio-util`.

[Unreleased]: https://github.com/fernandodilland/anysplit/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/fernandodilland/anysplit/releases/tag/v1.0.0
