"""Render the existing Terraform RCA test stack for Azure Run Command."""

import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
MODULE_FILES = ("main.tf", "variables.tf", "versions.tf", ".terraform.lock.hcl")


def payload(commit: str) -> str:
    if re.fullmatch(r"[a-f0-9]{40}", commit) is None:
        raise ValueError("A full lowercase commit SHA is required")
    steps = [
        "#!/bin/sh",
        "set -eu",
        "umask 077",
        "cloud-init status --wait",
        "install -d -m 700 /opt/rca-terraform /opt/rca-toolchain",
        "docker pull --platform linux/arm64 hashicorp/terraform:1.15.8",
        "docker run --rm --entrypoint /bin/cat hashicorp/terraform:1.15.8 /bin/terraform > /opt/rca-toolchain/terraform",
        "chmod 755 /opt/rca-toolchain/terraform",
        'export PATH="/opt/rca-toolchain:$PATH"',
    ]
    files = {
        f"/opt/rca-terraform/{name}": ROOT / "infra" / "local-rca" / name
        for name in MODULE_FILES
    }
    files["/opt/rca-toolchain/deploy-rca-test"] = ROOT / "infra/local-rca/deploy"
    for target, source in files.items():
        end = "RCA_FILE_END"
        steps.extend([f"cat > {target} <<'{end}'", source.read_text().rstrip(), end])
    steps.extend([
        "chmod 755 /opt/rca-toolchain/deploy-rca-test",
        f"RCA_TEST_STATE_DIR=/var/lib/rca-test RCA_TEST_CONFIG_DIR=/opt/rca-terraform /opt/rca-toolchain/deploy-rca-test {commit}",
    ])
    return "\n".join(steps) + "\n"


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: test_payload.py <commit>")
    try:
        sys.stdout.write(payload(sys.argv[1]))
    except ValueError as error:
        sys.exit(str(error))
