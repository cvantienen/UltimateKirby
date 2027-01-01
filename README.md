# Kirby Assist

Kirby Assist is a Super Smash Bros. Ultimate mod that helps a local player perform actions using configurable controller inputs. Two Skyline plugins work together: one reads battle state, and the other runs the in-game menu and assists. The mod leaves physics, hitboxes, and fighter behavior under the game's control.

## Build the plugins separately

- **Game Reader**: `(cd crates/game_reader && cargo skyline build --release)`. Runs without Kirby Assist, menu libraries, fighter recipes or Workbench. Install `libgame_reader.nro` alone for read-only capture.
- **Kirby Assist**: `(cd crates/kirby_assist && cargo skyline build --release)`. Uses the reader’s ABI 7 at runtime and does not install game-state hooks. Requires the compatible ImGui host. Without a matching Reader subscription, the menu still works via physical HID. Controller inputs pass through to the game and gameplay assistance stays disabled.
- **Other mods**: depend on `crates/game_reader_api` only. Register a passive observer rather than taking the exclusive mapper slot. See [the API and telemetry guide](docs/src/TELEMETRY.md).

Both plugin directories are separate Cargo projects. See [Build](docs/src/BUILD.md) for source dependencies, testing and combined packaging.

## Run the documentation

From the repository root, use Python 3.11 or newer to set up the docs once:

```sh
python3 -m venv .venv-docs
.venv-docs/bin/python -m pip install -r docs/requirements-docs.txt
```

Start the local server whenever you want to read the guides:

```sh
.venv-docs/bin/python -m mkdocs serve -f docs/mkdocs.yml
```

Open [http://127.0.0.1:8000](http://127.0.0.1:8000) and choose **Getting started → Installation**. If port 8000 is busy, append `-a 127.0.0.1:8123` to the command and open [http://127.0.0.1:8123](http://127.0.0.1:8123) instead.

Keep the terminal open while reading. Press **Ctrl+C** to stop the server.
