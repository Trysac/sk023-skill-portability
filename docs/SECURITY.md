# Security Model

## Threat Model

`skill-portability` inspects untrusted skill directories authored by third parties.

## Controls

- **No Code Execution**: Never executes scripts or hooks inside the analyzed skill folder.
- **No Network or Environment Reads**: Operates strictly on local files passed via arguments.
- **Resource Caps**: Enforces `MAX_FILE_BYTES` (1 MiB), `MAX_DIRECTORY_DEPTH` (16), and `MAX_SKILL_FILES` (512) to prevent denial-of-service via zip bombs or deep directory trees.
- **Safe Symlink Handling**: `validate_skill` uses `fs::symlink_metadata` to detect symlinks without traversing symlink loops.
