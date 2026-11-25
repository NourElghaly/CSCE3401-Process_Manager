#!/bin/bash
# design-guard.sh
#
# PreToolUse hook used by the design-session profiles in .claude/profiles/.
# It decides, mechanically, which files an agent may write during the
# DESIGN phase. Anything not on the allowlist is blocked with exit code 2.
#
# Usage (set in the profile's hooks config):
#   design-guard.sh research   -> may only append to the logs (prompt.md, changelog.md)
#   design-guard.sh edit       -> logs + design/*.md
#
# It fails closed: if anything is unexpected (no jq, no path, unknown mode),
# the tool call is blocked.

MODE="$1"
PROJECT_DIR="${CLAUDE_PROJECT_DIR}"

block() {
    echo "DESIGN GUARD ($MODE profile): $1" >&2
    exit 2
}

if [ -z "$PROJECT_DIR" ]; then
    block "CLAUDE_PROJECT_DIR is not set, so the guard cannot check paths. Blocking."
fi

if ! command -v jq >/dev/null 2>&1; then
    block "jq is not installed, so the guard cannot read the tool call. Blocking."
fi

if [ "$MODE" != "research" ] && [ "$MODE" != "edit" ]; then
    block "unknown guard mode '$MODE'. Blocking."
fi

INPUT="$(cat)"
TOOL_NAME="$(echo "$INPUT" | jq -r '.tool_name // empty')"

# Shell access is never allowed in a design session.
if [ "$TOOL_NAME" = "Bash" ]; then
    block "shell commands are not allowed during the DESIGN phase."
fi

# Every other tool this hook is attached to writes a file. Find the path.
FILE_PATH="$(echo "$INPUT" | jq -r '.tool_input.file_path // .tool_input.notebook_path // empty')"

if [ -z "$FILE_PATH" ]; then
    block "could not find the target file of $TOOL_NAME. Blocking."
fi

# Refuse any path that tries to climb out with "..".
case "$FILE_PATH" in
    *..*) block "paths containing '..' are not allowed: $FILE_PATH" ;;
esac

# Turn an absolute path into a path relative to the project folder.
case "$FILE_PATH" in
    "$PROJECT_DIR"/*) RELATIVE_PATH="${FILE_PATH#"$PROJECT_DIR"/}" ;;
    /*) block "$FILE_PATH is outside the project folder." ;;
    *) RELATIVE_PATH="$FILE_PATH" ;;
esac

# Logs required by CLAUDE.md are writable in both profiles.
if [ "$RELATIVE_PATH" = "prompt.md" ] || [ "$RELATIVE_PATH" = "changelog.md" ]; then
    exit 0
fi

# Design documents: only in the edit profile, only design/<name>.md (no subfolders).
if [ "$MODE" = "edit" ]; then
    case "$RELATIVE_PATH" in
        design/*/*) ;;
        design/*.md) exit 0 ;;
    esac
fi

if [ "$MODE" = "research" ]; then
    block "$RELATIVE_PATH is not writable in the research (read-only) profile. Only prompt.md and changelog.md can be written. Ask the owner to relaunch with the design-edit profile if design documents need changing."
fi

block "$RELATIVE_PATH is not a design document. In the DESIGN phase only design/*.md, prompt.md and changelog.md can be written. project.md, CLAUDE.md, structure.md, .claude/ and all application code are blocked."
