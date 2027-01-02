#!/bin/sh
set -eu

if [ "${1:-}" = --install ]; then
    version=v0.20.1
    case "$(uname -m)" in
        aarch64) checksum=505324daad5fcbb1a3cab5d57d26ef42baf4d10b236df7de93a008196f1f2230 ;;
        x86_64) checksum=c9f6c5a3ae84d9da0956b28c357a365827bda33f3383647fc0b67484c74a5ea9 ;;
        *) echo 'Unsupported sccache architecture' >&2; exit 1 ;;
    esac
    asset="sccache-$version-$(uname -m)-unknown-linux-musl"
    dir=$(mktemp -d)
    curl --fail --silent --show-error --location --retry 2 --max-time 90 \
        "https://github.com/mozilla/sccache/releases/download/$version/$asset.tar.gz" -o "$dir/sccache.tar.gz"
    printf '%s  %s\n' "$checksum" "$dir/sccache.tar.gz" | sha256sum --check --status
    tar -xf "$dir/sccache.tar.gz" -C /usr/local/bin --strip-components=1 "$asset/sccache"
    rm -rf "$dir"
    exit
fi

export RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 SCCACHE_DIR=/var/cache/compiler SCCACHE_CACHE_SIZE=2G
cargo "$@"
sccache --show-stats || true
