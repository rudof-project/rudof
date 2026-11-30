# rudof_typing

[![crates.io](https://img.shields.io/crates/v/rudof_typing.svg)](https://crates.io/crates/rudof_typing)
[![docs.rs](https://img.shields.io/docsrs/rudof_typing)](https://docs.rs/rudof_typing)

A generic cache from `(node, shape label)` pairs to validation outcomes, with an observer hook. The rudof validators share it.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_typing
```

## Usage

A validator proves `(node, shape label)` pairs, sometimes several times through different recursive paths. The cache lets the validator prove a pair once and reuse the result.

| Item | Purpose |
| --- | --- |
| `Typing<N, L, E, Ev>` | The cache. |
| `TypingObserver<N, L, E, Ev>` | Receives each new result at the moment the cache stores it. It can show progress, or keep the partial results of a validation that stops. |
| `ObservableTyping<N, L, E, Ev>` | A `Typing` that notifies observers. |

The type parameters are:

- `N`: the node type.
- `L`: the shape label type.
- `E`: the error type, which explains why a pair does not conform.
- `Ev`: the evidence type, which explains why a pair conforms.

For example, ShEx validation uses `Node`, `ShapeLabelIdx`, `ValidatorError` and `Reason`.

## Documentation

See the [API reference](https://docs.rs/rudof_typing) for all public types and functions.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.
