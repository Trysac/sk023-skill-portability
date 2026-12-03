# Architecture

## Overview

`skill-portability` (`sk023`) is structured as a zero-dependency Rust library (`src/lib.rs`) paired with a thin CLI entry point (`src/main.rs`) and a standalone POSIX `sh` Lite skill under `skill/skill-portability/`.

## Components

1. **Versioned Target Table (`src/targets.json`)**: Embedded at compile time via `include_str!`. Stores the verification date (`2025-05-01`), layout patterns, and supported/required frontmatter fields for `claude`, `codex`, and `cursor`.
2. **Validator (`validate_skill`)**: Parses `SKILL.md` YAML frontmatter and body, enforces 1 MiB file size and 16-level directory depth limits, checks rules `SK023-R01` through `SK023-R06`, and returns a deterministically sorted `PortabilityReport`.
3. **Converter (`convert_skill`)**: Copies a skill tree into the output directory while dereferencing symlinks (`fs::metadata` + `fs::copy`), strips frontmatter fields unsupported by the target agent, and emits `RULE.mdc` alongside `SKILL.md` when targeting Cursor.
