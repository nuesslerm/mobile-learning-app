variable "docker_socket" {
  description = "Docker endpoint on the Mac that runs the RCA containers."
  type        = string
}

variable "name" {
  description = "Prefix for local RCA containers, volumes and the private Docker network."
  type        = string
  default     = "mla-local-rca"
}

variable "image_tags" {
  description = "Tag overrides keyed by remote-chat-agent, rca-exec and mla-map."
  type        = map(string)
  default     = {}
}

variable "rca_secret" {
  description = "Local RCA service secret used by the workspace executor."
  type        = string
  sensitive   = true
  nullable    = false

  validation {
    condition     = length(var.rca_secret) >= 32
    error_message = "Use a locally generated RCA secret of at least 32 characters."
  }
}

variable "opencode_password" {
  description = "Local password for the internal OpenCode HTTP service."
  type        = string
  sensitive   = true
  nullable    = false

  validation {
    condition     = length(var.opencode_password) >= 32
    error_message = "Use a locally generated OpenCode password of at least 32 characters."
  }
}

variable "device_bearers" {
  description = "Optional local RCA device bearers for the T3 and Orca client adapters."
  type        = object({ t3 = optional(string, ""), orca = optional(string, "") })
  default     = {}
  sensitive   = true
}

variable "ports" {
  description = "Ports exposed on the Mac's IPv4 loopback."
  type        = object({ rca = optional(number, 28787), t3 = optional(number, 28797), orca = optional(number, 26768) })
  default     = {}
}

variable "local_images" {
  description = "Already-loaded images keyed by rca, exec or map."
  type        = map(string)
  default     = {}

  validation {
    condition     = alltrue([for name in keys(var.local_images) : contains(["rca", "exec", "map"], name)])
    error_message = "Use an RCA service key for each image override."
  }
}

variable "workspace" {
  description = "Workspace ID used by T3. Attach its executor with the same ID."
  type        = string
  default     = "mac"
}

variable "tailnet" {
  description = "The tailnet ingress node: omit for none. `state_volume` reuses an existing node identity (no auth key needed again); `auth_key_path` is a private file holding the key for a new one."
  type = object({
    hostname      = optional(string, "mla-rca-mac-test")
    tag           = optional(string, "tag:rca-mac-test")
    ssh_port      = optional(number, 2222)
    state_volume  = optional(string)
    auth_key_path = optional(string)
  })
  default = null
}

variable "browser" {
  description = "Turn on the rca browser group (RCA_BROWSER=1): the phone's Browser tab and live preview. Off by default because Chromium needs memory."
  type        = bool
  default     = false
}
