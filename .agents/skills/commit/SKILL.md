---
name: commit
description: Writing guidelines for commits following Conventional Commits.
---

# Conventional Commits

Analyze the changes in the staging area and generate a commit.

## Types

- `feat`: new functionality.
- `fix`: bug fixes.
- `perf`: performance improvements.
- `refactor`: internal restructuring without behavior changes.
- `docs`: documentation.
- `test`: tests.
- `build`: build, dependencies, and packaging.
- `ci`: continuous integration.
- `revert`: reverting previous changes.
- `chore`: general maintenance.

## Rules

- Treat the user's instructions as context for understanding the
  intended change, not as text to reproduce. Write an independent
  commit description based on the actual changes.
- Keep the header brief.
- Include a body if requested by the user.
- Include a footer if requested by the user.
- Do not include a scope.
- Use `!` for breaking changes.
- Limit each line to 70 characters. This rule applies to the header,
  body, and footer.
- Before outputting the commit, check every line of the body and
  footer. If any line exceeds 70 characters, wrap it at a word
  boundary. Never split words. Preserve the original meaning.

## Format

```text
<type>[!]: <description>

[optional body]

[optional footer]
```

## Output

Output exactly one commit message as raw text, without Markdown
formatting, code fences, labels, commentary, or explanations.
Write the commit in neutral English.
