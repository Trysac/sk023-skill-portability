# skill-portability

Convert and validate a skill across Claude Code, Codex and Cursor: paths, frontmatter fields and rule formats, with a compatibility matrix.

## Install

```sh
cargo install --path .
```

## Usage

Run from the CLI (`sp` or `skill-portability`) or as a Rust library:

```sh
sp validate ./my-skill --target codex --format md
```

Example output:

```markdown
# Skill Portability Report (validate -> codex)

Status: **FAIL** (1 finding(s))

| Rule | File | Line | Message |
|---|---|---|---|
| `SK023-R02` | `SKILL.md` | 6 | Non-portable or tool-specific path `~/.claude/skills/helper` in skill body |
```

Library example:

```rust
use skill_portability::{OutputFormat, Target, render_matrix};

let md = render_matrix(OutputFormat::Markdown);
assert!(md.contains("2025-05-01"));
assert_eq!(Target::parse("codex").unwrap(), Target::Codex);
```

## Exit codes

- `0`: No findings or conversion losses.
- `1`: One or more portability findings or conversion losses (`SK023-R01`..`SK023-R06`).
- `2`: Usage, CLI argument, or I/O error.
