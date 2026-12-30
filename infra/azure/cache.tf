locals {
  subscription = "/subscriptions/${var.subscription_id}"
  group_name   = "rg-build-cache"
  location     = "germanywestcentral"
  account_name = "mybuildcache2026"
  group_id     = "${local.subscription}/resourceGroups/${local.group_name}"
  account_id   = "${local.group_id}/providers/Microsoft.Storage/storageAccounts/${local.account_name}"
  blob_id      = "${local.account_id}/blobServices/default"

  containers  = toset(["nx-cache", "sccache-cache"])
  cache_kinds = jsondecode(file("${path.module}/../../clis/blob-cache/data/budget.json")).kinds
  retention = merge(
    { "expire-nx-cache" = { prefix = "nx-cache/v1/", days = 14 } },
    { for budget in local.cache_kinds : "expire-shared-${budget.prefix}" => {
      prefix = "sccache-cache/${budget.prefix}/", days = budget.ttlDays
    } },
    { for hex in split("", "0123456789abcdef") : "expire-legacy-sccache-${hex}" => {
      prefix = "sccache-cache/${hex}/", days = 7
    } },
    { "expire-legacy-sccache-check" = { prefix = "sccache-cache/.sccache_check", days = 1 } }
  )
}

resource "azapi_resource" "group" {
  type      = "Microsoft.Resources/resourceGroups@2024-03-01"
  name      = local.group_name
  parent_id = local.subscription
  location  = local.location

  lifecycle {
    prevent_destroy = true
  }
}

resource "azapi_resource" "storage" {
  type      = "Microsoft.Storage/storageAccounts@2023-05-01"
  name      = local.account_name
  parent_id = azapi_resource.group.id
  location  = local.location

  body = {
    kind = "StorageV2"
    sku  = { name = "Standard_LRS" }
    properties = {
      accessTier               = "Hot"
      allowBlobPublicAccess    = false
      allowSharedKeyAccess     = true
      minimumTlsVersion        = "TLS1_2"
      supportsHttpsTrafficOnly = true
      publicNetworkAccess      = "Enabled"
      networkAcls = {
        bypass        = "AzureServices"
        defaultAction = "Allow"
      }
      encryption = {
        keySource = "Microsoft.Storage"
      }
    }
  }

  lifecycle {
    prevent_destroy = true
  }
}

resource "azapi_resource" "blob_service" {
  type      = "Microsoft.Storage/storageAccounts/blobServices@2023-05-01"
  name      = "default"
  parent_id = azapi_resource.storage.id

  body = {
    properties = {
      deleteRetentionPolicy = {
        enabled              = true
        days                 = 7
        allowPermanentDelete = false
      }
      containerDeleteRetentionPolicy = {
        enabled = true
        days    = 7
      }
    }
  }
}

resource "azapi_resource" "container" {
  for_each  = local.containers
  type      = "Microsoft.Storage/storageAccounts/blobServices/containers@2023-05-01"
  name      = each.key
  parent_id = azapi_resource.blob_service.id

  body = {
    properties = {
      publicAccess = "None"
    }
  }

  lifecycle {
    prevent_destroy = true
  }
}

resource "azapi_resource" "retention" {
  type      = "Microsoft.Storage/storageAccounts/managementPolicies@2023-05-01"
  name      = "default"
  parent_id = azapi_resource.storage.id

  body = {
    properties = {
      policy = {
        rules = [for name, policy in local.retention : {
          name    = name
          enabled = true
          type    = "Lifecycle"
          definition = {
            filters = {
              blobTypes   = ["blockBlob"]
              prefixMatch = [policy.prefix]
            }
            actions = {
              baseBlob = {
                delete = { daysAfterModificationGreaterThan = policy.days }
              }
            }
          }
        }]
      }
    }
  }
}
