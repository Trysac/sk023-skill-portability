# Embed Versioned Target Compatibility Data and Dereference Symlinks on Conversion

Status: accepted (generated, pending human review)

## Context

Agent skills authored for Claude Code, Codex, and Cursor use different folder conventions, allowed frontmatter fields, and metadata requirements, while symbolic links inside skill folders fail on Windows.

## Decision

Store the target specification table as versioned data in src/targets.json (embedded via include_str! with verification date 2025-05-01), implement deterministic zero-dependency validation and conversion in Rust, materialize symlinks as real file copies during conversion without mutating the source directory, and ship a standalone POSIX sh Lite checker.

## Consequences

The library and CLI operate deterministically offline with zero external runtime dependencies, roundtrip conversions preserve portable content, and Lite users can detect symlinks and hardcoded paths without compiling Rust.
