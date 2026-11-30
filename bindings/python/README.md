# pyrudof

[![PyPI](https://img.shields.io/pypi/v/pyrudof)](https://pypi.org/project/pyrudof/)
[![Documentation](https://readthedocs.org/projects/pyrudof/badge/?version=latest)](https://pyrudof.readthedocs.io)

Python bindings for [rudof](https://github.com/rudof-project/rudof), a semantic-less tool for the Semantic Web. With `pyrudof`, you can load RDF and property graph data and validate it with ShEx, SHACL or PG-Schema. You can also run SPARQL queries, convert and compare schemas, read DCTAP profiles and service descriptions, and generate synthetic data.

The package is a thin binding. The logic is in the Rust crates `rudof_lib` and `rudof_generate`. The package converts values between the two languages, turns Rust errors into Python exceptions, and gives a Python API.

## Installation

The package needs Python 3.10 or later. The wheels are on [PyPI](https://pypi.org/project/pyrudof/):

```sh
pip install pyrudof
```

The wheels are `abi3-py310`, so one wheel per platform serves all supported Python versions. The package has no Python runtime dependencies.

## Usage

```python
from pyrudof import RDFFormat, Rudof, ShapeMapFormat, ShExFormat

schema = """
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string }
"""
data = """
PREFIX : <http://example.org/>
:alice :name "Alice" .
"""

with Rudof() as rudof:
    rudof.read_shex(schema, ShExFormat.ShExC)
    rudof.read_data(data, RDFFormat.Turtle)
    rudof.read_shapemap(":alice@:Person", ShapeMapFormat.Compact)
    report = rudof.validate_shex()
    print(f"conforms: {report.conforms}")
```

## Documentation

- The [pyrudof documentation](https://pyrudof.readthedocs.io) has the API reference, guides and examples.
- The [`examples/`](https://github.com/rudof-project/rudof/tree/master/bindings/python/examples) folder has runnable examples for each domain.
- The [rudof tutorials](https://rudof-project.github.io/tutorials) are Jupyter notebooks that use `pyrudof`.

## Development

Run all the commands below in `bindings/python/`. CI runs the same commands, in
`.github/workflows/python.yml`.

### Setting up

```sh
python -m venv .venv
source .venv/bin/activate          # Windows: .venv\Scripts\Activate.ps1

pip install -e '.[dev]'
```

`pip install -e` builds the extension through maturin, so the first run compiles the Rust
workspace and takes a while. Afterwards, rebuild just the extension with:

```sh
maturin develop                    # debug build, fast to compile
maturin develop --release          # optimised, what you want for benchmarks
```

### Testing

```sh
pytest                             # the whole suite
pytest -k shex                     # just the ShEx examples
pytest -x -q                       # stop at the first failure

mypy                               # strict type-check of python/, examples/ and tests/
```

### Regenerating what is generated

```sh
# 1. Type stubs, from the Rust annotations
cargo run --bin stub_gen --features stub-gen

# 2. The documentation's examples page, from examples.toml
python docs/generate_examples_doc.py --update
python docs/generate_examples_doc.py --check       # non-zero if stale
python docs/generate_examples_doc.py --dry-run     # preview without writing

# 3. The HTML documentation
python -m sphinx -b html docs docs/_build/html
```

`-W` to turn warnings into errors, and `-E` to force a full rebuild rather than an
incremental one:

```sh
python -m sphinx -b html -E -W docs docs/_build/html
python -m sphinxlint docs/*.rst
```

Then open `docs/_build/html/index.html`.

### Building wheels

```sh
maturin build --release            # wheel into target/wheels/
maturin sdist                      # source distribution
pip install --force-reinstall target/wheels/pyrudof-*.whl
```

## Internals

### Package layout

The crate builds a mixed Rust and Python package. `[tool.maturin] python-source = "python"` makes `python/pyrudof/` the importable package. The compiled extension is the private submodule `pyrudof._pyrudof`.

| Path | Role | Notes |
|---|---|---|
| `src/lib.rs` | PyO3 module declaration and exports | The central export surface. The `#[pymodule]` is `_pyrudof`. |
| `src/macros.rs` | Shared binding macros | Enum bridging, error wrapping, GIL-release helpers |
| `src/error.rs` | Python exception types | One exception class per failure domain |
| `src/input.rs`, `src/output.rs` | Input/output plumbing | `PathLike`/`str`/URL inputs, captured-string outputs |
| `src/config.rs` | `RudofConfig` wrapper | Default config and `from_path` |
| `src/api/**` | The `Rudof` session, split by domain | `api/session.rs` holds the class. `api/mod.rs` has only declarations. |
| `src/formats/**` | Format enums and result types | One file per format family |
| `src/generate/**` | Generator API wrappers | Includes the Tokio runtime bridge |
| `src/bin/stub_gen.rs` | Regenerates the type stub | `cargo run --bin stub_gen --features stub-gen` |
| `python/pyrudof/__init__.py` | Public Python surface | Re-exports every name from `pyrudof._pyrudof` |
| `python/pyrudof/py.typed` | PEP 561 marker | Makes the annotations visible to type-analysis tools |
| `python/pyrudof/_pyrudof/__init__.pyi` | Generated type stub | In git. If a new generation gives a different file, CI fails. |
| `examples/examples.toml` | Examples manifest | Categories, order, metadata, test policy |
| `examples/_registry.py` | Manifest parsing and validation | Validates source files and metadata |
| `examples/**` | Executable Python examples | Organized by domain folders |
| `tests/test_examples.py` | Parametrized example tests | One test per manifest entry |
| `docs/generate_examples_doc.py` | Auto-generates examples docs | Reuses `examples._registry` |

### Two layers

`pyrudof` is a hand-written Python package (`python/pyrudof/__init__.py`). `pyrudof._pyrudof` is the PyO3 extension that maturin builds from `src/`. A new class needs changes in three places:

1. `src/lib.rs`: register the class on the module. Otherwise it does not exist at runtime.
2. `python/pyrudof/__init__.py`: add the class to the import list and to `__all__`. Otherwise it is only available as `pyrudof._pyrudof.X`.
3. The stub: annotate the type with `#[gen_stub_pyclass]` and `#[gen_stub_pymethods]`, and run `cargo run --bin stub_gen --features stub-gen`.

### Tests and examples

One manifest drives the tests and the documentation, so they stay in step:

| Component | Purpose |
| --- | --- |
| `examples/examples.toml` | Declares the categories, order, examples, files, `expected_output` and `skip_test`. |
| `examples/_registry.py` | Validates the manifest entries and builds the catalog. |
| `tests/test_examples.py` | One parametrized `pytest` case per manifest entry. |
| `docs/generate_examples_doc.py` | Writes `docs/examples.rst` from the same registry. |

For each entry without `skip_test`, the test does these steps:

1. It changes the working directory to `bindings/python/examples`.
2. It runs the script with `runpy.run_path(..., run_name="__main__")`.
3. It makes sure that each `expected_output` string is in stdout.

An entry with `skip_test` is still compiled and must have a `main()`. Another test makes sure that each `.py` file in `examples/` is in the manifest.

### Dependencies

- Rust: `pyo3` (the Python interface), `pythonize` (value conversion), `rudof_lib`, `rudof_generate` and `tokio` (to run async generation from synchronous Python calls).
- Tools: `maturin` (wheels), `pyo3-stub-gen` (the `.pyi` stub), `mypy` (strict type checks), `pytest`, `sphinx`, `sphinx-lint` and `sphinxawesome-theme`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.
