# Kirby Assist

Kirby Assist is a Super Smash Bros. Ultimate mod that helps a local player perform actions using configurable controller inputs. Two Skyline plugins work together: one reads battle state, and the other runs the in-game menu and assists. The mod leaves physics, hitboxes, and fighter behavior under the game's control.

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
