<!--
Claude Code instructions for rudof. The shared instructions for every AI agent are in AGENTS.md,
imported below. Keep this file for what is specific to Claude Code.

Where things live:
  - Project commands and conventions        -> AGENTS.md (imported below)
  - Documentation writing rules             -> .claude/rules/docs.md (loads on docs and READMEs)
  - Commit and pull request procedure       -> .claude/skills/pr/SKILL.md
  - Issue procedure                         -> .claude/skills/issue/SKILL.md
  - fmt and clippy before finishing         -> Stop hook, .claude/hooks/stop-checks.sh
  - No AI attribution                       -> "attribution" in .claude/settings.json
  - Personal preferences                    -> CLAUDE.local.md, never committed

File references in rules and skills are written as `@path` inside backticks. The backticks stop
the import, so the file is not loaded into the context.
-->

@../AGENTS.md

# Claude Code

- Open issues with the `issue` skill.
- Every commit and pull request goes through the `pr` skill.
- The Stop hook runs `cargo fmt` and `cargo clippy` when a turn changed Rust or Cargo files.
  If it blocks, fix the problem before you finish.
