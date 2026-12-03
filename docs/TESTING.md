# Testing Strategy

- **Fixture-based Unit & Integration Tests (`tests/api.rs`)**: Every rule (`SK023-R01`..`SK023-R06`) has both a positive and a negative fixture under `tests/fixtures/`. Fixtures with restricted folder names (such as `scripts.dir`) are staged into temporary directories before running.
- **Roundtrip & Determinism Tests**: Verifies `Claude -> Codex -> Claude` conversion preserves content without touching the source folder, and verifies two consecutive runs produce byte-identical JSON and Markdown output.
- **Property Tests (`proptest`)**: Fuzzes target and format parsers on arbitrary Unicode strings.
