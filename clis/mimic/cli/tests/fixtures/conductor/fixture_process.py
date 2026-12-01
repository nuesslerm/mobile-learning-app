import subprocess


def run_fixture(command, *, timeout, **options):
    with subprocess.Popen(command, **options) as child:
        try:
            return subprocess.CompletedProcess(command, child.wait(timeout=timeout))
        except BaseException:
            if child.poll() is None:
                child.terminate()
                try:
                    # The launcher must reap its process groups before the profile is removed.
                    child.wait(timeout=30)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
            raise
