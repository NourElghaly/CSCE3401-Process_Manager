#!/bin/bash
# session-context.sh
#
# UserPromptSubmit hook used by the design-session profiles. Whatever it prints
# is added to the agent's context before it answers each prompt. It gives the
# agent:
#   - the current local time (needed for prompt.md / changelog.md entries,
#     because design agents have no shell to run `date`)
#   - which profile this session runs under
#   - the current phase line from design/STATUS.md

PROFILE="$1"
PROJECT_DIR="${CLAUDE_PROJECT_DIR}"

echo "[session context] Current local time: $(date '+%Y-%m-%d %H:%M %Z')"
echo "[session context] Session profile: design-$PROFILE"

if [ "$PROFILE" = "research" ]; then
    echo "[session context] This is the strict read-only profile: only prompt.md and changelog.md are writable."
else
    echo "[session context] This is the design-edit profile: design/*.md, prompt.md and changelog.md are writable."
fi

STATUS_FILE="$PROJECT_DIR/design/STATUS.md"
if [ -f "$STATUS_FILE" ]; then
    PHASE_LINE="$(grep -m 1 '^\*\*Current phase:\*\*' "$STATUS_FILE")"
    echo "[session context] From design/STATUS.md: $PHASE_LINE"
fi

exit 0
