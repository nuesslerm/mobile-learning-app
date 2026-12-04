"""Record or replay a disposable fixture HTTP endpoint and check its result."""

import contextlib
import json
import subprocess
import time


@contextlib.contextmanager
def proxy(mode, output, upstream, name, *, mask=None):
    ready = output / f"{mode}-{name}-http-ready.json"
    cassette = output / f"{name}-http-cassette"
    command = ["wf-mimic", "mimic", "proxy", "record", "--set", cassette, "--upstream", upstream]
    if mode == "replay":
        command = ["wf-mimic", "mimic", "proxy", "replay", cassette, "--fail-fast"]
    if mask:
        command.extend(["--mask", mask])
    command.extend(["--listen", "127.0.0.1:0", "--ready", ready])
    with subprocess.Popen(command, stdout=subprocess.PIPE) as proxy:
        try:
            deadline = time.monotonic() + 15
            while not ready.is_file():
                if proxy.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError(f"The {name} HTTP fixture proxy did not start")
                time.sleep(0.05)
            yield "http://" + json.loads(ready.read_text())["listen"]
        finally:
            if proxy.poll() is None:
                proxy.terminate()
            try:
                stdout, _ = proxy.communicate(timeout=15)
            except subprocess.TimeoutExpired:
                proxy.kill()
                proxy.communicate()
                raise
            if stdout:
                summary = json.loads(stdout)
                fields = ("ok", "http", "mismatch_count", "upstream_connections")
                (output / f"{mode}-{name}-http-proof.json").write_text(json.dumps({
                    key: summary[key] for key in fields if key in summary
                }) + "\n")


def verify(mode, output, name):
    proof = json.loads((output / f"{mode}-{name}-http-proof.json").read_text())
    observed = proof["http"] if mode == "reference" else proof["http"]["matched"]
    if not proof["ok"] or not observed:
        raise ValueError(f"{name} HTTP {mode} did not serve its recorded exchanges")
    if mode == "replay" and (proof["mismatch_count"] or proof["upstream_connections"]):
        raise ValueError(f"{name} HTTP replay had mismatches or contacted an upstream")
    if mode == "reference":
        subprocess.run(["wf", "mimic", "verify", output / f"{name}-http-cassette", "--files"], check=True)
    return proof
