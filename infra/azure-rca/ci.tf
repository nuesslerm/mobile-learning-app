data "azapi_client_config" "current" {}

locals {
  subscription       = "/subscriptions/${var.subscription_id}"
  ci_role_name       = uuidv5("url", "${azapi_resource.group.id}/mla-rca-test-deployment")
  ci_assignment_name = uuidv5("url", "${azapi_resource.vm.id}/${azapi_resource.ci_identity.id}")
}

resource "azapi_resource" "ci_identity" {
  type      = "Microsoft.ManagedIdentity/userAssignedIdentities@2023-01-31"
  name      = "${local.name}-test-ci"
  parent_id = azapi_resource.group.id
  location  = local.location
  body      = {}
}

resource "azapi_resource" "ci_github" {
  type      = "Microsoft.ManagedIdentity/userAssignedIdentities/federatedIdentityCredentials@2023-01-31"
  name      = "github-dev"
  parent_id = azapi_resource.ci_identity.id

  body = {
    properties = {
      audiences = ["api://AzureADTokenExchange"]
      issuer    = "https://token.actions.githubusercontent.com"
      subject   = "repo:nuesslerm@39435131/mobile-learning-app@1453265769:ref:refs/heads/dev"
    }
  }
}

resource "azapi_resource" "ci_role" {
  type      = "Microsoft.Authorization/roleDefinitions@2022-04-01"
  name      = local.ci_role_name
  parent_id = local.subscription

  body = {
    properties = {
      roleName         = "MLA RCA Test VM Deployment"
      description      = "Start, deploy to, and deallocate the RCA test virtual machine."
      type             = "CustomRole"
      assignableScopes = [azapi_resource.group.id]
      permissions = [{ actions = [
        "Microsoft.Compute/virtualMachines/read",
        "Microsoft.Compute/virtualMachines/instanceView/read",
        "Microsoft.Compute/virtualMachines/start/action",
        "Microsoft.Compute/virtualMachines/deallocate/action",
        "Microsoft.Compute/virtualMachines/runCommand/action",
      ] }]
    }
  }
}

resource "azapi_resource" "ci_grant" {
  type      = "Microsoft.Authorization/roleAssignments@2022-04-01"
  name      = local.ci_assignment_name
  parent_id = azapi_resource.vm.id

  body = {
    properties = {
      principalId      = azapi_resource.ci_identity.output.properties.principalId
      principalType    = "ServicePrincipal"
      roleDefinitionId = azapi_resource.ci_role.id
    }
  }
}

output "github_rca_test_variables" {
  description = "GitHub Actions repository variables for the Azure RCA test target."
  value = {
    AZURE_RCA_TEST_CLIENT_ID       = azapi_resource.ci_identity.output.properties.clientId
    AZURE_RCA_TEST_TENANT_ID       = data.azapi_client_config.current.tenant_id
    AZURE_RCA_TEST_SUBSCRIPTION_ID = var.subscription_id
    AZURE_RCA_TEST_RESOURCE_GROUP  = azapi_resource.group.name
    AZURE_RCA_TEST_VM_NAME         = azapi_resource.vm.name
  }
}
