# Project record

## Objective

Convert and validate a skill across Claude Code, Codex and Cursor: paths, frontmatter fields and rule formats, with a compatibility matrix

## Scope

- In scope: the public API documented in [README.md](../README.md), documented and tested.
- Out of scope: anything that needs dependencies or I/O without an accepted ADR.

## Timeline

| Date | Event |
|---|---|
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric | Value |
|---|---|
| Tokens (input / output) | 2823811 / 64152 |
| Hours (human) | pending measurement |
| Cost (USD) | 1.6630 |

## Factory run sk023 (measured from API usage)

| Date (UTC) | Phase | Model | Batch | Input | Output | Cache write | Cache read | Cost (USD) |
|---|---|---|---|---|---|---|---|---|
| 2026-12-03 | generation | google/gemini-4-argon | yes | 6836 | 23120 | 0 | 0 | 0.4897 |
| 2026-12-03 | generation | google/gemini-4-argon | yes | 6993 | 24588 | 0 | 0 | 0.5197 |
| 2026-12-03 | fix-1 | google/gemini-3.8-flash | no | 154310 | 7633 | 0 | 616499 | 0.1906 |
| 2026-12-03 | fix-2 | google/gemini-3.8-flash | no | 157541 | 5713 | 0 | 564644 | 0.1819 |
| 2026-12-03 | fix-3 | google/gemini-3.8-flash | no | 124858 | 1387 | 0 | 461599 | 0.1335 |
| 2026-12-03 | audit | google/gemini-3.8-flash | no | 124445 | 736 | 0 | 580422 | 0.1396 |
| 2026-12-03 | docs | google/gemini-3.1-flash-lite | no | 25664 | 975 | 0 | 0 | 0.0079 |

Total: $1.6630. Prices: vertex line, as measured by its adapter. Providers serve the current version of each model id, so the date tells which version answered; versions, launch stages and price sources per line are in the factory's model register (docs/MODELS.md).
