---
name: issue
description: Open a GitHub issue in rudof with the repository's issue forms (bug report, feature request, documentation, task or refactor), issue types and labels. Use when asked to open, file or draft an issue, or when work is requested that has no issue yet.
argument-hint: "[short description]"
---

# Open an issue

## 1. Look for duplicates

Run `gh issue list --repo rudof-project/rudof --state all --search "<keywords>"`. If an existing
issue covers the request, show it to the user and stop.

## 2. Choose the form

| Situation | Form | Issue type |
| --- | --- | --- |
| Something behaves differently from what is documented or specified | `@.github/ISSUE_TEMPLATE/bug_report.yml` | `Bug` |
| A new capability, or an extension of one | `@.github/ISSUE_TEMPLATE/feature_request.yml` | `Feature` |
| The manual, a README, doc comments or examples | `@.github/ISSUE_TEMPLATE/documentation.yml` | `Documentation` |
| An internal change with no observable difference | `@.github/ISSUE_TEMPLATE/task.yml` | `Refactor` |
| CI, dependencies, releases, housekeeping | `@.github/ISSUE_TEMPLATE/task.yml` | `Task` |

Blank issues are disabled, so every issue uses a form.

These are not issues:

- A question about how to use rudof. Point the user to the Discussions link in
  `@.github/ISSUE_TEMPLATE/config.yml`.
- A security vulnerability. Point the user to `@SECURITY.md`.

## 3. Draft the body

Read the YAML of the chosen form. `gh` cannot fill forms, so write the body the same way GitHub
renders a submitted form: one `### <label>` heading per field, in the order of the form, and then
the value.

- Fill every field with `required: true`. If you do not have the information, ask. Never invent
  a reproduction, an output or a version.
- `dropdown` fields: use one of the listed options, word for word.
- Fields with `render: shell`: put the value in a fenced code block.
- `checkboxes` fields: write each option as `- [x]` or `- [ ]`.
- Leave out `markdown` blocks. They are only guidance text in the form.
- Leave out optional fields that have no content.

Title: a plain description of the problem or the capability, in English. It is not a
Conventional Commit. The pull request title will be one.

## 4. Type and labels

- Set the issue type of the table in step 2 with `--type`.
- Apply the `labels:` list of the form. It includes `status/needs-triage`.
- Add the `area/*` labels that fit, at least one. Add `platform/*` or `spec/*` labels only when
  the issue is specific to that target or specification.
- Do not set `priority/*` or a milestone. Maintainers set them at triage.
- Use only labels listed in `@.github/labels.yml`. `@dev-docs/contributing/labels.md` explains
  each label.

## 5. Confirm and create

Opening an issue is public. Show the user the title, type, labels and body, and wait for their
approval. Then write the body to a temporary file and run:

```sh
gh issue create --repo rudof-project/rudof --title "<title>" --type "<type>" \
  --body-file <file> --label "<l1>" --label "<l2>"
```

Report the issue URL and number. To start the work, use the branch name
`<type>/<number>-<short-slug>` and the `pr` skill.
