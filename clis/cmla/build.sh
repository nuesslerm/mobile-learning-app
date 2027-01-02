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

if [ "${1:-}" = "--paired" ]; then
  : "${CMLA_SIGN_ID:?Set the signing identity for the portable build}"
  : "${RCA_READER_ORIGIN:?Set the public Reader HTTPS origin}"
  : "${RCA_READER_PORT:?Set the local Reader listener port}"
  umask 077
fi

mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
compile() {
  xcrun --sdk macosx swiftc ${CMLA_DEBUG:+-DDEBUG} -swift-version 5 -O -target "$1-apple-macosx14.0" \
    -framework AppKit -framework Carbon -framework ScreenCaptureKit \
    -framework ApplicationServices -framework Security -framework ServiceManagement \
    "$ROOT"/Sources/CMLA/*.swift -o "$2"
}
cp "$ROOT/Resources/Info.plist" "$APP/Contents/Info.plist"
PAIRING="$APP/Contents/Resources/ReaderPairing.json"
rm -f "$PAIRING"
if [ "${1:-}" = "--paired" ]; then
  compile arm64 "$OUT/CMLA-arm64"
  compile x86_64 "$OUT/CMLA-x86_64"
  xcrun lipo -create "$OUT/CMLA-arm64" "$OUT/CMLA-x86_64" -output "$APP/Contents/MacOS/CMLA"
  python3 - "$PAIRING" <<'PYTHON'
import http.client, json, os, subprocess, sys
from urllib.parse import urlparse

origin = os.environ["RCA_READER_ORIGIN"]
url = urlparse(origin)
if url.scheme != "https" or not url.hostname or url.username or url.password or url.path or url.query or url.fragment:
    sys.exit("Expected the public HTTPS origin without a path")
password = subprocess.check_output(["wf", "secret", "get", "RCA_READER_PASSWORD"], text=True).strip()
if len(password) < 20:
    sys.exit("Reader password unavailable")
conn = http.client.HTTPConnection("127.0.0.1", int(os.environ["RCA_READER_PORT"]), timeout=10)
conn.request("POST", "/agent/v1/pair/package", json.dumps({"password":password}), {"Content-Type":"application/json"})
response = conn.getresponse()
if response.status != 201:
    sys.exit("Local RCA refused package enrollment")
package = json.load(response)
if package.get("origin") != origin or not package.get("ticket"):
    sys.exit("Local RCA returned an unexpected origin or missing credential")
with open(sys.argv[1], "x") as output:
    json.dump(package, output)
PYTHON
else
  compile "$ARCH" "$APP/Contents/MacOS/CMLA"
fi

if [ -n "$SIGN_ID" ]; then
  codesign --force --sign "$SIGN_ID" --identifier com.pangyo.cmla "$APP"
else
  echo "warning: CMLA_SIGN_ID is unset; signing ad-hoc (TCC grants will not survive rebuilds)" >&2
  codesign --force --sign - --identifier com.pangyo.cmla "$APP"
fi
echo "built $APP"

if [ "${1:-}" = "--paired" ]; then
  codesign --verify --strict "$APP"
  ditto -c -k --keepParent "$APP" "$OUT/CMLA.zip"
  echo "Private paired app: $OUT/CMLA.zip"
fi
