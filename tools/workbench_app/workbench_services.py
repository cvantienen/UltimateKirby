"""Start and reap local services with the Workbench window."""
from contextlib import contextmanager
import http.client
import socket
import subprocess
import sys
import time

import tool_paths


@contextmanager
def documentation():
    root = tool_paths.project_root()
    python = root / '.venv-docs/bin/python'
    config = root / 'docs/mkdocs.yml'
    child = None
    url = None
    try:
        try:
            if config.is_file():
                with socket.socket() as probe:
                    probe.bind(('127.0.0.1', 0))
                    port = probe.getsockname()[1]
                address = f'127.0.0.1:{port}'
                child = subprocess.Popen([str(python) if python.is_file() else sys.executable,
                    '-m', 'mkdocs', 'serve', '-f', str(config), '-a', address, '--no-livereload'],
                    cwd=root, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
                deadline = time.monotonic() + 12
                while child.poll() is None and time.monotonic() < deadline:
                    connection = http.client.HTTPConnection(address, timeout=.4)
                    try:
                        connection.request('GET', '/')
                        if connection.getresponse().status == 200 and child.poll() is None:
                            url = f'http://{address}/'
                            break
                    except (OSError, http.client.HTTPException):
                        pass
                    finally:
                        connection.close()
                    time.sleep(.1)
        except OSError:
            print('Docs unavailable: check the local MkDocs environment.')
        yield url
    finally:
        if child and child.poll() is None:
            child.terminate()
            try:
                child.wait(timeout=4)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()
