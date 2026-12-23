# Azure build-cache Terraform

This root manages the existing `rg-build-cache` resource group, the private cache containers in `mybuildcache2026`, the soft-delete and expiration rules, and the Azure identities and permissions used by local Nx and GitHub Actions. The Azure root has its own state. The OCI Terraform root manages a separate deployment.

The legacy Azure-only driver uses `nx-cache`; the shared blob driver uses kind-prefixed objects in `sccache-cache` for Nx and compiler outputs (the former `sccache-integration-pilot` container was deleted on 2026-12-05 without migration; Azure keeps it soft-deleted for 7 days). The Nx GitHub identity can create blobs only under the hosted Linux and macOS prefixes. Cache contents and Azure credentials are outside Terraform's configuration. Shared-cache retention reads `clis/blob-cache/data/budget.json`: Nx/Metro 14 days, pnpm 60 days, compiler outputs 7 days and probes 1 day. The legacy hex-prefixed compiler objects retain their 7-day expiry; generation metadata has no expiry.

## Adopt the existing Azure resources

Sign in with `az login` and select the Azure subscription that owns the cache. Copy `terraform.tfvars.example` to `terraform.tfvars` and fill in the tenant-specific values from Azure. The role assignment names are the existing assignment GUIDs, which are separate from the role definition and principal IDs.

```sh
az account show --query id -o tsv
az identity federated-credential show -g rg-build-cache \
  --identity-name mla-nx-cache-ci --name github-dev --query subject -o tsv
az role definition list --name 'MLA Nx Cache Read and Create' --query '[].name' -o tsv
account_id=$(az storage account show -g rg-build-cache -n mybuildcache2026 --query id -o tsv)
for container in nx-cache sccache-cache; do
  az role assignment list --scope "$account_id/blobServices/default/containers/$container" \
    --query '[].{assignment:name,principal:principalId,type:principalType,role:roleDefinitionName}' -o table
done
```

Run Terraform from this directory.

```sh
terraform fmt -check
terraform init -lockfile=readonly
terraform validate
terraform plan -out=adopt.tfplan
```

The first adoption should show **17 to import, 0 to add, 0 to change, 0 to destroy**. Apply that saved plan to record the Azure resources in state, then run another plan to confirm there is no drift.

```sh
terraform apply adopt.tfplan
terraform plan -detailed-exitcode
```

The state and the subscription-specific inputs are local and Git-ignored. Keep the state in a private backup if you operate this root from a single machine. The import blocks and the Azure lookups above let another checkout reconstruct the state. Use a shared state backend with locking before multiple operators start making Azure changes.

## Validate changes

The dev pipeline checks formatting and runs `terraform init -backend=false -input=false -lockfile=readonly` and `terraform validate -no-color` for changes to this root. These checks do not need Azure credentials. Run an authenticated plan locally to detect drift.

After applying the root, publish the compiler cache settings to the GitHub repository that Azure trusts. Run this from the same directory with an authenticated `gh` session.

```sh
terraform output -json github_sccache_variables |
  jq -r 'to_entries[] | "\(.key)=\(.value)"' |
  gh variable set --repo OWNER/REPO --env-file -
```

The workflows pass these values to the runner and into BuildKit secret mounts. GitHub obtains the short-lived Azure token over OIDC at runtime.

## Monthly budget

The subscription budget is €20 per month. Azure accepts five actual-spend notifications per budget. The Terraform configuration uses 2.5%, 10%, 25%, 50%, and 100%, which trigger at €0.50, €2, €5, €10, and €20. The alert recipient is configured in `budget.tf`. The budget sends emails and does not enforce a spending limit.

## Azure for Students and the application stack

