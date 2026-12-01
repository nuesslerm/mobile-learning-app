output "github_sccache_variables" {
  description = "GitHub Actions variables for the Azure compiler cache. These identifiers do not grant access."
  value = {
    AZURE_SCCACHE_CACHE_ACCOUNT   = azapi_resource.storage.name
    AZURE_SCCACHE_CACHE_CONTAINER = azapi_resource.container[local.grants.sccache_ci.container].name
    AZURE_SCCACHE_CACHE_IDENTITY = jsonencode({
      clientId = azapi_resource.identity["sccache"].output.properties.clientId
      tenantId = azapi_resource.identity["sccache"].output.properties.tenantId
    })
  }
}
