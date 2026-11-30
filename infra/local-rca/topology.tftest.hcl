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
      for service in [docker_container.rca, one(docker_container.t3), one(docker_container.orca)] :
      length(service.ports) == 1 && one(service.ports).ip == "127.0.0.1"
    ])
    error_message = "RCA and its client adapters must publish only to IPv4 loopback."
  }

  assert {
    condition     = length(docker_container.opencode.ports) == 0 && length(docker_container.stt.ports) == 0
    error_message = "The internal OpenCode and speech-to-text services must have no host port."
  }

  assert {
    condition     = alltrue([for image in docker_image.service : image.platform == "linux/arm64"])
    error_message = "All local service images must target Apple Silicon through Linux ARM64 containers."
  }
}
