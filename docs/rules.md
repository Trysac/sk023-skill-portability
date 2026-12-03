# Portability Rules Reference

Every rule emitted by `skill-portability` has a stable identifier (`SK023-R01` through `SK023-R06`).

## `SK023-R01` — Frontmatter field not supported by target

- **What**: A YAML frontmatter key in `SKILL.md` is not in the target agent's supported field set (for example `allowed-tools` or `model` when converting from Claude Code to Codex).
- **Why**: Target agents ignore or reject unknown frontmatter keys, causing silent loss of tool constraints or model hints.
- **Fix**: Remove the target-specific key or document the requirement inside the Markdown instructions.
- **Heuristic caveat**: Top-level `key: value` pairs inside the opening `---` frontmatter block are inspected.

## `SK023-R02` — Absolute or tool-specific path in body

- **What**: The body of `SKILL.md` references an agent-specific path (`~/.claude/`, `~/.codex/`, `~/.cursor/`, `.claude/skills/`, `.codex/skills/`, `.cursor/rules/`) or an OS-specific root (`/Users/`, `/home/`, `C:\`).
- **Why**: Hardcoded paths break when the skill is installed under another agent's folder or on another operating system.
- **Fix**: Reference helper scripts and checklists using POSIX paths relative to the skill directory (for example `scripts/check.sh` or `references/checklist.md`).
- **Heuristic caveat**: Matches path tokens inside prose and code blocks; illustrative examples mentioning those paths will also be flagged.

## `SK023-R03` — Symlink present in skill folder

- **What**: A file or directory inside the skill folder is a symbolic link.
- **Why**: Symbolic links frequently fail on Windows checkouts (`core.symlinks=false` or unprivileged developer machines) and when packaging skills.
- **Fix**: Run `sp convert` to materialize every symlink into a standalone file copy.
- **Heuristic caveat**: Inspects filesystem `symlink_metadata` directly.

## `SK023-R04` — Script extension or shebang not portable to Windows

- **What**: A script uses a shell-specific extension (`.bash`, `.zsh`, `.fish`, `.csh`, `.ksh`, `.command`) or a non-portable Unix shebang (`#!/bin/bash`, `#!/usr/bin/env bash`, `#!/bin/zsh`, `#!/bin/sh`).
- **Why**: Native Windows environments without WSL or Git Bash cannot execute Unix-only shebangs or bash-specific extensions directly.
- **Fix**: Provide cross-platform instructions or keep scripts dependency-free and invoked explicitly.
- **Heuristic caveat**: Inspects file extensions and the first `#!` line of text files in `scripts/`.

## `SK023-R05` — Cursor rule missing required metadata

- **What**: When targeting `cursor`, `SKILL.md` is missing non-empty `globs` or `alwaysApply` frontmatter fields.
- **Why**: Cursor rules require activation metadata (`globs` and `alwaysApply`) to know when to attach the rule to context.
- **Fix**: Add `globs: "**/*"` (or specific file patterns) and `alwaysApply: false` (or `true`) to frontmatter.
- **Heuristic caveat**: Checked only when `--target cursor` / `--to cursor` is selected.

## `SK023-R06` — Folder name does not match frontmatter `name`

- **What**: The skill directory's basename differs from the `name` field in `SKILL.md`.
- **Why**: Agent skill loaders index skills by directory name and expect it to match the declared `name`.
- **Fix**: Rename the skill folder or update `name:` in `SKILL.md` so both match.
- **Heuristic caveat**: Compares the immediate parent directory name of `SKILL.md` against the parsed `name` value.
