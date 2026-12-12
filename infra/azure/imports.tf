import {
  to = azapi_resource.group
  id = "${local.group_id}?api-version=2024-03-01"
}

import {
  to = azapi_resource.storage
  id = "${local.account_id}?api-version=2023-05-01"
}

import {
  to = azapi_resource.blob_service
  id = "${local.blob_id}?api-version=2023-05-01"
}

import {
  for_each = local.containers
  to       = azapi_resource.container[each.key]
  id       = "${local.blob_id}/containers/${each.key}?api-version=2023-05-01"
}

import {
  to = azapi_resource.retention
  id = "${local.account_id}/managementPolicies/default?api-version=2023-05-01"
}

import {
  for_each = local.identities
  to       = azapi_resource.identity[each.key]
  id       = "${local.group_id}/providers/Microsoft.ManagedIdentity/userAssignedIdentities/${each.value}?api-version=2023-01-31"
}

import {
  for_each = local.identities
  to       = azapi_resource.github[each.key]
  id       = "${local.group_id}/providers/Microsoft.ManagedIdentity/userAssignedIdentities/${each.value}/federatedIdentityCredentials/github-dev?api-version=2023-01-31"
}

import {
  to = azapi_resource.nx_write_role
  id = "${local.role_definition_scope}/${var.nx_role_definition_name}?api-version=2022-04-01"
}

import {
  for_each = var.role_assignment_names
  to       = azapi_resource.grant[each.key]
  id       = "${local.blob_id}/containers/${local.grants[each.key].container}/providers/Microsoft.Authorization/roleAssignments/${each.value}?api-version=2022-04-01"
}

import {
  to = azapi_resource.budget
  id = "${local.subscription}/providers/Microsoft.Consumption/budgets/${local.budget_name}?api-version=2024-08-01"
}

import {
  to = azapi_resource.github_pages
  id = "${local.group_id}/providers/Microsoft.ManagedIdentity/userAssignedIdentities/${local.identities.nx}/federatedIdentityCredentials/github-pages?api-version=2023-01-31"
}
