# Benchmarks

Performance benchmarks for [rudof](https://github.com/rudof-project/rudof).

| Crate | What it measures |
| --- | --- |
| [`bench-shex`](./bench-shex/) | Criterion benchmarks for the ShEx pipeline: parse, compile, validator start, validation and end-to-end, on a fixed corpus and on generated cases whose size grows. |

Run them locally:

```sh
cargo bench -p bench-shex
```

The README of each crate has the details.

The published results are in the [benchmarks page](https://rudof-project.github.io/rudof/references/benchmarks.html) of the user manual.
