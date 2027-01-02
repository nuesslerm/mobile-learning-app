#!/usr/bin/env bash
set -euo pipefail

mode=${1:-}
sudo=()
[ "$(id -u)" = 0 ] || sudo=(sudo)
debs="$HOME/playwright-debs"

case "$mode" in
  restore)
    shopt -s nullglob
    packages=("$debs"/*.deb)
    if ((${#packages[@]} == 0)); then
      echo "playwright: exact cache hit has no Debian archives" >&2
      exit 1
    fi
    mkdir -p "$debs/partial"
    # APT can select a repository copy of a local package. Point its archive lookup at the restored directory.
    timeout -k 10 150 "${sudo[@]}" apt-get -o "Dir::Cache::Archives=$debs" -y \
      --no-install-recommends --no-remove --no-download install "${packages[@]}"
    ;;
  seed)
    mkdir -p "$debs/partial"
    apt_config=/etc/apt/apt.conf.d/81ci-debs
    trap '"${sudo[@]}" rm -f "$apt_config"' EXIT
    printf 'Dir::Cache::Archives "%s";\nAPT::Keep-Downloaded-Packages "true";\n' "$debs" | "${sudo[@]}" tee "$apt_config" >/dev/null
    timeout -k 10 150 pnpm --filter @lib/browser-client exec playwright install --with-deps chromium
    ;;
  check)
    # Launch uses the installed executable and fails if it or its shared libraries are missing.
    timeout -k 10 30 pnpm --filter @lib/browser-client exec node --input-type=module -e '
      import { chromium } from "playwright";
      const browser = await chromium.launch({ headless: true });
      await browser.close();
    '
    ;;
  *)
    echo "usage: $0 restore|seed|check" >&2
    exit 2
    ;;
esac
printf '{"event":"ci.playwright.install","mode":"%s","status":"ready"}\n' "$mode"