On 2026-11-30 the subscription reported USD 100 in remaining promotional credit (EUR 89.77 at the current billing exchange rate). The credit expires on 2027-11-14 and the Azure spending limit is on. The regional policy allows Germany West Central, Sweden Central, Norway East, Denmark East, and Belgium Central. In Sweden Central 0 of 6 regional vCPUs and 0 of 10 Bpsv2-family vCPUs were in use. Azure listed `Standard_B4ps_v2` without subscription SKU restrictions. Quota and SKU listings describe eligibility. Actual capacity is determined at allocation. [Azure for Students](https://azure.microsoft.com/en-us/free/students) · [Spending limit](https://learn.microsoft.com/azure/cost-management-billing/manage/spending-limit)

The closest ARM VM to the OCI host's 12 GB of RAM and 150 GB boot volume is `Standard_B4ps_v2` with 4 vCPUs and 16 GiB. Keep the 150 GiB disk size and price it in the E15 Standard SSD LRS tier, which covers up to 256 GiB. Sweden Central's retail rates in USD were:

| Resource | Rate | 730-hour baseline |
| --- | ---: | ---: |
| Linux ARM VM | USD 0.138/hour | USD 100.74 |
| E15 LRS OS disk | USD 19.20/month plus operations | USD 19.20 |
| Standard public IPv4 | USD 0.005/hour | USD 3.65 |
| Existing image registry and local logs | No additional Azure services | USD 0.00 |
| **Baseline** | | **USD 123.59** |

The baseline excludes disk operations and chargeable bandwidth. The public internet outbound meters start with a free tier and reach USD 0.087/GiB in the quoted region. A new Azure Basic registry adds about USD 5/month and Log Analytics data beyond the free ingestion allowance is USD 2.99/GiB. Either extension raises the cost. The baseline uses the existing registry and reads logs from the VM during health checks. [Azure Retail Prices API](https://learn.microsoft.com/azure/cost-management-billing/automate/retail-prices-azure) · [Managed disks](https://learn.microsoft.com/azure/virtual-machines/disks-types) · [ARM VM sizes](https://learn.microsoft.com/azure/virtual-machines/sizes/general-purpose/bpsv2-series)

The free ARM `Standard_B2pts_v2` has 2 vCPUs and 1 GiB of RAM. Azure lists it in Sweden Central and restricts it in Germany West Central. It can only be considered for a single small service and still needs an OS disk and outbound connectivity. The full Compose stack requires privileged Docker-in-Docker and host Docker socket mounts, and its releases target ARM64. Azure Container Apps requires AMD64 images and disallows privileged containers. A portable subset would need independently built AMD64 images and reachable non-production dependencies. Its Consumption grant covers 180,000 vCPU-seconds and 360,000 GiB-seconds per month, equivalent to 50 active replica-hours at 1 vCPU and 2 GiB. [Container Apps limitations](https://learn.microsoft.com/azure/container-apps/containers) · [Container Apps billing](https://learn.microsoft.com/azure/container-apps/billing)

The current stack does not fit the free allowances as a continuous deployment. A candidate for a short trial is one Sweden Central `Standard_B4ps_v2`, a 150 GiB E15 LRS disk, and one Standard public IPv4 with no inbound access. Pull existing images and use isolated test configuration, a private service health check and local logs. Allow one hour including provisioning and teardown, one GiB of chargeable outbound traffic and 10,000 disk transactions. The modeled retail usage is under USD 0.30 with those limits. Confirm a trial budget before creating resources. Use a disposable resource group and independent Terraform state, verify the VM and service endpoints, and verify that the group is gone after teardown. No trial resources are currently deployed.

### RCA-only deployment

For text sessions, run `remote-chat-agent`'s `agent` and `opencode` containers, keep their private Tailscale access, and provision the shared `agent-workspace` and `clis` volumes with the pinned `wf` binary. The agent and OpenCode must see the same worktree path. Add `t3-serve` or `orca-serve` if users connect with those clients. Both bridges call RCA. The Oracle VCN is the virtual network. Its Azure equivalent is a VNet and subnet.

| Remove from the first deployment | Capability to restore if needed |
| --- | --- |
| `remote-chat-agent-stt` | Voice transcription. Remove the default `STT_URL` mapping and validate another speech engine before enabling voice. |
| `agent-shell`, `agent-sessions`, `agent-dind`, and `agent-droid` | Interactive tool shells, isolated Docker jobs, and Android automation. The basic RCA Compose service has no dependency on these containers. |
| `vnc-auth-session` | On-demand noVNC login capture. Full credential forwarding also needs the existing vm-ops/agent-shell receiver or an equivalent. The VNC viewer and the VNet serve different purposes. |
| `leetcode-backend`, `leetcode-auth-cookie-capture`, and `reporting-service` | LeetCode access and cookie capture, plus host reporting. |
| `vm-ops-api` and `watchdog` | The current automated Compose deployment, CLI install, credential relay, and watchdog. If omitted, setup must create the shared volumes and install `wf`; the current deploy legs cannot manage the host. |

`runs.ask` does not use the `opencode` container: that run opens on an executor host, and the container serves only the chat-thread gateway, so an RCA service for `runs.ask` alone needs neither it nor its memory (unmeasured). The production Compose file caps OpenCode at 5 GiB and records 4.8 GB in use in an earlier run. The 1 GiB free ARM VM cannot host this configuration. Sweden Central's `Standard_B2ps_v2` has 2 vCPUs and 8 GiB. It is a candidate for a low-concurrency RCA-only deployment. The measured RAM figure is from the old host and the new footprint still needs a real prompt and resource measurements before it can be treated as production capacity. [ARM VM sizes](https://learn.microsoft.com/azure/virtual-machines/sizes/general-purpose/bpsv2-series)

A Linux ARM `Standard_B2ps_v2` at USD 0.0688/hour, a 64 GiB E6 LRS OS disk at USD 4.80/month, and one Standard public IPv4 at USD 0.005/hour total **USD 58.67 per 730 hours** before bandwidth and disk operations. Four hours per day over 30 days costs **USD 16.71** if the VM is deallocated between sessions and the disk and IP remain provisioned. The isolated plan puts the VM, network and disk in a disposable resource group and blocks inbound traffic. It uses no existing Terraform state and creates no registry or log collector. No VM or containers were deployed as part of this feasibility assessment. [Azure Retail Prices API](https://learn.microsoft.com/azure/cost-management-billing/automate/retail-prices-azure)
