#!/usr/bin/env bash
set +x
set -euo pipefail
umask 077

: "${SOURCE_COMMIT:?}" "${WF_SHA256:?}" "${RCA_ENV_B64:?}"
[[ $SOURCE_COMMIT =~ ^[0-9a-f]{40}$ && $WF_SHA256 =~ ^[0-9a-f]{64}$ ]]

cloud-init status --wait
home=${RCA_DEPLOY_STATE_DIR:-/var/lib/mla-rca}
install -d -m 700 "$home"
exec 9>"$home/deploy.lock"
flock -w 30 9
incoming=$(mktemp -d "$home/release.XXXXXXXX")
trap 'rm -rf "$incoming"' EXIT

project_tag="sha-${SOURCE_COMMIT:0:8}"
source_url="https://raw.githubusercontent.com/nuesslerm/mobile-learning-app/$SOURCE_COMMIT"
wf_url=https://github.com/nuesslerm/mobile-learning-app/releases/download/azure-rca-$SOURCE_COMMIT/wf-linux-arm64.tar.gz
paths=(backend/remote-chat-agent clis/t3-serve clis/orca-serve)
projects=(mla-azure-rca mla-azure-t3 mla-azure-orca)
services=("agent opencode stt tailscale" "app tailscale" "app tailscale")

printf '%s' "$RCA_ENV_B64" | base64 --decode > "$incoming/compose.env"
unset RCA_ENV_B64
if [[ -n ${DOCKER_CONFIG_B64:-} ]]; then
    export DOCKER_CONFIG="$incoming/docker"
    mkdir "$DOCKER_CONFIG"
    printf '%s' "$DOCKER_CONFIG_B64" | base64 --decode > "$DOCKER_CONFIG/config.json"
    unset DOCKER_CONFIG_B64
fi

export IMAGE_TAG="$project_tag" AGENT_IMAGE_TAG="$project_tag" OPENCODE_IMAGE_TAG="$project_tag" STT_IMAGE_TAG="$project_tag"
for index in "${!paths[@]}"; do
    project=${projects[index]}
    curl -fsSL --retry 2 --max-time 60 "$source_url/${paths[index]}/docker-compose.prod.yml" -o "$incoming/$project.yml"
    printf 'services:\n  tailscale:\n    devices: [/dev/net/tun:/dev/net/tun]\n    environment:\n      TS_HOSTNAME: %s\n' "$project" > "$incoming/$project.override.yml"
done

compose() {
    local release=$1 project=$2
    shift 2
    docker compose --env-file "$release/compose.env" --project-name "$project" \
        -f "$release/$project.yml" -f "$release/$project.override.yml" "$@"
}

for index in "${!projects[@]}"; do
    project=${projects[index]}
    actual=$(compose "$incoming" "$project" config --services | sort | paste -sd ' ' -)
    if [[ $actual != "${services[index]}" ]]; then
        printf 'Unexpected services for %s: %s\n' "$project" "$actual" >&2
        exit 1
    fi
done
for project in "${projects[@]}"; do
    compose "$incoming" "$project" pull
done

docker volume create agent-workspace >/dev/null
docker volume create clis >/dev/null
cli_volume=$(docker volume inspect clis --format '{{.Mountpoint}}')
cli_tree="$cli_volume/$WF_SHA256"
if [[ ! -x "$cli_tree/wf" ]]; then
    curl -fsSL --retry 2 --max-time 240 "$wf_url" -o "$incoming/wf.tgz"
    digest=$(sha256sum "$incoming/wf.tgz")
    if [[ ${digest%% *} != "$WF_SHA256" ]]; then
        echo 'The ARM64 CLI archive checksum differs from the release checksum.' >&2
        exit 1
    fi
    mkdir "$incoming/wf"
    tar -xzf "$incoming/wf.tgz" -C "$incoming/wf"
    test -x "$incoming/wf/wf"
    mv "$incoming/wf" "$cli_tree"
    rm "$incoming/wf.tgz"
fi

set_clis() {
    ln -sfn "$1" "$cli_volume/.current-new"
    mv -Tf "$cli_volume/.current-new" "$cli_volume/current"
}

previous_clis=$(readlink "$cli_volume/current" || true)
set_clis "$WF_SHA256"
if [[ -n ${DOCKER_CONFIG:-} && $DOCKER_CONFIG == "$incoming/docker" ]]; then
    rm -rf "$DOCKER_CONFIG"
    unset DOCKER_CONFIG
fi
printf '\nIMAGE_TAG=%s\nAGENT_IMAGE_TAG=%s\nOPENCODE_IMAGE_TAG=%s\nSTT_IMAGE_TAG=%s\n' \
    "$project_tag" "$project_tag" "$project_tag" "$project_tag" >> "$incoming/compose.env"
unset IMAGE_TAG AGENT_IMAGE_TAG OPENCODE_IMAGE_TAG STT_IMAGE_TAG

previous=$(readlink "$home/current" || true)

rollback() {
    if [[ -n $previous ]]; then
        [[ -z $previous_clis ]] || set_clis "$previous_clis"
        for project in "${projects[@]}"; do
            compose "$previous" "$project" up --detach --wait --wait-timeout 240 --pull never || true
        done
    else
        for project in "${projects[@]}"; do
            compose "$incoming" "$project" stop || true
        done
    fi
}

prepare_bridges() {
    local dns entry bearer key bridge_file="$home/bridges.env"
    dns=$(compose "$incoming" mla-azure-rca exec -T tailscale tailscale status --json |
        jq -er '.Self.DNSName | select(test("^[a-zA-Z0-9.-]+$"))') || return 1
    for entry in T3:azure-t3 ORCA:azure-orca; do
        key="${entry%%:*}_RCA_BEARER"
        if ! grep -qE "^$key=" "$bridge_file" 2>/dev/null; then
            bearer=$(compose "$incoming" mla-azure-rca exec -T -e RCA_HOST=127.0.0.1 -e RCA_PORT=8787 \
                agent wf rca bearers mint --label "${entry#*:}" |
                jq -er '.token | select(test("^[a-zA-Z0-9._~-]+$"))') || return 1
            printf '%s=%s\n' "$key" "$bearer" >> "$bridge_file" || return 1
        fi
    done
    cat "$bridge_file" >> "$incoming/compose.env" || return 1
    printf 'T3_RCA_URL=http://%s:8787\nORCA_RCA_URL=http://%s:8787\n' \
        "${dns%.}" "${dns%.}" >> "$incoming/compose.env"
}

if ! compose "$incoming" mla-azure-rca up --detach --wait --wait-timeout 240 --pull never ||
   ! prepare_bridges ||
   ! compose "$incoming" mla-azure-t3 up --detach --wait --wait-timeout 240 --pull never ||
   ! compose "$incoming" mla-azure-orca up --detach --wait --wait-timeout 240 --pull never; then
    rollback
    exit 1
fi

ln -sfn "$incoming" "$home/.current-new"
mv -Tf "$home/.current-new" "$home/current"
trap - EXIT
if [[ $previous == "$home"/release.* && $previous != "$incoming" ]]; then
    rm -rf "$previous"
fi
printf 'RCA, OpenCode, transcription, T3 and Orca are healthy at %s\n' "$project_tag"
