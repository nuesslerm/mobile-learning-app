#!/usr/bin/env python3
import json
import os
import subprocess
import sys
import time
from pathlib import Path

def main():
    directory = Path(os.environ["WF_CONDUCTOR_SESSION"])
    line = sys.stdin.buffer.readline(65537)
    if not line.endswith(b"\n") or json.loads(line).get("protocol") != "native-server-bootstrap-v1":
        return 2
    if os.environ["WF_CONDUCTOR_MODE"] == "reference":
        native = Path(__file__).with_name("conductor-native-server")
        with subprocess.Popen([native], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
            child.stdin.write(line)
            child.stdin.close()
            del line
            for message in child.stdout:
                if message.startswith(b"NATIVE_SERVER_PORT="):
                    port = int(message.split(b"=", 1)[1])
                    (directory / "native-port").write_text(str(port))
                    if os.environ.get("WF_CONDUCTOR_RECORD") == "1":
                        deadline = time.monotonic() + 35
                        proxy = directory / "record-port"
                        while not proxy.is_file() and time.monotonic() < deadline:
                            time.sleep(0.05)
                        port = int(proxy.read_text())
                    print(f"NATIVE_SERVER_PORT={port}", flush=True)
                elif message.strip() == b"NATIVE_SERVER_MIGRATING_DATABASE":
                    print("NATIVE_SERVER_MIGRATING_DATABASE", flush=True)
            return child.wait()
    else:
        del line
        print(f"NATIVE_SERVER_PORT={int(os.environ['WF_CONDUCTOR_PORT'])}", flush=True)
        sys.stdin.close()
        while os.getppid() != 1:
            time.sleep(1)
    return 0

if __name__ == "__main__":
    sys.exit(main())
