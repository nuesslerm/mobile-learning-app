variable "subscription_id" {
  description = "Azure subscription for the independent RCA deployment."
  type        = string
}

variable "administrator_public_key" {
  description = "SSH public key required by Azure to provision the Linux VM. The network denies inbound SSH."
  type        = string
}

variable "vm_size" {
  description = "ARM VM size. The 8 GiB default is a candidate for low-concurrency use."
  type        = string
  default     = "Standard_B2ps_v2"
}
