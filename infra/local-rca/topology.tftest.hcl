mock_provider "docker" {}

variables {
  docker_socket     = "unix:///var/run/docker.sock"
  rca_secret        = "unit-test-rca-value-0123456789-0123456789"
  opencode_password = "unit-test-opencode-0123456789-0123456789"
  device_bearers    = { t3 = "unit-test-t3", orca = "unit-test-orca" }
}

run "rca_services_publish_only_loopback_endpoints" {
  command = plan

  assert {
    condition = alltrue([
      for service in [docker_container.rca, one(docker_container.map)] :
      length(service.ports) >= 1 && alltrue([for port in service.ports : port.ip == "127.0.0.1"])
    ])
    error_message = "RCA and its client adapters must publish only to IPv4 loopback."
  }

  assert {
    condition     = length(docker_container.exec.ports) == 0
    error_message = "The executor container (with OpenCode) must have no host port."
  }

  assert {
    condition     = alltrue([for image in docker_image.service : image.platform == "linux/arm64"])
    error_message = "All local service images must target Apple Silicon through Linux ARM64 containers."
  }
}

run "no_tailnet_node_is_created_unless_asked_for" {
  command = plan

  assert {
    condition     = length(docker_container.tailnet) == 0
    error_message = "The tailnet node exists only when the tailnet variable is set."
  }
}

run "the_tailnet_node_forwards_its_ssh_port_to_the_host_and_publishes_nothing" {
  command = plan

  variables {
    tailnet = { state_volume = "existing-node-identity" }
  }

  assert {
    condition     = length(one(docker_container.tailnet).ports) == 0 && one(docker_volume.tailnet).name == "existing-node-identity"
    error_message = "The tailnet node publishes no host port and keeps a named node identity."
  }

  assert {
    condition     = strcontains(one(one(docker_container.tailnet).upload).content, "host.docker.internal:22")
    error_message = "Its SSH port must forward to the host's sshd."
  }
}
