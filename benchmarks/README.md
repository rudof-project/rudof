# Benchmarks

Performance benchmarks for [rudof](https://github.com/rudof-project/rudof). They are not published to crates.io, and CI does not run them.

| Crate | What it measures |
| --- | --- |
| [`bench-shex`](./bench-shex/) | Criterion benchmarks for the ShEx pipeline: parse, compile, validator start, validation and end-to-end. |
| [`bench-issue730`](./bench-issue730/) | ShEx validation time as a function of the depth of chained shapes, on the corpus from issue [#730](https://github.com/rudof-project/rudof/issues/730). |

Run them locally:

```sh
cargo bench -p bench-shex
cargo run --release -p bench-issue730
```

The README of each crate has the details.

The published results are in the [benchmarks page](https://rudof-project.github.io/rudof/references/benchmarks.html) of the user manual.
