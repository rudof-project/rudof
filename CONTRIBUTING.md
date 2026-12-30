# Contributing to rudof

Thanks for wanting to help. rudof is a semantic-less tool for the Semantic Web written in Rust,
and contributions of every size are welcome.

This page gets you started. The policies it links to explain how the project is run.

| If you want to know | Read |
| --- | --- |
| How work is organised: types, labels, priorities, milestones | [Issue policy](./dev-docs/contributing/issues.md) |
| Which label to put on something | [Label reference](./dev-docs/contributing/labels.md) |
| How to name branches, write commits and get a pull request merged | [Development workflow](./dev-docs/contributing/workflow.md) |
| When your change will actually ship | [Releases](./dev-docs/contributing/releases.md) |
| Whether you can use AI assistants | [Use of AI](./dev-docs/contributing/ai.md) |
| Who decides what | [GOVERNANCE.md](./GOVERNANCE.md) |
| How to behave | [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md) |
| How to report a vulnerability | [SECURITY.md](./SECURITY.md) |
| What AI coding agents must follow in this repository | [AGENTS.md](./AGENTS.md) |

Contributor documentation, including the [architecture overview](./dev-docs/architecture.md), lives in [`dev-docs/`](./dev-docs/). The [user manual](https://rudof-project.github.io/rudof/) is a separate site.

## Getting set up

You need a recent stable [Rust toolchain](https://rustup.rs/).

Unless you are a maintainer with push access,
[fork the repository](https://github.com/rudof-project/rudof/fork) first and clone your fork:

```sh
git clone --recurse-submodules https://github.com/<your-user>/rudof
cd rudof
git remote add upstream https://github.com/rudof-project/rudof
cargo build --release
cargo test --workspace
```

Maintainers clone `rudof-project/rudof` directly and need no `upstream` remote.

The test suites for ShEx, SHACL, microdata, RDFa and JSON-LD are git submodules. If you cloned without `--recurse-submodules`,
run `git submodule update --init --recursive`.

The full test run needs two extra tools that CI also installs:

- [Graphviz](https://graphviz.org/download/), for the tests that render diagrams.
- The WebAssembly target. If you change a crate that builds for WebAssembly, install it:

```sh
rustup target add wasm32-unknown-unknown
```

Install the [pre-commit](https://pre-commit.com/) hooks so formatting and linting run before each
commit, it is the same set of checks CI runs:

```sh
pip install pre-commit
pre-commit install
```

### Nix development shell

If you use [Nix](https://nixos.org/download) with flakes enabled, the repository has a development shell with all the required tools. Run this command from the repository root:

```sh
nix develop
```

To run one command without an interactive shell, use `nix develop --command`:

```sh
nix develop --command cargo test
```

If you use [direnv](https://direnv.net/), you can load the shell when you enter the folder:

```sh
echo "use flake" > .envrc && direnv allow
```

## Development setup

### Build and run

`rudof_cli` is the default workspace member, so `cargo run` builds and runs the `rudof` binary:

```sh
cargo run -- validate examples/user.ttl --schema examples/user.shex --shapemap examples/user.sm
```

For an optimized binary, use `cargo build --release`. The binary is `target/release/rudof`.

On Windows, a build inside WSL (Windows Subsystem for Linux) can avoid problems with the native toolchain.

### Run the tests

Run all the tests:

```sh
cargo test --workspace
```

Run the tests of one crate:

```sh
cargo test -p shex_validation
```

The workspace tests also build and run the tests of the Python bindings (`pyrudof`). These tests link against the Python shared library (`libpython3.x`). They need:

- A Python 3.10 or later interpreter, available as `python3` or set in the `PYO3_PYTHON` environment variable.
- The Python shared library. Most Python distributions include it. On Debian and Ubuntu, install the `python3-dev` package.

If Python is outside the default library paths (for example Homebrew, pyenv or conda), the tests can fail with this error:

```text
error while loading shared libraries: libpython3.14.so.1.0: cannot open shared object file: No such file or directory
```

In that case, add the Python library folder to the loader path:

```sh
# Linux
export LD_LIBRARY_PATH="$(python3 -c 'import sysconfig; print(sysconfig.get_config_var("LIBDIR"))'):$LD_LIBRARY_PATH"
# macOS
export DYLD_LIBRARY_PATH="$(python3 -c 'import sysconfig; print(sysconfig.get_config_var("LIBDIR"))'):$DYLD_LIBRARY_PATH"
```

To skip the Python binding tests, exclude the crate:

```sh
cargo test --workspace --exclude pyrudof
```

### Run the W3C test suites

The ShEx and SHACL test suites are git submodules. The [`shex_testsuite`](./shex_testsuite) and [`shacl_testsuite`](./shacl_testsuite) READMEs explain how to run them. For example, the ShEx validation tests:

```sh
cargo run -p shex_testsuite -- -m shex_testsuite/shexTest/validation/manifest.jsonld -p failed
```

A summary of the SHACL 1.2 tests:

```sh
cargo run -p shacl_testsuite
```

### Logging

Set `RUST_LOG` to see the log output of rudof while you debug. The [troubleshooting page](https://rudof-project.github.io/rudof/general/troubleshooting.html) of the user manual explains the values.

```sh
RUST_LOG=debug cargo run -- data examples/user.ttl
```

### Benchmarks

The performance benchmarks are in [`benchmarks/`](./benchmarks). They are not published. Run them locally with Criterion, as their README explains.

CI runs these benchmarks with [CodSpeed](https://codspeed.io) in simulation mode on every push to `master` and on every pull request. CodSpeed posts a comment on the pull request with the change of each benchmark.

### Documentation

- The user manual is an [mdBook](https://rust-lang.github.io/mdBook/) in [`docs/`](./docs). Run `mdbook serve docs` to preview it. It is for users only.
- Contributor documentation goes in [`dev-docs/`](./dev-docs).
- Crate internals go in the README of each crate. crates.io shows that README.
- `docs/src/references/config.md` is written by hand from the configuration structs (`RudofConfig` and the structs that it contains). If you add, rename or change the default of a configuration key, update that page.
- The CLI pages in `docs/src/cli_usage/` end with the `--help` output of the command. If you change the options of a command, update its page.

## The short version of the process

1. **Find or open an issue.** Every change starts as an issue, using one of the
   [templates](https://github.com/rudof-project/rudof/issues/new/choose). The exception is trivial
   changes which can go straight to a pull request.
   Looking for somewhere to start? Try the [`good first issue`](https://github.com/rudof-project/rudof/labels/good%20first%20issue) label.
2. **Say you are taking it.** Comment on the issue so nobody duplicates your work. Before you write a
   large change, wait until a maintainer agrees with the approach.
3. **Branch** off `master` as `<type>/<issue-number>-<slug>`, for example
   `fix/827-rdf12-triple-terms`. On a fork that branch lives in your own copy.
4. **Commit** using [Conventional Commits](https://www.conventionalcommits.org/), with no AI
   co-authorship trailers.
5. **Open a pull request** whose title also follows Conventional Commits, referencing the issue as
   `Refs #123` (not `Closes #123`). From a fork, open it against `rudof-project:master`. If users can
   see the change, add a `CHANGELOG.md` entry under `## [Unreleased]`.

After the merge of the pull request, your issue stays open. When the release that contains your change
is published, a maintainer closes it. This is deliberate: the problem is not solved until people
can install a version without it.

## Questions

Questions about using rudof belong in
[Discussions](https://github.com/rudof-project/rudof/discussions) or the
[FAQ](https://github.com/rudof-project/rudof/wiki/FAQ), not in issues.

## Licensing

By contributing you agree that your contribution is dual-licensed under the MIT and Apache-2.0
licenses, as described in the [README](./README.md#license).
