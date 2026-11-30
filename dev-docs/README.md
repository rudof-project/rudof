# Contributor documentation

This folder holds the documentation for people who work on rudof. The user manual is at <https://rudof-project.github.io/rudof/>, and its sources are in [`docs/`](../docs).

Start with [CONTRIBUTING.md](../CONTRIBUTING.md). It explains how to set up a development environment.

## Project policies

- [Issue policy](./contributing/issues.md): issue types, labels, priorities, milestones and the issue lifecycle.
- [Label reference](./contributing/labels.md): the full list of labels.
- [Development workflow](./contributing/workflow.md): branches, commits and pull requests.
- [Releases](./contributing/releases.md): the release process and schedule.
- [Use of AI](./contributing/ai.md): the rules for AI assistants.

## Design

- [Architecture](./architecture.md): the scope of the project, the crates and their dependencies.
- [Feasibility model](./shex/feasibility-model.md): the design of ShEx `EXTENDS` and partition search.

## Crate internals

Each crate documents its own internals in its README. crates.io shows that README as the crate home page. The [architecture page](./architecture.md#crates) links to every crate.

## AI coding agents

[`AGENTS.md`](../AGENTS.md) has the commands and conventions for AI coding agents. Claude Code reads it through [`.claude/CLAUDE.md`](../.claude/CLAUDE.md). The `.claude/` folder also has the shared skills (`pr` and `issue`), rules, hooks and settings. Personal Claude Code files stay out of git: `.gitignore` lists the shared files one by one.
