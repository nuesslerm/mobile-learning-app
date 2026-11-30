mock_provider "docker" {}

variables {
  docker_socket        = "unix:///var/run/docker.sock"
  authorized_keys_path = "/tmp/test-deploy.pub"
}

run "default_target_only_listens_on_loopback" {
  command = plan

  assert {
    condition     = length(docker_container.target.ports) == 1 && one(docker_container.target.ports).ip == "127.0.0.1"
    error_message = "The Mac deploy target must keep its host SSH port on IPv4 loopback."
  }

  assert {
    condition     = length(docker_container.tailscale) == 0
    error_message = "The tailnet endpoint should be opt-in."
  }
}

run "private_target_adds_only_the_ssh_forwarder" {
  command = plan

  variables {
    tailnet_auth_key_path = "/tmp/test-tailnet-key"
  }

  assert {
    condition     = one(docker_container.tailscale).env == toset(["TS_HOSTNAME=mla-rca-mac-test", "TS_STATE_DIR=/var/lib/tailscale", "TS_AUTH_ONCE=true", "TS_USERSPACE=true", "TS_EXTRA_ARGS=--advertise-tags=tag:rca-mac-test", "TS_SERVE_CONFIG=/etc/rca-tailscale/serve.json"])
    error_message = "The target must join with the dedicated test identity and Serve configuration."
  }

  assert {
    condition     = jsondecode(file("${path.module}/tailnet/serve.json")).TCP == { "2222" = { TCPForward = "127.0.0.1:22" } }
    error_message = "The private endpoint should forward only the test SSH port."
  }
}
