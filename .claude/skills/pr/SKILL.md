---
name: pr
description: Commit changes and open a pull request following rudof conventions (issue first, Conventional Commits, Refs #, the repository PR template, changelog, no AI attribution). Use for every commit or pull request in this repository, including a plain "commit this".
argument-hint: "[issue-number]"
---

# Commit and pull request

## Current state

!`git status --short --branch`

## 1. Issue

Get the issue number from `$ARGUMENTS` or the conversation. If there is none, ask for it and
stop, and offer to open one with the `issue` skill. Typos and one-line obvious fixes are the only
exception.

Read the issue with `gh issue view <n>`. Make sure that the change does what the issue agreed,
and nothing more.

## 2. Scope

The change must be one concern. If the diff mixes concerns, propose how to split it before you
commit anything.

## 3. Branch

Never commit to `master`. If you are on it, create a branch named `<type>/<issue>-<short-slug>`,
for example `fix/827-rdf12-triple-terms`. The slug has two to four lowercase words separated by
hyphens. Contributors without push access work in a fork, with the same branch name.

## 4. Checks

Before you commit, run the checks of the pull request template, `@.github/pull_request_template.md`:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --workspace -- -D warnings
cargo test --workspace
```

If the change touches a crate that builds for WebAssembly, also run
`cargo check --workspace --target wasm32-unknown-unknown`. If the change touches `docs/`, run
`mdbook build docs`. If a check fails, fix the problem first. If a check cannot run on this
machine (for example, a missing system library), tell the user which check and why.

## 5. Commit

Make small commits: one logical step each, and each one must leave the code building. A refactor
that prepares the ground goes in its own commit, before the change that relies on it. Do not mix
formatting or renames with behavior changes.

Use [Conventional Commits](https://www.conventionalcommits.org/):

```text
<type>(<scope>)!: <summary>

<optional body: why, not what>
```

- `type`: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci` or `chore`.
- `scope`: optional. Use the crate name (`shacl`, `rudof_lib`, `rudof_cli`) or the area name from
  `@.github/labels.yml` (`shex`, `docs`, `ci`).
- `!`: only for breaking changes.
- Summary: imperative, lowercase, no final period. The first line is at most 72 characters.
- No `Co-Authored-By:` trailer for an AI tool, and no other AI attribution. See
  `@dev-docs/contributing/ai.md`.

Stage only the files that belong to this change, by name, not with `git add -A`.

If the user only asked for a commit, stop here.

## 6. Changelog

Before you open the pull request, make sure that the branch adds an entry to `CHANGELOG.md`
under `## [Unreleased]`, in the right section (`Added`, `Changed`, `Deprecated`, `Removed`,
`Fixed`, `Security`). Start the entry with the crates it affects, for example `` `shacl`: ``.
Write it for users: what changed and why it matters to them, with a link to the issue. Do not
copy the commit message. `@dev-docs/contributing/releases.md` has the rules.

If the entry is missing, write it, show it to the user, and commit it as `docs: <summary>`.

Changes that users cannot notice (internal refactors, tests, CI, contributor tooling) need no
entry. Tell the user instead of adding one.

## 7. Pull request

1. Push the branch with `git push -u origin <branch>`.
2. Title: a valid Conventional Commit. Pull requests are squash-merged, so the title becomes the
   commit on `master` and a line in the release notes.
3. Body: read `@.github/pull_request_template.md` and fill it in.
   - Keep every heading and the checklist, in the order of the template. Remove the HTML
     comments.
   - "Related issue": `Refs #<n>`. Never `Closes #<n>` or `Fixes #<n>`, because issues close
     when the release is published.
   - "What this changes": what the change does and why, for a reviewer who has not read the
     issue.
   - "How it was verified": the tests, commands, schemas and data that prove the change.
   - "Impact on users": the change for CLI, library or binding users, or "None".
   - Checklist: tick only what is true. If an item does not hold, leave it unticked and say why
     below it.
4. Write the body to a temporary file and run
   `gh pr create --base master --title "<title>" --body-file <file>`.
   From a fork, add `--repo rudof-project/rudof`.
5. Add the `area/*` labels that match. Use only labels listed in `@.github/labels.yml`.
6. Report the pull request URL. Remind the user to link the issue in the Development field of
   the pull request, because `Refs #` does not link it.
