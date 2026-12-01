locals {
  log_opts = {
    max-file = "5"
    max-size = "20m"
  }
  state = {
    rca  = "/workspace"
    t3   = "/data"
    orca = "/data"
  }
  services = {
    rca      = "remote-chat-agent"
    opencode = "opencode-server"
    t3       = "t3-serve"
    orca     = "orca-serve"
  }
  images = merge(
    { for key, image in docker_image.service : key => image.image_id },
    { for key, image in data.docker_image.local : key => image.id },
  )
}

data "docker_image" "local" {
  for_each = var.local_images
  name     = each.value
}

resource "docker_image" "service" {
  for_each = { for key, image in local.services : key => image if !contains(keys(var.local_images), key) }

  name         = "docker.io/nuesslerm/${each.value}:${lookup(var.image_tags, each.value, "latest")}"
  platform     = "linux/arm64"
  keep_locally = true
}

resource "docker_network" "rca" {
  name = var.name
}

resource "docker_volume" "state" {
  for_each = local.state
  name     = "${var.name}-${each.key}"
}

resource "docker_container" "rca" {
  name       = "${var.name}-rca"
  image      = local.images.rca
  restart    = "unless-stopped"
  log_driver = "json-file"
  log_opts   = local.log_opts

  env = [
    "CHAT_AGENT_API_SECRET=${var.rca_secret}",
    "RCA_STATE_DIR=/workspace/home/.remote-chat-agent",
    "RCA_PROVIDERS_ROOT=/workspace/home/.remote-chat-agent/providers",
    "RCA_DEFAULT_CWD=/workspace/home",
    "WORKTREE_BASE_DIR=/workspace/worktrees",
    "OPENCODE_CWD=/workspace/worktrees",
    "OPENCODE_SERVER_URL=http://opencode:4096",
    "OPENCODE_SERVER_PASSWORD=${var.opencode_password}",
    "AGENT_PUBLIC_URL=http://127.0.0.1:${var.ports.rca}",
  ]

  networks_advanced {
    name    = docker_network.rca.name
    aliases = ["rca"]
  }

  ports {
    internal = 8787
    external = var.ports.rca
    ip       = "127.0.0.1"
  }

  volumes {
    volume_name    = docker_volume.state["rca"].name
    container_path = local.state.rca
  }
}

resource "docker_container" "opencode" {
  name       = "${var.name}-opencode"
  image      = local.images.opencode
  restart    = "unless-stopped"
  log_driver = "json-file"
  log_opts   = local.log_opts

  env = [
    "HOME=/workspace/home",
    "OPENCODE_SERVER_PASSWORD=${var.opencode_password}",
  ]

  networks_advanced {
    name    = docker_network.rca.name
    aliases = ["opencode"]
  }

  volumes {
    volume_name    = docker_volume.state["rca"].name
    container_path = local.state.rca
  }

  depends_on = [docker_container.rca]
}

resource "docker_container" "t3" {
  count = nonsensitive(var.device_bearers.t3 != "") ? 1 : 0

  name       = "${var.name}-t3"
  image      = local.images.t3
  restart    = "unless-stopped"
  log_driver = "json-file"
  log_opts   = local.log_opts

  env = [
    "T3_PORT=8797",
    "T3_LABEL=${var.name}",
    "T3_RCA_URL=http://rca:8787",
    "T3_RCA_WORKSPACE=${var.workspace}",
    "T3_RCA_BEARER=${var.device_bearers.t3}",
  ]

  networks_advanced {
    name = docker_network.rca.name
  }

  ports {
    internal = 8797
    external = var.ports.t3
    ip       = "127.0.0.1"
  }

  volumes {
    volume_name    = docker_volume.state["t3"].name
    container_path = local.state.t3
  }
}

resource "docker_container" "orca" {
  count = nonsensitive(var.device_bearers.orca != "") ? 1 : 0

  name       = "${var.name}-orca"
  image      = local.images.orca
  restart    = "unless-stopped"
  log_driver = "json-file"
  log_opts   = local.log_opts

  env = [
    "ORCA_PORT=6768",
    "ORCA_LABEL=${var.name}",
    "ORCA_RCA_URL=http://rca:8787",
    "ORCA_RCA_BEARER=${var.device_bearers.orca}",
  ]

  networks_advanced {
    name = docker_network.rca.name
  }

  ports {
    internal = 6768
    external = var.ports.orca
    ip       = "127.0.0.1"
  }

  volumes {
    volume_name    = docker_volume.state["orca"].name
    container_path = local.state.orca
  }
}

resource "docker_image" "tailnet" {
  count        = var.tailnet == null ? 0 : 1
  name         = "tailscale/tailscale:v1.102.2"
  keep_locally = true
}

resource "docker_volume" "tailnet" {
  count = var.tailnet == null ? 0 : 1
  name  = coalesce(var.tailnet.state_volume, "${var.name}-tailnet")
}

# The tagged tailnet node CI reaches this host through: its SSH port forwards to the host's own sshd, whose key runs only the deploy launcher.
resource "docker_container" "tailnet" {
  count      = var.tailnet == null ? 0 : 1
  name       = "${var.name}-tailnet"
  image      = docker_image.tailnet[0].image_id
  restart    = "unless-stopped"
  log_driver = "json-file"
  log_opts   = local.log_opts

  entrypoint = [
    "/bin/sh", "-ec",
    "if [ -s /run/rca-tailnet-key ]; then export TS_AUTHKEY=\"$(cat /run/rca-tailnet-key)\"; fi; exec /usr/local/bin/containerboot",
  ]
  env = [
    "TS_HOSTNAME=${var.tailnet.hostname}",
    "TS_STATE_DIR=/var/lib/tailscale",
    "TS_AUTH_ONCE=true",
    "TS_USERSPACE=true",
    "TS_EXTRA_ARGS=--advertise-tags=${var.tailnet.tag}",
    "TS_SERVE_CONFIG=/etc/rca-tailscale/serve.json",
  ]

  networks_advanced {
    name = docker_network.rca.name
  }

  upload {
    file    = "/etc/rca-tailscale/serve.json"
    content = jsonencode({ TCP = { "${var.tailnet.ssh_port}" = { TCPForward = "host.docker.internal:22" } } })
  }

  dynamic "volumes" {
    for_each = var.tailnet.auth_key_path == null ? [] : [var.tailnet.auth_key_path]
    content {
      host_path      = volumes.value
      container_path = "/run/rca-tailnet-key"
      read_only      = true
    }
  }

  volumes {
    volume_name    = docker_volume.tailnet[0].name
    container_path = "/var/lib/tailscale"
  }
}
