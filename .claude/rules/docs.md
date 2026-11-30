---
paths:
  - "docs/**/*.md"
  - "dev-docs/**/*.md"
  - "**/README.md"
  - "CONTRIBUTING.md"
  - "AGENTS.md"
---

# Documentation

## Where it goes

- `docs/src/` is the user manual. It is for users only: no architecture, no crate internals, no
  contributor policies.
- Crate internals go in the `README.md` of the crate. crates.io shows it as the crate home page,
  so use absolute URLs there, not relative links to other folders of the repository.
- Contributor and design documents go in `dev-docs/`.
- A new manual page goes in `docs/src/SUMMARY.md`. A moved or removed page gets an entry in
  `[output.html.redirect]` in `docs/book.toml`.

## How to write it

- Plain English. Short sentences: at most 20 words in procedures, 25 in descriptions.
- Active voice and simple tenses. Name the actor: "rudof writes", "you run".
- Use "can", "must" and "will". Do not use "should", "may", "might" or "could".
- No em-dashes, no semicolons and no contractions in prose.
- Condition before command: "If the build fails, read the log."
- No bold for emphasis, no emoji, no marketing words ("powerful", "seamless", "robust").
- Use one word for one meaning. For example, always "configuration", not "config" or "settings".
- Notes and warnings use the mdBook syntax `> [!NOTE]` and `> [!WARNING]`.

## Examples

- Every command and code example must work. Run it and paste the real output. Never invent
  output.
- Rust examples in the manual must compile against the current API.
- The `## Options` block of a CLI page is the current `rudof <command> --help` output.

## Check

- `mdbook build docs` must finish with no errors.
