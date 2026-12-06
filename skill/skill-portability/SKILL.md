---
name: skill-portability
description: "Convert and validate a skill across Claude Code, Codex and Cursor: paths, frontmatter fields and rule formats, with a compatibility matrix. Use when publishing one skill for several agents or fixing cross-platform layout."
metadata:
  version: "1.0.0"
---

# Skill Portability (Lite)

Validate and prepare an agent skill so it works across **Claude Code**, **Codex**, and **Cursor** without broken symlinks on Windows or tool-specific path leaks.

## When to Use

- Converting a skill from Claude Code to Codex or Cursor.
- Checking whether an existing skill folder works across other agents.
- Generating or consulting the compatibility matrix across agents.
- Diagnosing symlinks that fail on Windows checkouts.

## When NOT to use

- Writing the skill content itself or its description: use skill-trigger-writer.
- Agents other than Claude Code, Codex and Cursor: the compatibility matrix does not cover them.
- Checking a third-party skill before installing it: use skill-supply-guard.
- Measuring whether the converted skill behaves the same on each agent: run skill-evals per platform.
- Repo-wide agent context files (AGENTS.md per stack): use agents-md-by-stack.

## Agent Flow

1. Read the source `SKILL.md` and inspect the directory layout.
2. Consult `references/compatibility-matrix.md` to review supported frontmatter fields and target paths.
3. Run the standalone POSIX check script on the skill directory:
   ```sh
   sh skill/skill-portability/scripts/check.sh ./path/to/skill
   ```
4. If the full `sp` CLI is installed, convert and validate for the target agent:
   ```sh
   sp matrix --format md
   sp convert ./path/to/skill --to codex --out ./out/my-skill
   sp validate ./out/my-skill --target codex
   ```
5. Replace any reported symlinks (`SK023-R03`) with real file copies and replace any hardcoded `~/.claude/`, `~/.codex/`, or `~/.cursor/` paths (`SK023-R02`) with paths relative to the skill root.
