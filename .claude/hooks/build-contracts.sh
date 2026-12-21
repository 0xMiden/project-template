#!/bin/bash
# Post-edit hook: builds the modified contract if a file in contracts/ was edited.
# Reads JSON input from stdin (Claude Code hook protocol).

INPUT=$(cat)
FILE_PATH=$(echo "$INPUT" | jq -r '.tool_input.file_path // .tool_input.filePath // empty')

# Only trigger for files inside this project's contracts/ directory
if [[ -z "$FILE_PATH" ]] || [[ "$FILE_PATH" != "$CLAUDE_PROJECT_DIR/contracts/"* ]]; then
  exit 0
fi

# The note depends on the component, including its storage metadata.
BUILD_OUTPUT=$(cd "$CLAUDE_PROJECT_DIR" && cargo run --release --locked --bin assemble 2>&1)
BUILD_EXIT=$?

if [[ $BUILD_EXIT -eq 0 ]]; then
  echo '{"hookSpecificOutput": {"additionalContext": "Contract build succeeded"}}'
  exit 0
else
  TAIL_OUTPUT=$(echo "$BUILD_OUTPUT" | tail -20)
  jq -n --arg ctx "Contract build FAILED. Fix compilation errors before continuing."$'\n'"$TAIL_OUTPUT" \
    '{"hookSpecificOutput": {"additionalContext": $ctx}}'
  exit 2
fi
