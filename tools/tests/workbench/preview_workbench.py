"""Isolated loopback browser fixture; no user state, Switch access, builds or uploads."""
import contextlib
import os
import shutil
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
            viewer = Path('crates/kirby_assist_core/examples/telemetry_viewer.html')
            (project / viewer).parent.mkdir(parents=True)
            shutil.copyfile(TOOLS.parent / viewer, project / viewer)
            os.environ['KIRBY_ASSIST_LOG_DIR'] = str(root / 'logs')
            import workbench
            import workbench_gui as gui
            import workbench_local_broker as broker_module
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
            broker = broker_module.LocalBroker(route_check=forbidden)
            with contextlib.ExitStack() as patches:
                patches.enter_context(patch.object(workbench, 'PROJECT_ROOT', project))
                patches.enter_context(patch.object(gui, 'version', return_value='0.0.0'))
                patches.enter_context(patch.object(gui, 'DEFAULT_FILE', project / 'sequences.txt'))
                patches.enter_context(patch.object(gui.sources, 'SOURCE', project / 'sequences.txt'))
                patches.enter_context(patch.object(gui.Controller, 'start', side_effect=forbidden))
                patches.enter_context(patch.object(gui, 'ThreadingHTTPServer', side_effect=server))
                patches.enter_context(patch.object(gui.webbrowser, 'open', side_effect=lambda url: print('PREVIEW_URL=' + url, flush=True)))
                patches.enter_context(patch.object(broker_module, '_SHARED', broker))
                app = workbench.Workbench(History(root / 'state'))
                try:
                    gui.launch(app)
                finally:
                    broker.disconnect()
                    for timer in timers:
                        timer.cancel()
    finally:
        try:
            scratch.rmdir()
        except OSError:
            pass


if __name__ == '__main__':
    main()
