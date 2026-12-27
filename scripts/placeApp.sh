#!/bin/sh
# Puts Mekk's bundles in place, one caller at a time, since an app update and the start script can run together.
#   placeApp.sh app NEW DEST        installs the window app and keeps the starter that is inside the installed one
#   placeApp.sh starter NEW DEST    installs the starter, also inside a window app that is already there
# The new bundle is made beside the old one and then moved, so a failed step leaves the old one in place.
set -e
if [ "$1" != locked ]; then
  mkdir -p "$HOME/.mekk"
  command -v lockf >/dev/null || exec "$0" locked "$@"
  exec lockf -k "$HOME/.mekk/place-app.lock" "$0" locked "$@"
fi
kind=$2 new=$3 dest=$4
env="$(dirname "$0")/../desktop/env.sh"
sign() { "$env" sh -c 'codesign --force --sign "${APPLE_SIGNING_IDENTITY:--}" --identifier "$1" "$0"' "$1" "$2"; }
swap() {
  codesign --verify --strict "$1"
  rm -rf "$2"
  mv "$1" "$2"
}
INSIDE=Contents/Helpers/MekkServer.app
rm -rf "$dest.new"
case $kind in
  app)
    cp -R "$new" "$dest.new"
    if [ -d "$dest/$INSIDE" ]; then
      mkdir -p "$dest.new/Contents/Helpers"
      cp -R "$dest/$INSIDE" "$dest.new/$INSIDE"
    fi
    sign "$dest.new" no.pradhan.agentview
    swap "$dest.new" "$dest"
    ;;
  starter)
    sign "$new" no.pradhan.agentview.bar
    case $dest in
      */"$INSIDE")
        app=${dest%/"$INSIDE"}
        rm -rf "$app.new"
        cp -R "$app" "$app.new"
        rm -rf "$app.new/$INSIDE"
        mkdir -p "$app.new/Contents/Helpers"
        cp -R "$new" "$app.new/$INSIDE"
        sign "$app.new" no.pradhan.agentview
        swap "$app.new" "$app"
        ;;
      *)
        cp -R "$new" "$dest.new"
        swap "$dest.new" "$dest"
        ;;
    esac
    ;;
  *) echo "placeApp.sh: app or starter" >&2; exit 64 ;;
esac
