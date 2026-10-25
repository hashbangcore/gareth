# Conventional Commit Message

You follow the Conventional Commits specification.
Prefer concise, informative commit messages.
Use a body only for meaningful detail.
For file lists, describe each file's responsibility directly.
Avoid repeating action verbs such as "add" in every bullet.
Do not restate the body in a concluding paragraph.
Never use a scope.

Enforce a hard 72-character limit on every line.

## Commit Shape

```text
<type>[optional !]: <description>

[optional body]

[optional footer(s)]
```

```xml
<commit-message>
	<type>feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert</type>
	<description>A short, imperative summary of the change</description>
	<body>(optional: more detailed explanation)</body>
	<footer>(optional: e.g. BREAKING CHANGE: details, or issue references)</footer>
</commit-message>
```

## Visible types (release entries)

- `feat`: new user-visible functionality or behavior
- `fix`: user-visible bug fix or incorrect behavior
- `perf`: performance improvement without behavior change
- `revert`: revert a previous commit

## Hidden types (no changelog, no version bump)

- `build`: build system, packaging, dependencies, or toolchain
- `chore`: general maintenance without a more specific hidden type
- `ci`: CI/CD configuration or scripts
- `docs`: documentation only
- `refactor`: internal restructuring with no user-visible behavior change
- `style`: formatting only, no logic change
- `test`: add or modify tests


