# Azure build-cache Terraform

This root manages the existing `rg-build-cache` resource group, the private cache containers in `mybuildcache2026`, the soft-delete and expiration rules, and the Azure identities and permissions used by local Nx and GitHub Actions. The Azure root has its own state. The OCI Terraform root manages a separate deployment.

CI uses `nx-cache` for Nx and `sccache-integration-pilot` for Azure compiler objects. The older container name is part of the live configuration. The `sccache-cache` container is empty. The Nx GitHub identity can create blobs only under the hosted Linux and macOS prefixes. Cache contents and Azure credentials are outside Terraform's configuration.

## Adopt the existing Azure resources

Sign in with `az login` and select the Azure subscription that owns the cache. Copy `terraform.tfvars.example` to `terraform.tfvars` and fill in the tenant-specific values from Azure. The role assignment names are the existing assignment GUIDs, which are separate from the role definition and principal IDs.

```sh
az account show --query id -o tsv
az identity federated-credential show -g rg-build-cache \
  --identity-name mla-nx-cache-ci --name github-dev --query subject -o tsv
az role definition list --name 'MLA Nx Cache Read and Create' --query '[].name' -o tsv
account_id=$(az storage account show -g rg-build-cache -n mybuildcache2026 --query id -o tsv)
for container in nx-cache sccache-integration-pilot; do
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
