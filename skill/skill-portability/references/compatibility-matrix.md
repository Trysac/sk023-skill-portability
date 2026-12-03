# Target Compatibility Matrix (Verified 2025-05-01)

| Target | Directory Layout | Supported Frontmatter | Required Frontmatter | Windows Symlinks |
|---|---|---|---|---|
| Claude Code (`claude`) | `.claude/skills/<name>/SKILL.md` | `name`, `description`, `allowed-tools`, `model`, `version`, `license` | `name`, `description` | Replace with file copies |
| Codex (`codex`) | `.codex/skills/<name>/SKILL.md` | `name`, `description`, `version`, `license` | `name`, `description` | Replace with file copies |
| Cursor (`cursor`) | `.cursor/rules/<name>/SKILL.md` + `RULE.mdc` | `name`, `description`, `globs`, `alwaysApply`, `version`, `license` | `name`, `description`, `globs`, `alwaysApply` | Replace with file copies |

## Portability Checklist

- [ ] `SKILL.md` starts with `---` YAML frontmatter containing `name` and `description`.
- [ ] Folder name matches the `name` field in `SKILL.md` (`SK023-R06`).
- [ ] No symlinks exist anywhere under the skill directory (`SK023-R03`).
- [ ] No `~/.claude/`, `~/.codex/`, `~/.cursor/`, `/Users/`, `/home/`, or `C:\` paths appear in `SKILL.md` (`SK023-R02`).
