# RCA on an Azure VM

This Terraform root provisions a separate Ubuntu ARM64 VM, VNet, subnet, OS disk and outbound IPv4 in Sweden Central. The NSG denies inbound connections. Cloud-init installs Docker Engine and Compose. Azure VM Run Command operates the host through the Azure management plane. The cache and OCI roots do not share this state.

The deployment uses the production Compose projects for RCA (agent, OpenCode, and speech-to-text), T3, and Orca. Each project uses its own private Tailscale node on the Azure host. The bootstrap creates the external `agent-workspace` and `clis` volumes, installs a checksum-pinned ARM64 `wf`, then mints separate device bearers for T3 and Orca. It retains the workspace, bearer, pairing, and Tailscale state on updates. The Compose health checks cover the agent, OpenCode, transcription, T3, and Orca.

## Review a plan

Use Terraform 1.15.8, Azure CLI, and an Azure subscription with the appropriate regional ARM quota. These commands produce a local plan.

```sh
cd infra/azure-rca
export TF_VAR_subscription_id="$(az account show --query id -o tsv)"
export TF_VAR_administrator_public_key="$(cat "$RCA_ADMIN_PUBLIC_KEY_PATH")"
terraform init -lockfile=readonly
terraform fmt -check
terraform validate
terraform plan -out=rca.tfplan
```

The 8 GiB default is a candidate for low-concurrency traffic. Memory and CPU consumption with all five application containers need runtime measurement. The estimated baseline and the cost of leaving the disk and IP allocated appear in the [Azure feasibility notes](../azure/README.md#rca-only-deployment).

## Build a release

Use the commit tags `[images:azure-rca] [services:remote-chat-agent,t3-serve,orca-serve]` in the commit that must publish the five ARM64 images. After CI completes, the `azure-rca-<full-commit-sha>` release contains the ARM64 `wf` archive and its SHA-256. Keep the full commit SHA and the expected checksum for deployment. The script pulls the images tagged with the commit's `sha-<short>` before it changes the running services. It checks the archive hash before installing it.

## Deploy or update an approved VM

After applying the reviewed Terraform plan, prepare a private dotenv file for the VM from the RCA app's configuration. Supply a reusable tagged tailnet key (`TS_VM_AUTH_KEY`) whose ACL lets the three nodes reach each other and your devices reach the services. Include `CHAT_AGENT_API_SECRET`, the existing RCA Telegram and model credentials, and `RCA_ASK_EXECUTOR` (the workspace of the executor that answers asks and runs opencode). Use a private Docker authentication JSON if the selected registry images require it. Store these input files outside Git with restricted permissions.

From the repository root, set `RCA_VM_ID` and `RCA_VM_LOCATION` to the VM's Azure resource ID and region, `SOURCE_COMMIT` and `WF_SHA256` to the verified release inputs, and `RCA_ENV_FILE` to the private dotenv file. Set `RCA_DOCKER_CONFIG` to a protected Docker authentication JSON file when required. Use a distinct Run Command resource name per attempt.

```sh
(
  set -eu
  umask 077
  request=$(mktemp)
  trap 'rm -f "$request"' EXIT
  jq -n --rawfile script clis/deploy/azure/release.sh \
    --rawfile dotenv "$RCA_ENV_FILE" \
    --rawfile registry "${RCA_DOCKER_CONFIG:-/dev/null}" \
    --arg location "$RCA_VM_LOCATION" --arg commit "$SOURCE_COMMIT" \
    --arg checksum "$WF_SHA256" \
    '{location:$location, properties:{
      source:{script:$script},
      timeoutInSeconds:1800,
      treatFailureAsDeploymentFailure:true,
      parameters:[{name:"SOURCE_COMMIT",value:$commit},{name:"WF_SHA256",value:$checksum}],
      protectedParameters:[
        {name:"RCA_ENV_B64",value:($dotenv|@base64)},
        {name:"DOCKER_CONFIG_B64",value:($registry|@base64)}
      ]
    }}' > "$request"
  az rest --method put \
    --url "https://management.azure.com$RCA_VM_ID/runCommands/$RCA_RUN_COMMAND?api-version=2024-07-01" \
    --body "@$request" --output none
)
```

Use `az vm run-command show --resource-group "$RCA_RESOURCE_GROUP" --vm-name "$RCA_VM_NAME" --name "$RCA_RUN_COMMAND" --expand instanceView` to check for `Succeeded` and exit code 0. Updates use the same command with new release inputs. On a failed health check, the script tries to restore the previous healthy Compose configuration and CLI link. On an unsuccessful first boot it stops the projects and keeps the volumes available for retry. A real prompt through each client is the runtime acceptance check.

The Run Command uses protected parameters for credentials and maintains a root-only copy of the active Compose environment on the VM. [Managed Run Command](https://learn.microsoft.com/azure/virtual-machines/linux/run-command-managed)

## Hosted test deployment

The Azure test VM can accept the same pinned ARM64 RCA release as the OrbStack test target. Applying this root provisions a GitHub OIDC identity whose role is assigned just to the test VM. It can start the VM, invoke Run Command and deallocate it. The federation subject uses GitHub's immutable owner and repository IDs and accepts only `dev`.

Publish the non-secret settings from the root as GitHub repository variables.

```sh
terraform output -json github_rca_test_variables |
  jq -r 'to_entries[] | "\(.key)=\(.value)"' |
  gh variable set --repo nuesslerm/mobile-learning-app --env-file -
```

The test job runs after the explicit RCA image release, verifies the reported commit and service health, and deallocates the VM after the run. The ordinary RCA stack on the Mac and this test VM have separate state.
