# CLI and Library Usage

`skill-portability` (`sp`) converts and validates agent skills across **Claude Code**, **Codex**, and **Cursor**.

## Subcommands

### `sp matrix [--format json|md]`

Prints the versioned target compatibility matrix (including verification date `2025-05-01`, directory patterns, and supported/required frontmatter fields).

```sh
sp matrix --format md
sp matrix --format json
```

### `sp validate <dir> --target <claude|codex|cursor> [--format json|md]`

Validates `<dir>` against the target specification without modifying any files.

```sh
sp validate ./my-skill --target codex --format md
sp validate ./my-skill --target cursor --format json
```

### `sp convert <skill-dir> --to <claude|codex|cursor> --out <dir> [--format json|md]`

Copies `<skill-dir>` to `<dir>`, dereferencing symlinks into real file copies, filtering unsupported frontmatter keys for the target, generating `RULE.mdc` when targeting Cursor, and outputting a portability report.

```sh
sp convert ./my-skill --to codex --out ./dist/codex/my-skill --format md
```

## Flags

| Flag | Commands | Values | Default |
|---|---|---|---|
| `--target` / `--to` | `validate`, `convert` | `claude`, `codex`, `cursor` | Required |
| `--out` | `convert` | Output directory path | Required |
| `--format` | `matrix`, `validate`, `convert` | `json`, `md` | `md` |

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Success with zero portability findings or conversion losses |
| `1` | One or more portability findings or conversion losses (`SK023-R01`..`SK023-R06`) |
| `2` | CLI usage error, unknown target/format, malformed frontmatter, or I/O error |
