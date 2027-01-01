<!--
Instructions for AI coding agents that work on rudof. Follows the AGENTS.md convention
(https://agents.md/). Keep it short: under 150 lines. Put details in the documents it links to.
Claude Code reads this file through .claude/CLAUDE.md.
-->

# rudof

rudof is a semantic-less tool for the Semantic Web, written in Rust. It is a Cargo workspace with one crate per subsystem. `rudof_cli` (the `rudof` binary) is the default member, and `rudof_lib` is the main library. [`dev-docs/architecture.md`](dev-docs/architecture.md) lists the crates and their dependencies.

# Commands

```sh
cargo build                                    # the rudof binary (default member)
cargo test --workspace                         # all tests (needs Python 3.10+ for pyrudof)
cargo test --workspace --exclude pyrudof       # all tests without the Python bindings
cargo test -p <crate>                          # one crate, for example shex_validation
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --workspace -- -D warnings
cargo check --workspace --target wasm32-unknown-unknown   # if a WebAssembly crate changed
git submodule update --init --recursive        # the ShEx, SHACL, microdata, RDFa and JSON-LD test suites
mdbook serve docs                              # preview the user manual
```

# Code conventions

- Write the test first for a new feature or a bug fix, and make sure that it fails before you implement the change. Docs, configuration and pure refactors that existing tests cover are exceptions.
- Keep comments short. Explain why, not what.
- Do not add dependencies without a reason in the pull request.
- Declare the version of each dependency in `[workspace.dependencies]` of the root `Cargo.toml`.
  The crates use `<name>.workspace = true`, or `{ workspace = true, features = [...] }`.
  There are two exceptions, and each one needs a comment in the `Cargo.toml` of the crate:
  - A dev-dependency that `cargo publish` must drop has only a `path` and no version.
  - A dependency that has the same name as a workspace dependency, but is a different package.
- Crates that build for WebAssembly must keep building for `wasm32-unknown-unknown`. Gate native-only code with `#[cfg(not(target_family = "wasm"))]`.

# Workflow conventions

- Every change starts from an issue. Typos and one-line obvious fixes are the only exception.
  See [`dev-docs/contributing/issues.md`](dev-docs/contributing/issues.md).
- Branch from `master` as `<type>/<issue>-<short-slug>`, for example `fix/827-rdf12-triple-terms`.
  Never commit to `master`. See [`dev-docs/contributing/workflow.md`](dev-docs/contributing/workflow.md).
- Commits and pull request titles follow [Conventional Commits](https://www.conventionalcommits.org/).
  Pull requests are squash-merged, so the title becomes the commit on `master`.
- Pull requests reference the issue as `Refs #<n>`, never `Closes #<n>` or `Fixes #<n>`.
  An issue stays open until the release with the change is published.
- One concern per pull request. If it needs "and also", split it.
- User-visible changes need an entry under `## [Unreleased]` in `CHANGELOG.md`.
- No AI co-authorship trailers in commits (`Co-Authored-By:` for an AI tool), and no AI
  attribution in pull requests. The person who opens the pull request is its author and must be
  able to explain every line. See [`dev-docs/contributing/ai.md`](dev-docs/contributing/ai.md).

# Documentation

| What | Where |
| --- | --- |
| The user manual (mdBook, deployed to GitHub Pages) | `docs/src/`. For users only. |
| Contributor and design documentation | `dev-docs/` |
| The purpose, usage and internals of a crate | The `README.md` of the crate, which crates.io shows |
| The development setup | `CONTRIBUTING.md` |

- User-visible changes update the manual under `docs/src/`.
- Each CLI page in `docs/src/cli_usage/` has the same structure: `# rudof <command>`, a summary,
  examples, `## Options` with the current `--help` output, and `## See also`. If you change the
  options of a command, update the `## Options` block of its page.
- `docs/src/references/config.md` is written by hand from the configuration structs. If you add,
  rename or change the default of a configuration key, update it.
- Write documentation in plain English: short sentences (at most 25 words), active voice, simple
  tenses, one instruction per sentence, no em-dashes and no semicolons in prose.
- Examples in the documentation must be real. Run them, and paste the real output.

# Gotchas

- `rudof_cli` links `lbug` (LadybugDB), which needs OpenSSL at link time. On Windows without
  OpenSSL, `cargo check` and `cargo clippy` work but `cargo build` of the binary fails to link.
- `pgschema` generates its parsers into `OUT_DIR` from the `.rustemo` grammars in
  `pgschema/src/parser/`. Do not commit generated parser files.
- `rudof_lib`, `pyrudof`, `rudof_wasm` and `rudof_mcp` have Cargo features. A change can compile
  with the default features and fail with others. `--all-features` and the WebAssembly check
  find most of these problems.
