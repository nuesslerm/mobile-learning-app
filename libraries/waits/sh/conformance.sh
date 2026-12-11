#!/usr/bin/env bash
# Runs libraries/waits/cases.json against wait.sh. Prints one line per case; exits 1 when any case fails.
set -u
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=wait.sh
source "$here/wait.sh"
cases="$here/../cases.json"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# scripted <script-file> <calls-file>: counts the call, exits with the scripted code (the last repeating)
scripted() {
  local calls
  calls=$(($(cat "$2") + 1))
  echo "$calls" > "$2"
  local code
  code=$(awk -v n="$calls" 'NR == n { print; found = 1 } END { if (!found) exit 1 }' "$1") || code=$(tail -n 1 "$1")
  return "$code"
}

failed=0
total=$(jq length "$cases")
for ((i = 0; i < total; i++)); do
  case_json=$(jq -c ".[$i]" "$cases")
  field() { jq -r "$1" <<< "$case_json"; }
  name=$(field .name)
  echo 0 > "$work/calls"
  field '.script[]' > "$work/script"
  what=$(field .what)
  if [ "$(field .op)" = until ]; then
    waits_until "$what" --within "$(field .withinMs)ms" --every "$(field .everyMs)ms" -- scripted "$work/script" "$work/calls" 2> "$work/stderr"
  else
    waits_retry "$what" --attempts "$(field .attempts)" --first "$(field .firstMs)ms" --longest "$(field .longestMs)ms" -- scripted "$work/script" "$work/calls" 2> "$work/stderr"
  fi
  code=$?
  ok=false; [ "$code" -eq 0 ] && ok=true
  problems=""
  [ "$ok" = "$(field .expect.ok)" ] || problems="$problems ok=$ok"
  want=$(field '.expect.calls // empty'); [ -z "$want" ] || [ "$(cat "$work/calls")" = "$want" ] || problems="$problems calls=$(cat "$work/calls")"
  want=$(field '.expect.last // empty'); [ -z "$want" ] || [ "$code" = "$want" ] || problems="$problems last=$code"
  want=$(field '.expect.message // empty'); [ -z "$want" ] || [ "$(cat "$work/stderr")" = "waits: $want" ] || problems="$problems message=$(cat "$work/stderr")"
  if [ -n "$problems" ]; then echo "FAIL $name:$problems"; failed=1; else echo "ok   $name"; fi
done
exit "$failed"
