import os
import re
import secrets
import select
import signal
import subprocess
import sys
import time
from contextlib import contextmanager

IFCONFIG = "/sbin/ifconfig"
PFCTL = "/sbin/pfctl"
LOOPBACK = "127.0.0.1"
LEASE_SECONDS = 1800


def command(*args, rule=None):
    completed = subprocess.run(args, input=rule, text=True, capture_output=True, timeout=10)
    if completed.returncode:
        raise ValueError(f"{args[0]} failed: {completed.stderr.strip()}")
    return completed.stdout + completed.stderr


def read_line(stream, deadline):
    fd = stream.fileno()
    data = bytearray()
    while len(data) < 128:
        if not select.select([fd], [], [], max(0, deadline - time.monotonic()))[0]:
            raise TimeoutError("Transparent loopback lease timed out")
        char = os.read(fd, 1)
        if char in (b"", b"\n"):
            return data.decode("ascii") if char else ""
        data.extend(char)
    raise ValueError("Invalid transparent loopback lease message")


def free_alias():
    used = set(re.findall(r"^\s*inet (\S+)", command(IFCONFIG, "lo0"), re.MULTILINE))
    while True:
        alias = f"127.127.{secrets.randbelow(256)}.{secrets.randbelow(254) + 1}"
        if alias not in used:
            return alias


def rule_for(message):
    origin, target = map(int, message.split())
    if not (1024 <= origin <= 65535 and 1024 <= target <= 65535 and origin != target):
        raise ValueError("Redirect requires two distinct unprivileged ports")
    return (f"rdr pass on lo0 inet proto tcp from {LOOPBACK} to {LOOPBACK} port {origin} "
            f"-> {LOOPBACK} port {target}\n")


def terminate(_signum, _frame):
    raise SystemExit(1)


def serve():
    if sys.platform != "darwin" or os.geteuid() != 0:
        raise ValueError("The transparent loopback lease requires macOS administrator access")
    for signum in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(signum, terminate)
    timeout = int(sys.argv[1]) if len(sys.argv) > 1 else LEASE_SECONDS
    if not 1 <= timeout <= LEASE_SECONDS:
        raise ValueError("Invalid transparent loopback timeout")
    deadline = time.monotonic() + timeout
    anchor = f"com.apple/mimic-loopback-{secrets.token_hex(12)}"
    alias = free_alias()
    command(IFCONFIG, "lo0", "inet", alias, "netmask", "255.255.255.255", "alias")
    try:
        print(alias, flush=True)
        request = read_line(sys.stdin, deadline)
        if not request:
            return
        rule = rule_for(request)
        result = command(PFCTL, "-E")
        token = re.search(r"Token\s*:\s*(\d+)", result)
        if token is None:
            raise ValueError(f"PF did not report its enable token: {result.strip()}")
        try:
            try:
                command(PFCTL, "-a", anchor, "-f", "-", rule=rule)
                print("active", flush=True)
                read_line(sys.stdin, deadline)
            finally:
                command(PFCTL, "-a", anchor, "-F", "nat")
        finally:
            command(PFCTL, "-X", token[1])
    finally:
        command(IFCONFIG, "lo0", "inet", alias, "-alias")


class Lease:
    def __init__(self, process):
        self.process = process
        self.source = self.receive()

    def receive(self):
        message = read_line(self.process.stdout, time.monotonic() + 30)
        if not message:
            raise ValueError("Transparent loopback helper could not start. Run sudo -v in this Terminal first")
        return message

    def redirect(self, original_port, target_port):
        self.process.stdin.write(f"{original_port} {target_port}\n".encode("ascii"))
        self.process.stdin.flush()
        if self.receive() != "active":
            raise ValueError("Transparent loopback redirect did not start")

    def check(self):
        if self.process.poll() is not None:
            raise ValueError("Transparent loopback lease ended during the journey")


@contextmanager
def lease(source, timeout=LEASE_SECONDS):
    with subprocess.Popen(["/usr/bin/sudo", "-n", "/usr/bin/python3", "-I", "-c", source, str(timeout)],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
        active = None
        try:
            active = Lease(process)
            yield active
        finally:
            try:
                process.stdin.close()
            except BrokenPipeError:
                pass
            if process.wait(timeout=35) and active is not None:
                raise ValueError("Transparent loopback lease did not exit cleanly")


if __name__ == "__main__":
    try:
        serve()
    except (OSError, TimeoutError, ValueError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
