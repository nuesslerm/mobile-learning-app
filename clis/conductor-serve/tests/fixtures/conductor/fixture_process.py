from contextlib import contextmanager
import errno
import subprocess
import tempfile
import time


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


@contextmanager
def fixture_directory(**options):
    directory = tempfile.TemporaryDirectory(**options)
    try:
        yield directory.name
    finally:
        for attempt in range(4):
            try:
                directory.cleanup()
                break
            except OSError as error:
                if error.errno != errno.ENOTEMPTY or attempt == 3:
                    raise
                time.sleep(0.1)
