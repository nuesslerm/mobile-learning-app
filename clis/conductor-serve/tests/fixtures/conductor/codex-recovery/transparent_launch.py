"""Insert the disposable outage relay after transparent routing."""
import os
from pathlib import Path
import runpy
import sys

from outage_relay import outage_connection

binary, launcher, evidence, provider = sys.argv[1:5]
args = sys.argv[5:]
binary, launcher, evidence = Path(binary), Path(launcher), Path(evidence)
profile = launcher.parent.parent / "conductor"
files = ("profile.py", "patch.cjs", "offscreen-errors.cjs", "native.py")
os.environ["WF_MIMIC_PF_LEASE_SOURCE"] = launcher.with_name("pf_lease.py").read_text()
sys.argv = [str(launcher), str(binary.with_name("wf")), str(binary),
            *((profile / name).read_text() for name in files), *args]
main = runpy.run_path(str(launcher))["main"]
original = main.__globals__["transparent_lease"]


def transparent_lease(stack):
    transport = original(stack)
    redirect = transport.redirect

    def redirect_with_outage(origin, target):
        relay = stack.enter_context(outage_connection(target, evidence, Path(provider) if provider else None))
        redirect(origin, relay)

    transport.redirect = redirect_with_outage
    return transport


main.__globals__["transparent_lease"] = transparent_lease
raise SystemExit(main())
