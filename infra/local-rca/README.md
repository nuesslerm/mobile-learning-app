# RCA on an Apple Silicon Mac

This Terraform root starts RCA, OpenCode, and speech-to-text in the OrbStack Docker engine. It also starts T3 and Orca when their local device bearers are configured. RCA, T3, and Orca listen on IPv4 loopback. OpenCode and speech-to-text are reachable inside the Docker network. RCA and OpenCode share a local workspace volume. T3 and Orca have their own pairing state volumes.

## Start the services

From the repository root, use Terraform 1.15.8 or later and start OrbStack. Generate the local credentials once. Keep the input file and Terraform state private.

```sh
umask 077
export DOCKER_CONTEXT=orbstack
export TF_VAR_docker_socket="$(docker context inspect --format '{{.Endpoints.docker.Host}}')"
test -f infra/local-rca/local.auto.tfvars.json || python3 -c \
  'import json, secrets; print(json.dumps({key: secrets.token_hex(32) for key in ("rca_secret", "opencode_password")}))' \
  > infra/local-rca/local.auto.tfvars.json
terraform -chdir=infra/local-rca init -input=false -lockfile=readonly
terraform -chdir=infra/local-rca apply
curl -fsS http://127.0.0.1:28787/health
```

Use `image_tags` in the input file to pin any service to a published ARM64 tag. A second copy needs a different `name` and unused loopback `ports`. If a health request reaches an existing process on the Mac, choose another port.

## Attach a workspace

Build `rca-exec` from `clis/Cargo.toml` or use the Mac binary from the existing CLI release. Point it at a directory on the Mac. The workspace's model CLI and login stay on the Mac.

```sh
CHAT_AGENT_API_SECRET="$(jq -er .rca_secret infra/local-rca/local.auto.tfvars.json)" \
  rca-exec serve --rca-url http://127.0.0.1:28787 \
  --workspace mac --root /absolute/path/to/project --reconnect
```

An `attached` event confirms the workspace is available to RCA. For the phone adapters, mint one bearer per adapter against the local endpoint with `wf rca bearers mint --label <name>`. Set `RCA_HOST=127.0.0.1`, `RCA_PORT=28787`, `WF_TAILNET_SOCKS=`, and `CHAT_AGENT_API_SECRET` to the local secret for the mint command. Save each returned token privately as `device_bearers.t3` or `device_bearers.orca` in the local input file and apply again. Set the Terraform `workspace` variable if the T3 executor uses a workspace ID other than `mac`. The adapter ports remain on the Mac's loopback interface.

## Deploy a local image

Load an ARM64 image into OrbStack with `DOCKER_CONTEXT=orbstack wf ship build t3-serve --tag mac-dev --load`, or select an image already in OrbStack. Set `local_images.rca` (or the matching service key) to its local image name and tag. Run `terraform plan` and then `terraform apply` with that input. Terraform looks up an override during planning, so a missing image fails before replacing a running service.

Stop the local containers to pause the stack while keeping volumes. Terraform destroy also deletes this stack's local state volumes.
