#!/bin/sh
# A stand-in for the Claude Code CLI in stream-json mode. It records its argv (one per line) and
# every stdin line next to itself, and replays the fixtures copied there:
#   prompt-<n>.jsonl  after the n-th plain user message;
#   steer.jsonl       after a `priority:"next"` user message;
#   interrupt.jsonl   after an `interrupt` control request;
#   answered.jsonl    after a `control_response` (a permission answer).
# In the user-message replays, @UUID@ becomes the message's uuid (`--replay-user-messages` echoes
# each user message with it when the CLI takes it in).
dir=$(dirname "$0")
printf '%s\n' "$@" >"$dir/argv.tmp"
mv "$dir/argv.tmp" "$dir/argv"
printf '%s\n' "$MCP_TOOL_TIMEOUT" >"$dir/mcp_tool_timeout"
# The MCP config file is only alive while the adapter is, so keep a copy of what it held.
prev=
for arg in "$@"; do
  if [ "$prev" = "--mcp-config" ]; then
    cp "$arg" "$dir/mcp-config.json"
    stat -c %a "$arg" >"$dir/mcp-config.mode"
  fi
  prev=$arg
done
: >"$dir/stdin"
turn=0

replay() {
  if [ -f "$dir/$1" ]; then
    cat "$dir/$1"
  fi
}

# Replays $2 with @UUID@ replaced by the uuid of the user line $1.
echo_user() {
  uuid=$(printf '%s\n' "$1" | sed -n 's/.*"uuid":"\([^"]*\)".*/\1/p')
  if [ -f "$dir/$2" ]; then
    sed "s/@UUID@/$uuid/g" "$dir/$2"
  fi
}

# The init message comes before the first stdin read, as with the real CLI at startup.
replay init.jsonl

while IFS= read -r line; do
  printf '%s\n' "$line" >>"$dir/stdin"
  case "$line" in
    *'"subtype":"interrupt"'*) replay interrupt.jsonl ;;
    *'"type":"control_request"'*) ;;
    *'"type":"control_response"'*) replay answered.jsonl ;;
    *'"priority":"next"'*) echo_user "$line" steer.jsonl ;;
    *'"type":"user"'*)
      turn=$((turn + 1))
      echo_user "$line" "prompt-$turn.jsonl"
      ;;
  esac
done
