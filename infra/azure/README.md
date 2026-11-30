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

## Monthly budget

The subscription budget is €20 per month. Azure accepts five actual-spend notifications per budget. The Terraform configuration uses 2.5%, 10%, 25%, 50%, and 100%, which trigger at €0.50, €2, €5, €10, and €20. The alert recipient is configured in `budget.tf`. The budget sends emails and does not enforce a spending limit.

## Azure for Students and the application stack

The subscription allows resources in Germany West Central, Sweden Central, Norway East, Denmark East, and Belgium Central. At the time of the check, the Azure SKU API showed the student offer's ARM `Standard_B2pts_v2` available in Sweden Central and restricted in Germany West Central. It has 2 vCPUs and 1 GiB of RAM. The OCI host configuration specifies 2 OCPUs, 12 GB of RAM, and a 150 GB boot volume. The current Compose stack uses privileged Docker-in-Docker and host Docker socket mounts. A Linux ARM VM could run Compose. Azure Container Apps requires AMD64 images and disallows privileged containers, so moving services there would require a subset and a different deployment design. [Azure for Students](https://azure.microsoft.com/en-us/free/students) · [Azure VM sizes](https://learn.microsoft.com/azure/virtual-machines/sizes/general-purpose/bpsv2-series) · [Container Apps limits](https://learn.microsoft.com/azure/container-apps/containers)

The 16 GiB ARM `Standard_B4ps_v2` was listed at USD 0.138 per hour in Sweden Central, about USD 101 for 730 hours of compute, before disk and network charges. Treat a short VM trial or an AMD64, non-privileged Container Apps proof of concept as a separate deployment with its own usage limits. [Azure Retail Prices API](https://learn.microsoft.com/azure/cost-management-billing/automate/retail-prices-azure)
