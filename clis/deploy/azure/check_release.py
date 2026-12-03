from base64 import b64encode
from hashlib import sha256
from pathlib import Path
import io
import json
import os
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile


ROOT = Path(__file__).resolve().parents[3]
PROJECTS = ("mla-azure-rca", "mla-azure-t3", "mla-azure-orca")
IMAGES = {"remote-chat-agent", "opencode-server", "remote-chat-agent-stt", "t3-serve", "orca-serve", "mla-map", "rca-exec"}


def fake_command(command, args):
    root, fixture = Path(os.environ["REPO_ROOT"]), Path(os.environ["FIXTURE_DIR"])
    if command == "cloud-init":
        assert args == ["status", "--wait"]
        return 0
    if command == "curl":
        url, destination = args[-3], Path(args[-1])
        commit = os.environ["SOURCE_COMMIT"]
        if url.endswith("/wf-linux-arm64.tar.gz"):
            assert f"/azure-rca-{commit}/" in url
            shutil.copyfile(fixture / "wf.tgz", destination)
        else:
            assert f"/{commit}/" in url
            shutil.copyfile(root / url.split(f"/{commit}/", 1)[1], destination)
        return 0
    assert command == "docker"
    if args[:2] == ["volume", "create"]:
        (fixture / args[2]).mkdir(exist_ok=True)
        return 0
    if args[:2] == ["volume", "inspect"]:
        print(fixture / "clis")
        return 0

    project = args[4]
    assert project in PROJECTS
    verb = args[9]
    if verb == "config":
        render_env = dict(os.environ)
        render_env.pop("DOCKER_CONFIG", None)
        rendered = subprocess.check_output(
            [os.environ["REAL_DOCKER"], *args[:9], "config", "--format", "json"],
            env=render_env, text=True,
        )
        config = json.loads(rendered)
        services = config["services"]
        if project == PROJECTS[0]:
            bundles = IMAGES - {"t3-serve", "orca-serve", "mla-map", "rca-exec"}
            assert config["volumes"]["workspace"]["name"] == "agent-workspace"
            assert config["volumes"]["clis"]["name"] == "clis"
        else:
            bundles = {project.removeprefix("mla-azure-") + "-serve"}
        apps = [service for name, service in services.items() if name != "tailscale"]
        assert {app["image"].rsplit("/", 1)[1].split(":")[0] for app in apps} == bundles
        assert all(app["image"].endswith(":sha-" + os.environ["SOURCE_COMMIT"][:8]) for app in apps)
        assert all(app["healthcheck"] for app in apps)
        assert all(not service.get("ports") for service in services.values())
        assert services["tailscale"]["environment"]["TS_HOSTNAME"] == project
        tun = services["tailscale"]["devices"][0]
        assert tun["source"] == tun["target"] == "/dev/net/tun"
        print("\n".join(services))
        return 0

    with (fixture / "events").open("a") as out:
        print(project, verb, Path(args[2]).parent.name, *args[10:], file=out)
    if verb == "exec":
        if args[-3:] == ["tailscale", "status", "--json"]:
            print('{"Self":{"DNSName":"mla-azure-rca.example.ts.net."}}')
        else:
            assert args[-3:-1] == ["mint", "--label"]
            print(json.dumps({"token": "fixture-" + args[-1]}))
    if verb == "up":
        assert "--wait" in args and args[-2:] == ["--pull", "never"]
        if project != PROJECTS[0]:
            dotenv = Path(args[2]).read_text()
            assert f"RCA_BEARER=fixture-azure-{project.rsplit('-', 1)[1]}" in dotenv
            assert "RCA_URL=http://mla-azure-rca.example.ts.net:8787" in dotenv
        if project == os.getenv("FAIL_PROJECT") and args[2] != os.getenv("PREVIOUS_ENV"):
            return 1
    return 0


