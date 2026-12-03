#!/bin/sh
# Lite portability checker: detects symlinks (SK023-R03) and non-portable paths (SK023-R02).

if [ "$#" -ne 1 ]; then
    echo "usage: check.sh <skill-dir>" >&2
    exit 2
fi

target_dir="$1"
if [ ! -d "$target_dir" ]; then
    echo "error: directory not found: $target_dir" >&2
    exit 2
fi

skill_file="$target_dir/SKILL.md"
if [ ! -f "$skill_file" ]; then
    echo "error: missing SKILL.md in $target_dir" >&2
    exit 2
fi

found=0

for item in "$target_dir"/* "$target_dir"/*/* "$target_dir"/*/*/*; do
    if [ -L "$item" ]; then
        rel_path=$(echo "$item" | sed "s|^$target_dir/||")
        echo "$rel_path:1: SK023-R03 Symlink present in skill folder (replace with file copy)"
        found=1
    fi
done

hits=$(awk '
    /~\/\.(claude|codex|cursor)\// || /\.(claude\/skills|codex\/skills|cursor\/rules)\// || /\/Users\// || /\/home\// || /[Cc]:\\/ {
        printf "SKILL.md:%d: SK023-R02 Non-portable or tool-specific path in body\n", NR
    }
' "$skill_file")

if [ -n "$hits" ]; then
    printf "%s\n" "$hits"
    found=1
fi

if [ "$found" -ne 0 ]; then
    exit 1
fi
exit 0
