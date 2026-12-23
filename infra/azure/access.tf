locals {
  identities = {
    nx      = "mla-nx-cache-ci"
    sccache = "mla-sccache-cache-ci"
  }

  role_definition_scope = "${local.subscription}/providers/Microsoft.Authorization/roleDefinitions"
  metrics_role_name     = "0dabfff2-05ac-4494-9489-37ac395be99a"
  metrics_grant_name    = uuidv5("url", "${local.account_id}/grants/nx-ci-metrics-reader")

  grants = {
    nx_ci = {
      container      = "nx-cache"
      principal_id   = azapi_resource.identity["nx"].output.properties.principalId
      principal_type = "ServicePrincipal"
      role           = azapi_resource.nx_write_role.id
    }
    nx_local_read = {
      container      = "nx-cache"
      principal_id   = var.nx_local_principal_id
      principal_type = "User"
      role           = "${local.role_definition_scope}/2a2b9908-6ea1-4ae2-8e65-a410df84e7d1"
    }
    nx_local_write = {
      container      = "nx-cache"
      principal_id   = var.nx_local_principal_id
      principal_type = "User"
      role           = azapi_resource.nx_write_role.id
    }
    sccache_ci = {
      container      = "sccache-cache"
      principal_id   = azapi_resource.identity["sccache"].output.properties.principalId
      principal_type = "ServicePrincipal"
      role           = "${local.role_definition_scope}/ba92f5b4-2d11-453d-a403-e96b0029c9fe"
    }
    nx_sccache = {
      container      = "sccache-cache"
      principal_id   = azapi_resource.identity["nx"].output.properties.principalId
      principal_type = "ServicePrincipal"
      role           = "${local.role_definition_scope}/ba92f5b4-2d11-453d-a403-e96b0029c9fe"
    }
    sccache_local = {
      container      = "sccache-cache"
      principal_id   = var.nx_local_principal_id
      principal_type = "User"
      role           = "${local.role_definition_scope}/ba92f5b4-2d11-453d-a403-e96b0029c9fe"
    }
  }
}

resource "azapi_resource" "identity" {
  for_each  = local.identities
  type      = "Microsoft.ManagedIdentity/userAssignedIdentities@2023-01-31"
  name      = each.value
  parent_id = azapi_resource.group.id
  location  = local.location
  body      = {}
}

resource "azapi_resource" "github" {
  for_each  = local.identities
  type      = "Microsoft.ManagedIdentity/userAssignedIdentities/federatedIdentityCredentials@2023-01-31"
  name      = "github-dev"
  parent_id = azapi_resource.identity[each.key].id

  body = {
    properties = {
      audiences = ["api://AzureADTokenExchange"]
      issuer    = "https://token.actions.githubusercontent.com"
      subject   = var.github_oidc_subject
    }
  }
}

resource "azapi_resource" "nx_write_role" {
  type      = "Microsoft.Authorization/roleDefinitions@2022-04-01"
  name      = var.nx_role_definition_name
  parent_id = local.subscription

  body = {
    properties = {
      roleName         = "MLA Nx Cache Read and Create"
      description      = "Read cache blobs and create new entries."
      type             = "CustomRole"
      assignableScopes = [azapi_resource.group.id]
      permissions = [{ dataActions = [
        "Microsoft.Storage/storageAccounts/blobServices/containers/blobs/read",
        "Microsoft.Storage/storageAccounts/blobServices/containers/blobs/add/action",
      ] }]
    }
  }
}

resource "azapi_resource" "grant" {
  for_each  = var.role_assignment_names
  type      = "Microsoft.Authorization/roleAssignments@2022-04-01"
  name      = each.value
  parent_id = azapi_resource.container[local.grants[each.key].container].id

  body = {
    properties = merge({
      principalId      = local.grants[each.key].principal_id
      principalType    = local.grants[each.key].principal_type
      roleDefinitionId = local.grants[each.key].role
      }, each.key == "nx_ci" ? {
      condition = join(" OR ", [
        "(!(ActionMatches{'Microsoft.Storage/storageAccounts/blobServices/containers/blobs/add/action'}))",
        "(@Resource[Microsoft.Storage/storageAccounts/blobServices/containers/blobs:path] StringLike 'v1/shared/nx/*')",
        "(@Resource[Microsoft.Storage/storageAccounts/blobServices/containers/blobs:path] StringLike 'v1/linux-*/nx/*')",
        "(@Resource[Microsoft.Storage/storageAccounts/blobServices/containers/blobs:path] StringLike 'v1/ci-macos-*/nx/*')",
      ])
      conditionVersion = "2.0"
    } : {})
  }
}

resource "azapi_resource" "github_pages" {
  type      = "Microsoft.ManagedIdentity/userAssignedIdentities/federatedIdentityCredentials@2023-01-31"
  name      = "github-pages"
  parent_id = azapi_resource.identity["nx"].id

  body = {
    properties = {
      audiences = ["api://AzureADTokenExchange"]
      issuer    = "https://token.actions.githubusercontent.com"
      subject   = replace(var.github_oidc_subject, "/:ref:.*$/", ":environment:github-pages")
    }
  }
}

resource "azapi_resource" "metrics_read_role" {
  type      = "Microsoft.Authorization/roleDefinitions@2022-04-01"
  name      = local.metrics_role_name
  parent_id = local.subscription

  body = {
    properties = {
      roleName         = "MLA Build Cache Metrics Reader"
      description      = "Read build-cache storage usage metrics for the CI cost report."
      type             = "CustomRole"
      assignableScopes = [azapi_resource.storage.id]
      permissions      = [{ actions = ["Microsoft.Insights/metrics/read"] }]
    }
  }
}

resource "azapi_resource" "metrics_read_grant" {
  type      = "Microsoft.Authorization/roleAssignments@2022-04-01"
  name      = local.metrics_grant_name
  parent_id = azapi_resource.storage.id

  body = {
    properties = {
      principalId      = azapi_resource.identity["nx"].output.properties.principalId
      principalType    = "ServicePrincipal"
      roleDefinitionId = azapi_resource.metrics_read_role.id
    }
  }
}

import {
  to = azapi_resource.metrics_read_role
  id = "${local.role_definition_scope}/${local.metrics_role_name}?api-version=2022-04-01"
}

import {
  to = azapi_resource.metrics_read_grant
  id = "${local.account_id}/providers/Microsoft.Authorization/roleAssignments/${local.metrics_grant_name}?api-version=2022-04-01"
}
