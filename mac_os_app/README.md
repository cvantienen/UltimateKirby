# macOS Workbench app

This directory owns macOS packaging and startup integration. The shared browser
workbench, web assets, and Switch mod helpers remain in `../tools/`.

- `build.py`: builds, verifies and installs the macOS app. Running it may replace
  the installed application; it does not build or upload the Switch mod.
- `launcher.py` / `runtime.py`: packaged-app startup, native project selection,
  bundle resource paths and bundled helper execution.
- `requirements.txt`: packaging dependencies.
- `app_icon/`: icon source.
- `build/` / `dist/`: existing generated packaging outputs, moved without rebuilding.
- `tests/`: packaging and startup tests.

Install packaging dependencies only when needed:

```sh
.venv/bin/python -m pip install -r mac_os_app/requirements.txt
```

Inspect builder options before building/installing:

```sh
.venv/bin/python mac_os_app/build.py --help
```

Run focused tests without building or installing an app:

```sh
.venv/bin/python -m pytest mac_os_app/tests
```

For the standalone browser workbench, continue using:

```sh
.venv/bin/python tools/workbench.py
```