def main():
    image_map = json.loads((ROOT / ".github/image-maps/azure-rca.json").read_text())
    assert {name for name, value in image_map.items() if value is not False} == IMAGES
    assert image_map.keys() == json.loads((ROOT / ".github/image-maps/default.json").read_text()).keys()
    with tempfile.TemporaryDirectory() as work:
        fixture = Path(work)
        shims = fixture / "bin"
        shims.mkdir()
        shim = shims / "command"
        shim.write_text(f"#!{sys.executable}\n" + Path(__file__).read_text())
        shim.chmod(0o700)
        for command in ("curl", "docker", "cloud-init"):
            (shims / command).symlink_to(shim)
        if sys.platform == "darwin":
            (shims / "mv").symlink_to(shutil.which("gmv"))
        state = fixture / "state"
        env = {
            **os.environ,
            "PATH": f"{shims}:{os.environ['PATH']}",
            "FIXTURE_DIR": work,
            "REPO_ROOT": str(ROOT),
            "REAL_DOCKER": shutil.which("docker"),
            "RCA_DEPLOY_STATE_DIR": str(state),
            "RCA_ENV_B64": b64encode(b"TS_VM_AUTH_KEY=fixture\nCHAT_AGENT_API_SECRET=fixture\nTELEGRAM_BOT_TOKEN=fixture\n").decode(),
            "DOCKER_CONFIG_B64": b64encode(b'{"auths":{}}').decode(),
        }

        def deploy(revision, fail="", previous_env="", invalid_checksum=False):
            binary = f"#!/bin/sh\necho {revision}\n".encode()
            archive = fixture / "wf.tgz"
            with tarfile.open(archive, "w:gz") as payload:
                entry = tarfile.TarInfo("wf")
                entry.mode, entry.size = 0o755, len(binary)
                payload.addfile(entry, io.BytesIO(binary))
            checksum = sha256(archive.read_bytes()).hexdigest()
            result = subprocess.run(
                ["bash", ROOT / "clis/deploy/azure/release.sh"],
                env={
                    **env, "SOURCE_COMMIT": revision * 40, "FAIL_PROJECT": fail,
                    "PREVIOUS_ENV": previous_env, "WF_SHA256": "0" * 64 if invalid_checksum else checksum,
                },
                capture_output=True, text=True,
            )
            if result.returncode and not (fail or invalid_checksum):
                raise AssertionError(result.stdout + result.stderr)
            if invalid_checksum:
                assert "archive checksum differs" in result.stderr, result.stdout + result.stderr
            assert result.returncode == int(bool(fail or invalid_checksum)), result
            assert "fixture-azure-" not in result.stdout + result.stderr
            return checksum

        deploy("0", invalid_checksum=True)
        assert not (state / "current").exists()
        assert " up " not in (fixture / "events").read_text()
        first = deploy("a")
        active = (state / "current").resolve()
        clis = fixture / "clis/current"
        assert clis.readlink().name == first
        assert stat.S_IMODE((active / "compose.env").stat().st_mode) == 0o600
        assert not (active / "docker").exists()
        (fixture / "agent-workspace/state").write_text("retained")
        deploy("b", PROJECTS[-1], str(active / "compose.env"))
        assert (state / "current").resolve() == active
        assert clis.readlink().name == first
        events = (fixture / "events").read_text()
        assert [line.split()[:3] for line in events.splitlines()[-3:]] == [
            [project, "up", active.name] for project in PROJECTS
        ]
        second = deploy("c")
        assert clis.readlink().name == second
        assert (state / "current").resolve() != active
        assert (fixture / "agent-workspace/state").read_text() == "retained"
        assert (fixture / "events").read_text().count("bearers mint") == 2
    print("Validated the Compose graph, checksum rejection, first boot, rollback and update.")


if Path(sys.argv[0]).name in {"curl", "docker", "cloud-init"}:
    sys.exit(fake_command(Path(sys.argv[0]).name, sys.argv[1:]))
else:
    main()
