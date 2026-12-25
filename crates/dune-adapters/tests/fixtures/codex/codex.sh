#!/bin/sh
# A stand-in for `codex app-server`. It records its argv (one per line) and every line the
# adapter writes to it next to itself, and answers from the fixtures copied there, with @ID@
# replaced by the id of the request answered:
#   initialize.jsonl, thread-start.jsonl, thread-resume.jsonl, model-list.jsonl;
#   turn-start-<n>.jsonl  for the n-th turn/start;
#   turn-steer.jsonl, turn-interrupt.jsonl;
#   answered.jsonl        after a response to its own request (an approval answer).
# A fixture line `EXIT` ends the fake there with status 3. Its pid goes to `pid`.
dir=$(dirname "$0")
printf '%s\n' "$@" >"$dir/argv.tmp"
mv "$dir/argv.tmp" "$dir/argv"
: >"$dir/requests"
echo $$ >"$dir/pid"
turn=0

answer() {
  id=$(printf '%s\n' "$1" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  if [ -f "$dir/$2" ]; then
    sed -e '/^EXIT$/,$d' -e "s/@ID@/$id/g" "$dir/$2"
    if grep -qx EXIT "$dir/$2" 2>/dev/null; then
      exit 3
    fi
  fi
}

while IFS= read -r line; do
  printf '%s\n' "$line" >>"$dir/requests"
  case "$line" in
    *'"method":"initialize"'*) answer "$line" initialize.jsonl ;;
    *'"method":"thread/start"'*) answer "$line" thread-start.jsonl ;;
    *'"method":"thread/resume"'*) answer "$line" thread-resume.jsonl ;;
    *'"method":"model/list"'*) answer "$line" model-list.jsonl ;;
    *'"method":"turn/start"'*)
      turn=$((turn + 1))
      answer "$line" "turn-start-$turn.jsonl"
      ;;
    *'"method":"turn/steer"'*) answer "$line" turn-steer.jsonl ;;
    *'"method":"turn/interrupt"'*) answer "$line" turn-interrupt.jsonl ;;
    *'"method":'*) ;;
    *) answer "$line" answered.jsonl ;;
  esac
done
