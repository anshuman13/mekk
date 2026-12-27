#!/bin/sh
# Builds the starter (the menu bar app that runs the server), puts it in /Applications and starts it with launchd.
set -e
cd "$(dirname "$0")/.."
# Moves the state folder first, since this script writes to it.
bun shared/node/mekkHome.ts
. scripts/barJob.sh

LABEL=no.pradhan.agentview.bar
AGENT="$HOME/Library/LaunchAgents/$LABEL.plist"
JOB="gui/$(id -u)/$LABEL"
mkdir -p "$(dirname "$AGENT")" "$HOME/.mekk/logs"

# The desktop app: an older (Tauri) build in /Applications is replaced by the GPUI app once, under the same bundle id.
DESKTOP=/Applications/Mekk.app
[ -d "$DESKTOP" ] || DESKTOP=/Applications/AgentView.app
if [ -d "$DESKTOP" ] && [ "$(/usr/libexec/PlistBuddy -c 'Print :AgentViewUI' "$DESKTOP/Contents/Info.plist" 2>/dev/null)" != gpui ]; then
  echo "Building the GPUI desktop app into /Applications/Mekk.app (a few minutes)."
  sh desktop/install.sh
  git rev-parse HEAD > "$HOME/.mekk/app-built.sha"
  pkill -f "$DESKTOP/Contents/MacOS/" 2>/dev/null && sleep 2
  open /Applications/Mekk.app
fi

# Inside the desktop app, or by itself on a Mac that has only the server.
ALONE=/Applications/MekkServer.app
APP=$ALONE
[ ! -d /Applications/Mekk.app ] || APP=/Applications/Mekk.app/Contents/Helpers/MekkServer.app
BIN=$APP/Contents/MacOS/MekkServer

SWIFT="app/menubar/AgentViewBar.swift app/menubar/Health.swift app/menubar/Notice.swift app/menubar/Open.swift app/menubar/Quit.swift"
# A Mac that gets the certificate later signs the starter again, so that macOS keeps its permissions from then on.
SIGNER=$(desktop/env.sh sh -c 'echo "${APPLE_SIGNING_IDENTITY:--}"')
STAMP=$({ cat $SWIFT desktop/icon.icns; echo "$PWD $SIGNER 1"; } | shasum | cut -d' ' -f1)
if [ ! -x "$BIN" ] || [ "$(/usr/libexec/PlistBuddy -c 'Print :MekkStamp' "$APP/Contents/Info.plist" 2>/dev/null)" != "$STAMP" ]; then
  MADE=$(mktemp -d)
  trap 'rm -rf "$MADE"' EXIT
  NEW=$MADE/MekkServer.app
  mkdir -p "$NEW/Contents/MacOS" "$NEW/Contents/Resources"
  cat > "$NEW/Contents/Info.plist" <<INFO
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>$LABEL</string>
  <key>CFBundleName</key><string>MekkServer</string>
  <key>CFBundleDisplayName</key><string>MekkServer</string>
  <key>CFBundleExecutable</key><string>MekkServer</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>MekkRepo</key><string>$PWD</string>
  <key>MekkStamp</key><string>$STAMP</string>
</dict>
</plist>
INFO
  cp desktop/icon.icns "$NEW/Contents/Resources/"
  swiftc -O $SWIFT -o "$NEW/Contents/MacOS/MekkServer"
  scripts/placeApp.sh starter "$NEW" "$APP"
fi

# The starters from before: in dist/, and the one by itself once the desktop app holds it.
OLD=dist/bar.noindex
RUNNING=$(pgrep -f "$PWD/dist/(bar\.noindex/)?[A-Za-z]+\.app/Contents/MacOS/|/MekkServer\.app/Contents/MacOS/MekkServer" || true)
STATE=$(bar_job_state "$JOB" "$BIN" "$AGENT" "$PWD")
STARTED="$HOME/.mekk/bar-started.sha"
tidy() {
  rm -rf "$OLD" dist/.bar-stamp
  [ "$APP" = "$ALONE" ] || rm -rf "$ALONE"
}
if [ "$STATE" != loaded ]; then
  [ "$STATE" = missing ] || echo "The launchd job is out of date: loading it again."
  BEFORE="$AGENT.before"
  rm -f "$BEFORE"
  [ ! -f "$AGENT" ] || cp "$AGENT" "$BEFORE"
  # launchd starts Mekk at login and again after a crash or a kill. Quit in the menu exits with 0, so Mekk stays closed
  # until the desktop app is opened or the next login.
  cat > "$AGENT" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$LABEL</string>
  <key>Program</key><string>$BIN</string>
  <key>WorkingDirectory</key><string>$PWD</string>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
  <key>ThrottleInterval</key><integer>30</integer>
  <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
PLIST
  # In a session of its own: this terminal can be one the old copy serves, which closes when that copy stops.
  perl -MPOSIX -e 'setsid(); exec @ARGV' sh -c '. scripts/barJob.sh; bar_job_move "$@"' sh "$JOB" "$AGENT" "$BEFORE" "$OLD" $RUNNING \
    >"$HOME/.mekk/logs/start.log" 2>&1 &
  wait $! || { cat "$HOME/.mekk/logs/start.log"; exit 1; }
  echo "$STAMP" > "$STARTED"
  tidy
elif [ "$(cat "$STARTED" 2>/dev/null)" = "$STAMP" ] && [ -n "$RUNNING" ] && launchctl print "$JOB" | grep -q "pid = $RUNNING$"; then
  tidy
  echo "Mekk is running. Use the menu bar icon to restart the server."
  exit 0
else
  # After a rebuild, or when the running copy was opened outside launchd (Quit & Reopen in System Settings does that).
  [ -z "$RUNNING" ] || { kill $RUNNING; sleep 2; }
  echo "$STAMP" > "$STARTED"
  launchctl kickstart "$JOB"
fi
echo "Mekk is starting on http://localhost:7777 (logs in ~/.mekk/logs)"
