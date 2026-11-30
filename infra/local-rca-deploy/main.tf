terraform {
  required_version = ">= 1.15.8"

  required_providers {
    docker = {
      source  = "kreuzwerker/docker"
      version = "~> 3.9"
    }
  }
}

variable "docker_socket" {
  description = "OrbStack's local Docker endpoint."
  type        = string
}

variable "authorized_keys_path" {
  description = "Absolute file path containing the deployment public key with an SSH forced command."
  type        = string
}

variable "ssh_port" {
  description = "SSH port exposed only on the Mac loopback interface."
  type        = number
  default     = 22284
}

variable "tailnet_auth_key_path" {
  description = "Private path to the auth key for the dedicated Mac RCA test node. Omit for loopback only."
  type        = string
  default     = null
}

provider "docker" {
  host = var.docker_socket
}

resource "docker_image" "target" {
  name         = "mla-local-rca-deploy:local"
  keep_locally = true
  build {
    context = path.module
  }

  triggers = {
    configuration = sha256(join("", [for file in ["Dockerfile", "sshd_config", "start", "deploy"] : filesha256("${path.module}/${file}")]))
  }
}

resource "docker_volume" "data" {
  for_each = toset(["docker", "ssh", "test"])
  name     = "mla-local-rca-deploy-${each.key}"
}

resource "docker_container" "target" {
  name         = "mla-local-rca-deploy"
  image        = docker_image.target.image_id
  privileged   = true
  restart      = "unless-stopped"
  stop_timeout = 45
  tmpfs        = { "/run" = "rw" }
  log_driver   = "json-file"
  log_opts     = { max-file = "5", max-size = "20m" }
  wait         = true
  wait_timeout = 90

  healthcheck {
    test         = ["CMD-SHELL", "pidof sshd >/dev/null && docker info >/dev/null"]
    interval     = "2s"
    timeout      = "2s"
    retries      = 5
    start_period = "30s"
  }

  ports {
    internal = 22
    external = var.ssh_port
    ip       = "127.0.0.1"
  }

  volumes {
    host_path      = var.authorized_keys_path
    container_path = "/run/rca-deploy/authorized_keys"
    read_only      = true
  }

  volumes {
    volume_name    = docker_volume.data["docker"].name
    container_path = "/var/lib/docker"
  }

  dynamic "volumes" {
    for_each = toset(["main.tf", "variables.tf", "versions.tf", ".terraform.lock.hcl"])
    content {
      host_path      = abspath("${path.module}/../local-rca/${volumes.value}")
      container_path = "/opt/rca-terraform/${volumes.value}"
      read_only      = true
    }
  }

  volumes {
    volume_name    = docker_volume.data["test"].name
    container_path = "/var/lib/rca-test"
  }

  volumes {
    volume_name    = docker_volume.data["ssh"].name
    container_path = "/var/lib/rca-ssh"
  }
}

resource "docker_image" "tailscale" {
  count        = var.tailnet_auth_key_path == null ? 0 : 1
  name         = "tailscale/tailscale:v1.102.2"
  keep_locally = true
}

resource "docker_volume" "tailscale" {
  count = var.tailnet_auth_key_path == null ? 0 : 1
  name  = "mla-local-rca-deploy-tailnet"
}

resource "docker_container" "tailscale" {
  count        = var.tailnet_auth_key_path == null ? 0 : 1
  name         = "mla-local-rca-deploy-tailnet"
  image        = docker_image.tailscale[0].image_id
  network_mode = "container:${docker_container.target.id}"
  restart      = "unless-stopped"
  log_driver   = "json-file"
  log_opts     = { max-file = "5", max-size = "20m" }

  entrypoint = [
    "/bin/sh", "-ec",
    "export TS_AUTHKEY=\"$(cat /run/rca-tailnet-key)\"; exec /usr/local/bin/containerboot",
  ]
  env = [
    "TS_HOSTNAME=mla-rca-mac-test",
    "TS_STATE_DIR=/var/lib/tailscale",
    "TS_AUTH_ONCE=true",
    "TS_USERSPACE=true",
    "TS_EXTRA_ARGS=--advertise-tags=tag:rca-mac-test",
    "TS_SERVE_CONFIG=/etc/rca-tailscale/serve.json",
  ]

  volumes {
    host_path      = var.tailnet_auth_key_path
    container_path = "/run/rca-tailnet-key"
    read_only      = true
  }
  volumes {
    host_path      = abspath("${path.module}/tailnet")
    container_path = "/etc/rca-tailscale"
    read_only      = true
  }
  volumes {
    volume_name    = docker_volume.tailscale[0].name
    container_path = "/var/lib/tailscale"
  }
}
