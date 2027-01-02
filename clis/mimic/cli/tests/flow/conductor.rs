use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

const BOOTSTRAP: &str = "{\"protocol\":\"native-server-bootstrap-v1\",\"bearer\":\"fixture-canary\"}\n";

#[test]
fn conductor_reference_forwards_bootstrap_only_to_the_native_server() {
    // Given a disposable native server that checks the bootstrap sent on stdin.
    let fixture = tempfile::tempdir().unwrap();
    let native = fixture.path().join("conductor-native-server");
    std::fs::write(&native, "#!/usr/bin/env python3\nimport json, sys\nmsg = json.load(sys.stdin)\nassert msg['bearer'] == 'fixture-canary'\nprint('NATIVE_SERVER_MIGRATING_DATABASE')\nprint('NATIVE_SERVER_PORT=24832')\nprint('discard fixture-canary')\n").unwrap();
    std::fs::set_permissions(&native, std::fs::Permissions::from_mode(0o700)).unwrap();
    let bridge = bridge(fixture.path());

    // When the renderer starts the reference mode.
    let mut child = Command::new("python3").arg(bridge)
        .env("WF_CONDUCTOR_MODE", "reference").env("WF_CONDUCTOR_SESSION", fixture.path())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.take().unwrap().write_all(BOOTSTRAP.as_bytes()).unwrap();
    let result = child.wait_with_output().unwrap();

    // Then readiness reaches the renderer and the bearer never enters the reported port or bridge output.
    assert!(result.status.success());
    assert_eq!(result.stdout, b"NATIVE_SERVER_MIGRATING_DATABASE\nNATIVE_SERVER_PORT=24832\n");
    assert!(result.stderr.is_empty());
    assert_eq!(std::fs::read_to_string(fixture.path().join("native-port")).unwrap(), "24832");
}

#[test]
fn conductor_replay_and_mapper_report_the_candidate_port_without_starting_native() {
    // Given a copied bundle without a native server.
    let fixture = tempfile::tempdir().unwrap();
    let bridge = bridge(fixture.path());
    for mode in ["replay", "mapper"] {
        // When the renderer sends its bootstrap in each candidate mode.
        let mut child = Command::new("python3").arg(&bridge)
            .env("WF_CONDUCTOR_MODE", mode).env("WF_CONDUCTOR_SESSION", fixture.path())
            .env("WF_CONDUCTOR_PORT", "43917").stdin(Stdio::piped()).stdout(Stdio::piped())
            .spawn().unwrap();
        child.stdin.take().unwrap().write_all(BOOTSTRAP.as_bytes()).unwrap();
        let mut response = String::new();
        let read = BufReader::new(child.stdout.take().unwrap()).read_line(&mut response);
        child.kill().unwrap();
        child.wait().unwrap();

        // Then it sees the supplied port without a vendor native process or bootstrap values.
        assert!(read.unwrap() > 0);
        assert_eq!(response, "NATIVE_SERVER_PORT=43917\n");
        assert!(!fixture.path().join("native-port").exists());
    }
}

