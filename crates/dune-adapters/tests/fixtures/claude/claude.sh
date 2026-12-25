#!/bin/sh
# A stand-in for the Claude Code CLI in stream-json mode. It records its argv (one per line) and
# every stdin line next to itself, and replays the fixtures copied there:
#   prompt-<n>.jsonl  after the n-th plain user message;
#   steer.jsonl       after a `priority:"next"` user message, with @UUID@ replaced by its uuid;
#   interrupt.jsonl   after an `interrupt` control request;
#   answered.jsonl    after a `control_response` (a permission answer).
dir=$(dirname "$0")
printf '%s\n' "$@" >"$dir/argv.tmp"
mv "$dir/argv.tmp" "$dir/argv"
: >"$dir/stdin"
turn=0

replay() {
  if [ -f "$dir/$1" ]; then
    cat "$dir/$1"
  fi
}

while IFS= read -r line; do
  printf '%s\n' "$line" >>"$dir/stdin"
  case "$line" in
    *'"subtype":"interrupt"'*) replay interrupt.jsonl ;;
    *'"type":"control_request"'*) ;;
    *'"type":"control_response"'*) replay answered.jsonl ;;
    *'"priority":"next"'*)
      uuid=$(printf '%s\n' "$line" | sed -n 's/.*"uuid":"\([^"]*\)".*/\1/p')
      sed "s/@UUID@/$uuid/g" "$dir/steer.jsonl"
      ;;
    *'"type":"user"'*)
      turn=$((turn + 1))
      replay "prompt-$turn.jsonl"
      ;;
  esac
done
