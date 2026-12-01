# Hosted RCA deploy target on an OrbStack Mac

The regular local stack is in [local-rca](../local-rca/README.md). This root provisions a separate Linux Docker engine for deployment tests. It publishes only a loopback SSH port by default. The SSH identity can request a release of the five RCA images by full commit SHA. SSH passes the command to the release handler, which checks the images before Terraform can replace existing containers.

## Bootstrap and verify locally

Generate a dedicated SSH key and put only its public key into an authorized keys file. Use the prefix `restrict,command="/usr/local/bin/deploy-rca-test"` on that public key line. Keep the private key outside this checkout.

Export `TF_VAR_docker_socket` from `docker context inspect orbstack` and `TF_VAR_authorized_keys_path` as the absolute path to the authorized keys file. Run `terraform init -lockfile=readonly` and `terraform apply` from this directory. Read the host public key from `/var/lib/rca-ssh/ssh_host_ed25519_key.pub` in the `mla-local-rca-deploy` container and pin it in your client known-hosts file.

Connect to `root@127.0.0.1` on port 22284 and request `deploy <full-commit-sha>`. Use a commit published by the RCA ARM64 release job. The only successful final line records the commit, tag and healthy services.

## Enable the hosted path

Apply the deployment grant in the tailnet policy and join this target with a key limited to `tag:rca-mac-test`. Store the key outside the repo and point `TF_VAR_tailnet_auth_key_path` to it before applying this root again. The target's Tailscale sidecar forwards TCP 2222 to SSH. It keeps its identity on a separate local volume.

Store the dedicated SSH private key in the CI deployment scope in Bitwarden (secret `RCA_MAC_TEST_SSH_KEY` in the `ci-deploy` project). Register its secret ID and set it as the `RCA_MAC_TEST_SSH_KEY_ID` repository variable. Set `RCA_MAC_TEST_SSH_HOST` to the target's private DNS name and `RCA_MAC_TEST_SSH_HOST_KEY` to the pinned host public key, with the type and key separated by a space.

Push a commit to `dev` with `[deploy:rca-test] [images:azure-rca] [services:remote-chat-agent,t3-serve,orca-serve]` in the commit message. After the ARM64 images and integration checks succeed, the hosted pipeline deploys that commit to both configured test targets.

The deploy runs without `agent-shell` or `vm-ops-api`: both are removed (issue 114), and `wf ship` only builds, promotes and publishes.

The app's coding-agent runs list reads `GET /runs/list` and `GET /runs/detail/<id>` on the deployed RCA service (issue 115); a deploy of this commit makes them answer on both targets.