#[test]
fn conductor_offscreen_launch_disables_the_gpu_shader_disk_cache() {
    // Given a prepared profile and a fake Electron process that records its launch arguments.
    let fixture = tempfile::tempdir().unwrap();
    let launcher = fixture.path().join("launcher.py");
    std::fs::write(&launcher, include_str!("../../src/infrastructure/verbs/electron/launcher.py")).unwrap();
    let result = Command::new("python3")
        .args(["-c", r#"
import argparse
import json
import os
import runpy
import sys
from contextlib import contextmanager
from pathlib import Path
from unittest.mock import Mock, patch

root = Path(sys.argv[1])
root.chmod(0o700)
launcher = sys.argv[2]
sys.argv = [launcher, "wf", "wf-mimic", sys.argv[3], "", "", ""]
run = runpy.run_path(launcher)["run"]
config = run.__globals__
(root / "fixture.json").write_text(json.dumps({
    "version": config["profile"].VERSION, "pin": config["profile"].PIN, "offscreenFixture": True,
    "offscreenFatalExit": True, "offscreenFocusGuard": True,
}))
script = root / "journey.lua"
script.touch()
manifest = root / "fixture.json"
current = manifest.read_text()
legacy = json.loads(current)
del legacy["offscreenFatalExit"]
manifest.write_text(json.dumps(legacy))
try:
    run(argparse.Namespace(mode="reference", root=root, journey_driver=None, set=None, listener=None, record_set=None,
        reply_path=None, mask=None, account_listener=None, offscreen=True, startup_link=None,
        settle_ms=None, transparent=False))
except ValueError as error:
    assert str(error) == "Reprepare the fixture to enable non-interactive offscreen error handling"
else:
    raise AssertionError("A legacy offscreen fixture could display a native dialog")
manifest.write_text(current)
startup_link = "conductor://workspace?id=00000000-0000-4000-8000-000000000001&session=00000000-0000-4000-8000-000000000002"
for offscreen in (True, False):
    args = argparse.Namespace(mode="reference", root=root, script=script,
        out=root / "report", offscreen=offscreen, set=None, listener=None,
        record_set=None, reply_path=None, mask=None, account_listener=None,
        prepare_js=None, publish=False, journey_driver=None, startup_link=startup_link,
        settle_ms=None, transparent=False)
    process = Mock(side_effect=RuntimeError("captured launch"))
    with patch.dict(os.environ, {"WF_JOURNEY_PLANNER": "/synthetic/planner.sock"}), patch.dict(
            config, {"checked": lambda _: None, "process": process}):
        try:
            run(args)
        except RuntimeError as error:
            assert str(error) == "captured launch", error
        launch, env = process.call_args.args
        assert launch[-1] == startup_link, launch
        assert "WF_JOURNEY_PLANNER" not in env
        assert ("--disable-gpu-shader-disk-cache" in launch) == offscreen, launch
        assert ("WF_CONDUCTOR_OFFSCREEN_PROOF" in env) == offscreen
        assert ("WF_CONDUCTOR_OFFSCREEN_ERROR" in env) == offscreen

args.offscreen = True
args.startup_link = "file:///synthetic/file"
try:
    run(args)
except ValueError as error:
    assert str(error) == "Use a Conductor workspace chat link"
else:
    raise AssertionError("The launcher accepted a non-Conductor link")

args.startup_link = startup_link
manifest.write_text(json.dumps({key: value for key, value in json.loads(current).items() if key != "offscreenFocusGuard"}))
try:
    run(args)
except ValueError as error:
    assert str(error) == "Reprepare the fixture to keep startup links offscreen"
else:
    raise AssertionError("The legacy fixture could show its window on a startup link")
manifest.write_text(current)
args.startup_link = None

@contextmanager
def process(_launch, env, graceful):
    assert graceful
    yield Mock()
    Path(env["WF_CONDUCTOR_OFFSCREEN_ERROR"]).write_text("Fixture startup failed (ECONNREFUSED)")

# A browser process can return before Electron completes teardown.
args.offscreen = True
with patch.dict(config, {"checked": lambda _: None, "process": process,
                         "browser_journey": lambda *args: ("", 1, None)}):
    try:
        run(args)
    except ValueError as error:
        assert str(error) == "Fixture startup failed (ECONNREFUSED)"
    else:
        raise AssertionError("The launcher's CDP error masked Electron's failure receipt")
"#])
        .arg(fixture.path())
        .arg(launcher)
        .arg(include_str!("../../src/infrastructure/conductor/profile.py"))
        .output()
        .unwrap();

    // When the launcher prepares the offscreen and visible invocations, then only the
    // offscreen invocation disables Chromium's shader cache before starting Electron.
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn conductor_journey_requires_a_clean_electron_shutdown() {
    // Given a completed browser journey and simulated Electron exit statuses.
    let result = Command::new("python3")
        .args(["-c", r#"
import os
import signal
import subprocess
import sys
from unittest.mock import Mock, patch

launcher = sys.argv[1]
sys.argv = ["launcher.py", "wf", "wf-mimic", sys.argv[2], "", "", ""]
module = {"__name__": "conductor_launcher_test"}
exec(launcher, module)
process = module["process"]

cases = (
    (None, -signal.SIGBUS, False),
    (None, -signal.SIGTERM, True),
    (-signal.SIGTERM, -signal.SIGTERM, False),
    (73, 73, False),
    (0, 0, True),
)
for before_shutdown, after_shutdown, clean in cases:
    child = Mock(pid=99999)
    child.poll.return_value = before_shutdown
    child.wait.return_value = after_shutdown
    child.returncode = after_shutdown
    with patch.object(subprocess, "Popen", return_value=child), patch.object(os, "killpg", side_effect=ProcessLookupError):
        try:
            with process(["conductor-fixture"], {}, graceful=True):
                pass
        except ValueError as error:
            assert not clean and str(after_shutdown) in str(error), error
        else:
            assert clean, f"Reported success for Electron exit {after_shutdown}"
"#])
        .arg(include_str!("../../src/infrastructure/verbs/electron/launcher.py"))
        .arg(include_str!("../../src/infrastructure/conductor/profile.py"))
        .output()
        .unwrap();

    // When the fixture shuts down, then a crash invalidates the otherwise successful journey.
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn conductor_preparation_waits_for_a_slow_browser_attach() {
    let result = Command::new("python3")
        .args(["-c", r#"
import io
import json
import sys
from unittest.mock import Mock

launcher = sys.argv[1]
sys.argv = ["launcher.py", "wf", "wf-mimic", sys.argv[2], "", "", ""]
module = {"__name__": "conductor_launcher_test"}
exec(launcher, module)

class FixtureOpener:
    def __init__(self):
        self.methods = []

    def open(self, request, timeout):
        method = json.loads(request.data)["method"]
        self.methods.append(method)
        if method == "open" and timeout < 10:
            raise TimeoutError("simulated slow CDP attach")
        return io.BytesIO(b'{"ok":true,"result":{"result":"true"}}')

app = Mock()
app.poll.return_value = None
opener = FixtureOpener()
module["prepare_renderer"](app, "http://127.0.0.1:8000", "http://127.0.0.1:8001", "true", opener)
assert opener.methods == ["open", "eval"], opener.methods
"#])
        .arg(include_str!("../../src/infrastructure/verbs/electron/launcher.py"))
        .arg(include_str!("../../src/infrastructure/conductor/profile.py"))
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn conductor_transparent_recording_preserves_the_native_endpoint() {
    // Given a native companion and a recorder that announce different ports.
    let result = Command::new("python3")
        .args(["-c", r#"
from contextlib import ExitStack, contextmanager
from pathlib import Path
import sys
import tempfile
from unittest.mock import Mock

source = sys.argv[1]
sys.argv = ["launcher.py", "wf", "wf-mimic", sys.argv[2], "", "", ""]
module = {"__name__": "launcher_test"}
exec(source, module)

with tempfile.TemporaryDirectory() as directory, ExitStack() as stack:
    root = Path(directory)
    (root / "native-port").write_text("49161")
    record = Mock()
    record.poll.return_value = None
    native = Mock()
    native.poll.return_value = None
    transport = Mock(source="127.127.1.1")
    fake = Mock()

    @contextmanager
    def process(command, _env, **_options):
        fake(command)
        (root / "record-ready").write_text('{"listen":"127.0.0.1:49162"}')
        yield record

    module["process"] = process
    # When the recorder starts under the transparent lease.
    module["start_recorder"](native, stack, {}, root, root / "cassette", "", False, transport)

    # Then only the readiness barrier is released and the original port reaches Electron.
    assert (root / "record-port").read_text() == "49161"
    transport.redirect.assert_called_once_with(49161, 49162)
    command = fake.call_args.args[0]
    assert command[command.index("--upstream-source") + 1] == "127.127.1.1"
"#])
        .arg(include_str!("../../src/infrastructure/verbs/electron/launcher.py"))
        .arg(include_str!("../../src/infrastructure/conductor/profile.py"))
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn transparent_lease_uses_the_installed_helper_without_prompting() {
    let result = Command::new("python3")
        .args(["-c", r#"
import io
import sys
from unittest.mock import MagicMock, patch

# Given that the Mac administrator has installed the loopback helper.
module = {"__name__": "lease_test"}
exec(sys.argv[1], module)
helper = "/Library/PrivilegedHelperTools/wf-mimic-loopback.py"
worker = MagicMock(stdin=io.BytesIO())
worker.wait.return_value = 0

# When a transparent run opens a lease from a background process.
with patch.object(module["os"].path, "isfile", side_effect=lambda path: path == helper), \
        patch.object(module["subprocess"], "Popen") as launch, \
        patch.dict(module, {"read_line": lambda *_: "127.127.1.1"}):
    launch.return_value.__enter__.return_value = worker
    with module["lease"]() as lease:
        assert lease.source == "127.127.1.1"

# Then it invokes only the installed helper with noninteractive authorization and closes its pipe.
assert launch.call_args.args[0] == [
    "/usr/bin/sudo", "-n", "-k", "/usr/bin/python3", "-I", helper,
], launch.call_args.args[0][:5]
assert worker.stdin.closed

# Given that the helper has not been installed, a run reports the setup command before invoking sudo.
with patch.object(module["os"].path, "isfile", return_value=False), \
        patch.object(module["subprocess"], "Popen") as launch:
    try:
        with module["lease"]():
            raise AssertionError("A transparent lease started without the installed helper")
    except ValueError as error:
        assert "wf mimic conductor setup-transparent" in str(error), error
    launch.assert_not_called()
"#])
        .arg(include_str!("../../src/infrastructure/verbs/electron/pf_lease.py"))
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn the_transparent_lease_restores_its_own_network_changes_after_worker_loss() {
    // Given a lease that owns one loopback alias and one packet-filter anchor.
    let result = Command::new("python3")
        .args(["-c", r#"
from contextlib import redirect_stdout
import io
import sys
from unittest.mock import patch

source = sys.argv[1]
module = {"__name__": "lease_test"}
exec(source, module)

for disruption in ("eof", "timeout", "install failure"):
    calls = []

    def command(*args, rule=None):
        calls.append((args, rule))
        if args == ("/sbin/pfctl", "-E"):
            return "Token : 42"
        if disruption == "install failure" and args[-2:] == ("-f", "-"):
            raise ValueError("PF rejected the redirect")
        return ""

    def wait_for_worker(_stream, _deadline):
        if not any(args[-2:] == ("-f", "-") for args, _ in calls):
            return "49161 49162"
        if disruption == "timeout":
            raise TimeoutError("lease expired")
        return ""

    # When the worker pipe closes, the lease expires, or installation fails partway through.
    with patch.dict(module, {"command": command, "read_line": wait_for_worker,
                             "free_alias": lambda: "127.127.1.1"}), patch.multiple(
            sys, platform="darwin", argv=["lease", "1"]), patch.object(
            module["os"], "geteuid", return_value=0), patch.object(
            module["signal"], "signal"), redirect_stdout(io.StringIO()) as output:
        try:
            module["serve"]()
        except (ValueError, TimeoutError):
            assert disruption != "eof"
        else:
            assert disruption == "eof"

    # Then only this lease's anchor, enable reference and alias are released.
    install, rule = calls[2]
    assert install[0:2] == ("/sbin/pfctl", "-a")
    assert install[2].startswith("com.apple/mimic-loopback-")
    assert rule == "rdr pass on lo0 inet proto tcp from 127.0.0.1 to 127.0.0.1 port 49161 -> 127.0.0.1 port 49162\n"
    assert calls[3:] == [
        (("/sbin/pfctl", "-a", install[2], "-F", "nat"), None),
        (("/sbin/pfctl", "-X", "42"), None),
        (("/sbin/ifconfig", "lo0", "inet", "127.127.1.1", "-alias"), None),
    ]
    assert ("active" in output.getvalue()) == (disruption != "install failure")
"#])
        .arg(include_str!("../../src/infrastructure/verbs/electron/pf_lease.py"))
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn conductor_fixture_timeout_waits_for_launcher_cleanup() {
    let result = Command::new("python3")
        .args(["-c", r#"
import subprocess
import sys
from unittest.mock import call, MagicMock, patch

module = {}
exec(sys.argv[1], module)
child = MagicMock()
child.__enter__.return_value = child
child.poll.return_value = None
timeout = subprocess.TimeoutExpired(["wf"], 1)
child.wait.side_effect = [timeout, 143]
with patch.object(subprocess, "Popen", return_value=child):
    try:
        module["run_fixture"](["wf"], timeout=1)
    except subprocess.TimeoutExpired as error:
        assert error is timeout
    else:
        raise AssertionError("Expected the original timeout")
assert child.method_calls == [call.wait(timeout=1), call.poll(),
                              call.terminate(), call.wait(timeout=30)]
"#])
        .arg(include_str!("../../../../conductor-serve/tests/fixtures/conductor/fixture_process.py"))
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

fn bridge(directory: &std::path::Path) -> std::path::PathBuf {
    let script = directory.join("wf-conductor-native");
    std::fs::write(&script, include_str!("../../src/infrastructure/conductor/native.py")).unwrap();
    script
}

#[test]
fn electron_teardown_reaps_a_listener_after_the_group_leader_exits() {
    // Given a worker whose helper ignores SIGTERM and outlives its parent.
    let fixture = tempfile::tempdir().unwrap();
    let launcher = fixture.path().join("launcher.py");
    std::fs::write(&launcher, include_str!("../../src/infrastructure/verbs/electron/launcher.py")).unwrap();
    let result = Command::new("python3")
        .args(["-c", r#"
import os
from pathlib import Path
import runpy
import signal
import socket
import sys
import time

root = Path(sys.argv[1])
launcher = sys.argv[2]
sys.argv = [launcher, "wf", "wf-mimic", "", "", "", ""]
process = runpy.run_path(launcher)["process"]
ready = root / "port"
helper = '''
import pathlib, signal, socket, sys, time
signal.signal(signal.SIGTERM, signal.SIG_IGN)
with socket.socket() as listener:
    listener.bind(("127.0.0.1", 0))
    listener.listen()
    pathlib.Path(sys.argv[1]).write_text(str(listener.getsockname()[1]))
    time.sleep(20)
'''
leader = '''
import pathlib, subprocess, sys, time
subprocess.Popen([sys.executable, "-c", sys.argv[1], sys.argv[2]])
deadline = time.monotonic() + 5
while not pathlib.Path(sys.argv[2]).exists():
    if time.monotonic() >= deadline:
        raise SystemExit(1)
    time.sleep(.01)
'''

pgid = None
try:
    # When the runner tears down the group after the leader has exited.
    with process([sys.executable, "-c", leader, helper, ready], os.environ) as child:
        pgid = child.pid
        assert child.wait(timeout=6) == 0
        port = int(ready.read_text())
        with socket.create_connection(("127.0.0.1", port), timeout=.5):
            pass
    # Then the orphaned helper's listener is gone.
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=.5):
            raise AssertionError("a fixture helper still owns its listener after teardown")
    except ConnectionRefusedError:
        pass
finally:
    if pgid is not None:
        try:
            os.killpg(pgid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
"#])
        .arg(fixture.path()).arg(launcher).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn electron_checkpoint_contract_round_trips_state_and_checks_routes() {
    // Given a versioned fixture adapter and a recorded semantic route.
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/electron/checkpoints_test.py");

    // When the checkpoint contract tests restore it, then only the expected state and inputs are applied.
    let output = Command::new("python3").arg("-B").arg(script).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn given_transparent_setup_when_the_rule_is_installed_then_the_trace_names_the_exact_grant() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/infrastructure/verbs/electron/pf_lease.py");
    let script = r#"
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json, os, runpy, sys
from unittest.mock import patch

install = runpy.run_path(sys.argv[1])["install"]
out, trace = StringIO(), StringIO()
written = []
def install_file(path, data, mode, check=None):
    if check:
        assert "NOPASSWD" not in trace.getvalue()
    written.append((path, mode, check))
with patch.dict(install.__globals__, {"install_file": install_file}), \
     patch.dict(os.environ, {"SUDO_USER": "fixture"}), patch.object(os, "geteuid", return_value=0), \
     patch.object(sys, "platform", "darwin"), redirect_stdout(out), redirect_stderr(trace):
    install(b"fixture")
assert [item[1] for item in written] == [0o644, 0o440]
assert written[1][2] == ("/usr/sbin/visudo", "-cf")
assert "Validated and installed /private/etc/sudoers.d/wf-mimic-loopback" in trace.getvalue()
assert "fixture ALL=(root) NOPASSWD: /usr/bin/python3 -I /Library/PrivilegedHelperTools/wf-mimic-loopback.py" in trace.getvalue()
assert json.loads(out.getvalue())["ok"]
"#;
    let result = std::process::Command::new("python3")
        .args(["-I", "-B", "-c", script])
        .arg(source)
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}
