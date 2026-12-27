# Sourced by scripts/start.sh, and by scripts/barJob.test.ts with a fake launchctl on PATH.
# bar_job_state JOB PROGRAM PLIST REPO prints missing (not loaded), loaded (runs PROGRAM for REPO) or stale (runs another
# binary or another clone, or its PLIST starts Mekk again after Quit).
bar_job_state() {
  out=$(launchctl print "$1" 2>/dev/null) || { echo missing; return; }
  loaded=$(printf '%s\n' "$out" | sed -n 's/^[[:space:]]*program = //p' | head -n 1)
  if [ "$loaded" = "$2" ] && grep -q SuccessfulExit "$3" 2>/dev/null && grep -qF "<string>$4</string>" "$3"; then
    echo loaded
  else
    echo stale
  fi
}

# bar_job_load JOB PLIST [PID...] stops the loaded job and the copies PID and loads PLIST. launchd refuses to load a job
# whose old copy is still stopping, which takes up to 10 seconds, so both steps wait.
bar_job_load() {
  job=$1 plist=$2
  shift 2
  launchctl bootout "$job" 2>/dev/null || true
  [ $# = 0 ] || kill "$@" 2>/dev/null || true
  tries=0
  while launchctl print "$job" >/dev/null 2>&1 && [ $tries -lt 30 ]; do sleep 1; tries=$((tries + 1)); done
  tries=0
  until launchctl bootstrap "${job%/*}" "$plist"; do
    tries=$((tries + 1))
    [ $tries -lt 10 ] || return 1
    sleep 1
  done
}

# Whether the server on the port was started by the copy that JOB runs. One the old copy left behind answers too.
bar_owns_server() {
  bar=$(launchctl print "$1" 2>/dev/null | sed -n 's/^[[:space:]]*pid = //p' | head -n 1)
  pid=$(lsof -ti tcp:7777 -sTCP:LISTEN 2>/dev/null | head -n 1)
  while [ -n "$bar" ] && [ "${pid:-0}" -gt 1 ]; do
    [ "$pid" != "$bar" ] || return 0
    pid=$(ps -o ppid= -p "$pid" | tr -d ' ')
  done
  return 1
}

# bar_answers JOB waits up to five minutes for the server, as its start can install packages first.
bar_answers() {
  tries=0
  until bar_owns_server "$1" && curl -fs -m 2 http://127.0.0.1:7777/api/health >/dev/null 2>&1; do
    tries=$((tries + 1))
    [ $tries -lt 150 ] || return 1
    sleep 2
  done
}

# bar_job_move JOB PLIST BEFORE OLD [PID...] loads PLIST and deletes the starter OLD once the server answers. When it does
# not, the job from the copy BEFORE of the last PLIST runs again, so a Mac nobody sits at keeps its server.
bar_job_move() {
  job=$1 plist=$2 before=$3 old=$4
  shift 4
  if bar_job_load "$job" "$plist" "$@" && bar_answers "$job"; then
    rm -rf "$old" "$before"
    return 0
  fi
  [ -f "$before" ] || return 1
  echo "The server did not answer from its new place, so the starter from before runs again."
  mv "$before" "$plist"
  bar_job_load "$job" "$plist"
  return 1
}
