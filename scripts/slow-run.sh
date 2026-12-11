#!/usr/bin/env bash
# Launches the iOS Simulator build against one scenario of scripts/slow-server.mjs, records the
# screen and prints what the page area showed (scripts/frame-timeline.mjs). See
# docs/wiki/slow-network-testing.md.
#
#   scripts/slow-run.sh <name> <path-or-url> [seconds]
#   scripts/slow-run.sh ttfb4 "/ttfb?ms=4000" 15
#   scripts/slow-run.sh dns http://nonexistent.invalid/ 20
#
# Environment: SIM (simulator id or "booted", default booted), PORT (default 8765),
# OUT (recordings, default /tmp/openmedia-slow), BUNDLE (default surf.openmedia).
# The app must be installed, launched once (so its data folder exists) and the server running.
# It rewrites the app's library.json (start page, onboarding, preloading): use a Simulator and an
# install made for testing. The original file is put back when the script ends, and the only copy
# is a private temporary file that is deleted then.

set -euo pipefail

NAME=${1:?usage: slow-run.sh <name> <path-or-url> [seconds]}
TARGET=${2:?usage: slow-run.sh <name> <path-or-url> [seconds]}
SECONDS_TO_RECORD=${3:-15}
SIM=${SIM:-booted}
PORT=${PORT:-8765}
OUT=${OUT:-/tmp/openmedia-slow}
BUNDLE=${BUNDLE:-surf.openmedia}
HERE=$(cd "$(dirname "$0")" && pwd)

case "$TARGET" in
  http*) URL=$TARGET ;;
  *) URL=http://127.0.0.1:$PORT$TARGET ;;
esac

mkdir -p "$OUT"
xcrun simctl terminate "$SIM" "$BUNDLE" >/dev/null 2>&1 || true
DATA=$(xcrun simctl get_app_container "$SIM" "$BUNDLE" data)
LIBRARY="$DATA/Library/Application Support/$BUNDLE/library.json"
BACKUP=$(mktemp)
if ! cp "$LIBRARY" "$BACKUP"; then
  rm -f "$BACKUP"
  echo "cannot back up $LIBRARY; nothing was changed" >&2
  exit 1
fi
# The app keeps its library in memory and writes it back: stop it before the file is restored.
restore() {
  xcrun simctl terminate "$SIM" "$BUNDLE" >/dev/null 2>&1 || true
  cp "$BACKUP" "$LIBRARY"
  rm -f "$BACKUP"
}
trap restore EXIT
# Open the scenario at launch, skip onboarding and keep favorites from preloading behind the page.
jq --arg url "$URL" '.lastUrl=$url | .lastBack=[] | .onboarded=true | .preloadFavorites=false' "$BACKUP" >"$LIBRARY"

VIDEO=$OUT/$NAME.mov
rm -f "$VIDEO"
xcrun simctl io "$SIM" recordVideo --codec h264 --force "$VIDEO" >/dev/null 2>&1 &
RECORDER=$!
sleep 1.5
xcrun simctl launch "$SIM" "$BUNDLE" >/dev/null
sleep "$SECONDS_TO_RECORD"
kill -INT "$RECORDER"
wait "$RECORDER" 2>/dev/null || true

echo "--- $NAME $URL"
node "$HERE/frame-timeline.mjs" "$VIDEO" || true
