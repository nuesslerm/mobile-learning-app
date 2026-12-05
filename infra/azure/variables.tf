variable "subscription_id" {
  description = "Azure subscription containing the build cache."
  type        = string
}

variable "github_oidc_subject" {
  description = "Subject of the GitHub dev-branch federated credentials registered in Azure."
  type        = string
}

variable "nx_local_principal_id" {
  description = "Entra object ID of the local Nx cache user."
  type        = string
}

variable "nx_role_definition_name" {
  description = "GUID of the custom Nx cache read-and-create role definition."
  type        = string
}

variable "role_assignment_names" {
  description = "GUIDs of the existing container-scoped role assignments."
  type = object({
    nx_ci          = string
    nx_local_read  = string
    nx_local_write = string
    sccache_ci     = string
    nx_sccache     = string
    sccache_local  = string
  })
}
