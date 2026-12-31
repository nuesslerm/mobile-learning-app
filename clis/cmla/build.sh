#!/bin/sh
# Builds CMLA.app into <clis/cmla>/dist (gitignored).
# Set CMLA_SIGN_ID to a codesigning identity (for example "Apple Development: ..."), which keeps TCC grants across rebuilds.
set -eu
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${CMLA_OUT:-$ROOT/dist}"
APP="$OUT/CMLA.app"
ARCH="$(uname -m)"
SIGN_ID="${CMLA_SIGN_ID:-}"

if [ "${1:-}" = "--fixture" ]; then
  mkdir -p "$OUT"
  exec xcrun --sdk macosx swiftc -DDEBUG -swift-version 5 -parse-as-library -O \
    -target "${ARCH}-apple-macosx14.0" -framework ImageIO \
    "$ROOT"/Sources/CMLA/Press.swift "$ROOT"/Sources/CMLA/IngestClient.swift \
    "$ROOT"/Sources/CMLA/Log.swift "$ROOT"/Tests/FixtureCapture.swift -o "$OUT/CMLAFixture"
fi

mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
xcrun --sdk macosx swiftc ${CMLA_DEBUG:+-DDEBUG} -swift-version 5 -O -target "${ARCH}-apple-macosx14.0" \
  -framework AppKit -framework Carbon -framework ScreenCaptureKit \
  -framework ApplicationServices -framework Security -framework ServiceManagement \
  "$ROOT"/Sources/CMLA/*.swift -o "$APP/Contents/MacOS/CMLA"
cp "$ROOT/Resources/Info.plist" "$APP/Contents/Info.plist"

if [ -n "$SIGN_ID" ]; then
  codesign --force --sign "$SIGN_ID" --identifier com.pangyo.cmla "$APP"
else
  echo "warning: CMLA_SIGN_ID is unset; signing ad-hoc (TCC grants will not survive rebuilds)" >&2
  codesign --force --sign - --identifier com.pangyo.cmla "$APP"
fi
echo "built $APP"
