# shellcheck shell=bash
# Waiting for an event, never for a guessed duration (issue 128). Source this file; it needs nothing else.
#   waits_until <what> --within <d> [--every <d>] -- <probe...>      the probe is run until it exits 0
#   waits_retry <what> --attempts <n> --first <d> [--longest <d>] -- <operation...>
#   waits_status <what> --within <d> -- <command...>      the command's exit code; killed at the deadline (exit 124)
#   waits_output <what> --within <d> -- <command...>      the same; the command keeps the caller's stdin (`< /dev/null` closes it, a pipe feeds it) and its streams are captured with $(...)
# <d> is 500ms, 30s or 2m. A miss names what never happened; the command's own output passes through.
# The sleeps in here are the only ones `wf check --waits` allows: a probe is a process, so it runs at most once per --every.

# <d> as milliseconds on stdout; exit 1 for anything but 500ms, 30s, 2m, 1h or a bare number of seconds
waits_ms() {
  case "$1" in
    '' | *[!0-9a-z]* | [a-z]*) return 1 ;;
    *ms) printf '%s' "${1%ms}" ;;
    *m) printf '%s' $((${1%m} * 60000)) ;;
    *h) printf '%s' $((${1%h} * 3600000)) ;;
    *s) printf '%s' $((${1%s} * 1000)) ;;
    *[!0-9]*) return 1 ;;
    *) printf '%s' $(($1 * 1000)) ;;
  esac
}

waits_pause() {
  local ms=$1
  sleep "$((ms / 1000)).$(printf '%03d' $((ms % 1000)))"
}

# the options before `--` land in WAITS_OPTS, the command after it in WAITS_COMMAND
waits_split() {
  WAITS_OPTS=()
  while [ $# -gt 0 ] && [ "$1" != -- ]; do WAITS_OPTS+=("$1"); shift; done
  [ "${1:-}" = -- ] || { echo "waits: the command to run follows \`--\`" >&2; return 2; }
  shift
  [ $# -gt 0 ] || { echo "waits: the command to run follows \`--\`" >&2; return 2; }
  WAITS_COMMAND=("$@")
}

waits_option() {
  local name=$1 i
  shift
  for ((i = 0; i < ${#WAITS_OPTS[@]}; i++)); do
    if [ "${WAITS_OPTS[$i]}" = "--$name" ]; then printf '%s' "${WAITS_OPTS[$((i + 1))]:-}"; return 0; fi
  done
  return 1
}

waits_until() {
  local what=$1 within every started slept=0 elapsed
  shift
  waits_split "$@" || return 2
  within=$(waits_option within) && within=$(waits_ms "$within") || { echo "waits: --within takes 500ms, 30s or 2m" >&2; return 2; }
  every=$(waits_option every || echo 1s) && every=$(waits_ms "$every") || { echo "waits: --every takes 500ms, 30s or 2m" >&2; return 2; }
  started=$SECONDS
  while :; do
    if "${WAITS_COMMAND[@]}"; then return 0; fi
    elapsed=$(((SECONDS - started) * 1000))
    [ "$slept" -gt "$elapsed" ] && elapsed=$slept
    if [ "$elapsed" -ge "$within" ]; then
      echo "waits: $what did not happen within $within ms" >&2
      return 1
    fi
    [ "$every" -gt $((within - elapsed)) ] && every=$((within - elapsed))
    waits_pause "$every"
    slept=$((slept + every))
  done
}

waits_retry() {
  local what=$1 attempts first longest pause tried=0 code=0
  shift
  waits_split "$@" || return 2
  attempts=$(waits_option attempts) || attempts=""
  first=$(waits_option first) && first=$(waits_ms "$first") || { echo "waits: --attempts takes a count, --first and --longest 500ms, 30s or 2m" >&2; return 2; }
  longest=$(waits_option longest || true)
  if [ -n "$longest" ]; then longest=$(waits_ms "$longest") || { echo "waits: --longest takes 500ms, 30s or 2m" >&2; return 2; }; else longest=$first; fi
  case "$attempts" in '' | *[!0-9]*) echo "waits: --attempts takes a count" >&2; return 2 ;; esac
  pause=$first
  while :; do
    tried=$((tried + 1))
    if "${WAITS_COMMAND[@]}"; then return 0; else code=$?; fi
    if [ "$tried" -ge "$attempts" ]; then
      echo "waits: $what failed $tried times, last: $code" >&2
      return "$code"
    fi
    waits_pause "$pause"
    pause=$((pause * 2))
    [ "$pause" -gt "$longest" ] && pause=$longest
  done
}

waits_status() {
  local what=$1 within slept=0 pid
  shift
  waits_split "$@" || return 2
  within=$(waits_option within) && within=$(waits_ms "$within") || { echo "waits: --within takes 500ms, 30s or 2m" >&2; return 2; }
  "${WAITS_COMMAND[@]}" <&0 &
  pid=$!
  while kill -0 "$pid" 2> /dev/null; do
    if [ "$slept" -ge "$within" ]; then
      kill -9 "$pid" 2> /dev/null
      wait "$pid" 2> /dev/null
      echo "waits: $what did not happen within $within ms" >&2
      return 124
    fi
    waits_pause 10
    slept=$((slept + 10))
  done
  wait "$pid"
}

waits_output() {
  waits_status "$@"
}
