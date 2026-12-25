"""Isolated loopback browser fixture; no user state, Switch access, builds or uploads."""
import contextlib
import os
from pathlib import Path
import sys
import tempfile
import threading
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(TOOLS))


def main():
    scratch = Path.cwd() / '.workbench-preview'
    scratch.mkdir(exist_ok=True)
    try:
        with tempfile.TemporaryDirectory(prefix='browser-', dir=scratch) as directory:
            root = Path(directory)
            project = root / 'project'
            project.mkdir()
            import workbench
            import workbench_gui as gui
            from workbench_history import History
            server_type = gui.ThreadingHTTPServer
            timers = []
            def server(*args, **kwargs):
                instance = server_type(*args, **kwargs)
                timer = threading.Timer(180, instance.shutdown)
                timer.daemon = True
                timers.append(timer)
                timer.start()
                return instance
            def forbidden(*args, **kwargs):
                raise RuntimeError('Browser fixture: device connections, builds and file operations are disabled')
            with contextlib.ExitStack() as patches:
                patches.enter_context(patch.object(workbench, 'PROJECT_ROOT', project))
                patches.enter_context(patch.object(workbench, 'version', return_value='0.0.0'))
                patches.enter_context(patch.object(workbench, 'DEFAULT_FILE', project / 'sequences.txt'))
                patches.enter_context(patch.object(gui.sources, 'SOURCE', project / 'sequences.txt'))
                patches.enter_context(patch.object(gui.Controller, 'start', side_effect=forbidden))
                patches.enter_context(patch.object(gui, 'ThreadingHTTPServer', side_effect=server))
                patches.enter_context(patch.object(gui.webbrowser, 'open', side_effect=lambda url: print('PREVIEW_URL=' + url, flush=True)))
                app = workbench.Workbench(History(root / 'state'), offline_smoke=True)
                try:
                    gui.launch(app)
                finally:
                    for timer in timers:
                        timer.cancel()
    finally:
        try:
            scratch.rmdir()
        except OSError:
            pass


if __name__ == '__main__':
    main()
