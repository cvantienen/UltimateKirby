# Standard build and release

Kirby Assist has one supported **Standard** build. ImGui, gameplay assistance,
Training editors, calibration and diagnostic observation are included together;
there is no headless build or Cargo feature selection. Runtime settings still
control assistance and logging. All automation remains controller-input-only.

The shared unified UDP transport uses Switch **4244** and computer **4245**.
Streams start **OFF** and require explicit runtime activation. Training/editor
permissions protect remote changes, not transport availability. Bounded live
logs and diagnostic evidence use this transport; there are no plugin SD/console
diagnostic log files. Existing logs are not deleted, and Skyline, OS, game and
other-plugin reporting is outside this guarantee. See
[unified networking](UNIFIED_NETWORKING.md) for clients, packet types and limits.

Training-only add/duplicate/rename/delete tools use the existing save worker.
Worker completion and publication into the current live menu/library are separate
stages; see [sequence saves](SEQUENCE_FILES.md). A successful write does not imply
an atomic cross-file/runtime transaction.

## Build commands

Only run a Switch build, upload or hardware check when explicitly authorized.
From the project root with a configured Skyline toolchain:

```sh
cargo skyline build --release
```

This writes `target/aarch64-skyline-switch/release/libkirby_assist.nro`.
For validated packaging, use:

```sh
python3 tools/release/build.py
```

The helper builds Standard once, validates the NRO header, snapshots binary/config
and verifies ZIP contents. Before compilation it assembles universal and fighter
sequence sources into the Switch's single `sequences.txt`; see
[source layout](SEQUENCE_FILES.md). Retired `tech_debug` must be removed from saved configuration.
**Default building does not upload.** Explicit `-upload` / `--upload` invokes the
multi-Switch uploader after successful packaging; this is a device-write option,
not a validation flag. There is no variant selector.

Python 3.9 or newer is supported. Before Python 3.11, `requirements-docs.txt`
provides the `tomli` backport. `--cargo-home /path/to/cache` changes only the build
process's Cargo cache environment.

Outputs use the version from root `Cargo.toml`:

```text
releases/kirby_assist-<version>-Standard.zip
releases/Standard/atmosphere/...
releases/Standard/ultimate/...
Latestbuild-<version>/
    Standard/
        libkirby_assist.nro
        config.txt
        RELEASE_SUMMARY-<version>.txt
        kirby_assist-<version>-source.zip
```

`Latestbuild-<version>` is beside the project. The source ZIP contains the project
under `kirby_assist_v2/`; generated targets/releases, private Cargo caches,
virtual environments, Git metadata and known credential-bearing local files are
excluded. Filename exclusions are not a secret scanner. The helper verifies ZIP
CRC/file lists and SHA-256 copies. Older backups are left untouched; use the
Standard folder for current outputs.

All maintained guides/assets under `docs/`, root `mkdocs.yml` and
`requirements-docs.txt` are packaged. Generated `site/` and `.venv-docs/` are
excluded; see [maintaining the docs](MAINTAINING.md).

The builder reads `[package].version` and the accumulated `[package].description`
from root Cargo. A missing/blank description stops packaging. The top-level
`releases/RELEASE_SUMMARY-<version>.txt` retains the parsed description verbatim;
packaged summaries prepend the version and `Build: Standard`. Do not change
versions/descriptions for docs-only work. Only update release metadata when an
explicitly requested release requires it.

## Separate FTP uploader

Close Smash and start the Switch FTP server before an authorized upload:

```sh
python3 tools/release/upload_switch.py 192.0.2.10 -v 1.1.2

# Validate local files without connecting:
python3 tools/release/upload_switch.py 192.0.2.10 -v 1.1.2 --dry-run

# Compare installed bytes without writing or backing up:
python3 tools/release/upload_switch.py 192.0.2.10 -v 1.1.2 --verify-only
```

Replace the documentation-only address with your Switch's address.
`-v` / `--version` is required and selects
`AutoSmashMod/Latestbuild-1.1.2/Standard/` beside the project. There are no `-s`/`-d`
variant flags. Device selection is independent: Switch 1 and Switch 2 receive the
same Standard package. `upload_all_switches.py -v <VERSION>` uses the same
read-only/replacement flags for both devices. The uploader never builds/extracts archives; it validates
local metadata and the NRO header before FTP. Source ZIPs remain local.

FTP defaults to port **5000**, anonymous login and SD root **/**. Optional settings
are `--port 21`, `--root /sdcard`, `--user NAME` and
`--password-env SWITCH_FTP_PASSWORD`. Confirm the target yourself; dry-run and
verification are not write authorization.

The direct uploader assembles current sequence sources and by default writes
inactive `/ultimate/kirby_assist/sequences.upload.txt`, preserving active
`sequences.txt`. Restarting does not activate the staged copy.
`--preserve-sequences` skips sequence transfer.
`--replace-sequences --smash-closed` selects active replacement with backup/readback
checks. Guided Workbench shipping uses active replacement and first imports
the first selected device's active source; see [Workbench](WORKBENCH.md).

The other fixed installation destinations remain:

```text
/ultimate/kirby_assist/config.txt
/ultimate/kirby_assist/RELEASE_SUMMARY.txt
/atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libkirby_assist.nro
```

Before replacing any installed file, the uploader retrieves **all existing selected
files**, writes their original bytes directly to the fixed backup folder,
and verifies every backup by read-back SHA-256:

```text
/ultimate/kirby_assist/bak/
    config.txt
    RELEASE_SUMMARY.txt
    sequences.upload.txt   # default staged destination, when previously present
    # sequences.txt instead when active replacement was selected
    libkirby_assist.nro
```

These are backups of the files installed on the Switch, not the incoming local
build. Each run overwrites these same backup filenames, keeping one previous
installed set with no timestamp subfolder. The script
creates `/ultimate/kirby_assist/bak` if needed; installation directories must already exist.
A read, backup write, or backup verification failure stops before any installed
file is overwritten. Files confirmed absent by a parent directory listing need no
backup. An unreadable existing file is an error, not a missing file.

After **all** backups pass, each replacement is uploaded and verified by read-back
SHA-256; the NRO goes last. A failure during replacements can still leave a partial
update. The error reports progress and the backup path; no automatic rollback or
cleanup occurs. Keep Smash closed until the update is completed or the saved files
are restored to the original destinations listed above.

Only the selected installation files and the fixed backup files are written.
Other plugins, logs and versioned summaries remain untouched. There is no folder
sync, deletion, rename, or ZIP extraction. `--root /sdcard` prefixes both installation
and backup paths. `--verify-only` and `--dry-run` never create backups.

Tests use temporary input files and fake FTP without building or connecting:

```sh
python3 -m unittest discover -s tools -p 'test_*.py' -v
```

## Install Standard

1. Fully close Smash.
2. Extract the Standard ZIP and copy its `atmosphere/` and `ultimate/` directories to the SD-card root.
3. Replace the existing plugin and config. Standard installs as `libkirby_assist.nro` at the same path. Do not keep a second renamed copy of the plugin.
4. Restart Smash. Use Player 1 (`player_index = 0`), select your fighter, and use the [required controller mapping](CONTROLS.md#controller-mapping).

Standard supports configured ledge-assist bindings, fighter-specific button
sequences/builtins, and battle-only menu pages for ledge traps, button configs
and mode settings. `Builtin::Normal` serializes as `normal` and displays
**Default**. Saved explicit default, then manual recipe, then slot fallback
resolve selection. Empty R3 uses L mode swap and other slots use Default;
old L3 AutoDefense/Down Turbo/Short-hop fallback claims are obsolete.
Known retired saved names fail validation and require migration before install.
See [current controls](CONTROLS.md) and the [migration reference](SETTINGS_REFERENCE.md#retired-saved-names-require-migration).
Hard-coded D-pad B-reverse/Down-trump triggers are removed;
ledge trump is available as a button built-in and is unassigned by default.
Grab dodge is included; the current supplied universal section
enables it, as does the Rust fallback. Other gates differ: supplied auto-tech,
DI/SDI and takeover are ON while their Rust fallbacks are OFF. See
[the settings reference](SETTINGS_REFERENCE.md) for the exact distinction. Both universal defensive
modes run file-authored responses and have per-fighter saved startup switches.
See [current controls](CONTROLS.md).

## Logging and verification limits

Runtime streams start OFF. Enable them deliberately, including outside Training;
Training permissions gate remote edits. Local observations and diagnostic reports
do not prove native input acceptance, collision coverage or frame-perfect timing.
`VALIDATION.json` records package hashes and Standard build metadata, not a claim
about Nintendo telemetry, panic output or dependencies.

Authorized hardware checks should verify runtime stream activation, Training edit
permissions, ordinary movement/mash/tech/release behavior, pause/resume and
controller reconnects. These checks have not been performed for this docs update.

These are broader reference checks for an authorized implementation/release task,
not commands executed for this docs review. Prefer the focused core checks in
[Development](DEVELOPMENT.md#test-and-validate); Skyline checks require explicit
plugin-build authorization. Diagnostic health implementation is
`src/diagnostics/performance/health.rs`, with private tests under
`tests/unit/diagnostics/performance/`, not a separate `src/health.rs` target.

```sh
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml
cargo clippy --manifest-path crates/kirby_assist_core/Cargo.toml --all-targets -- -D warnings
cargo skyline clippy
```

The source includes [predictive grounded ledge assistance](LEDGE_TRAP.md) plus [analog-stick mashing](ANALOG_MASH.md). Ledge fixes include exact hanging-status checks, missed-option recovery, startup-aware shield grabs, and tilt retries after a release without an extra timer. Each fighter's saved menu choices resolve its actual response; verify the
current supplied fighter sources rather than assuming a universal neutral-air
default from a historical release. Captures always return manual control, without automatic pummel or throw. Host checks do not refresh release ZIPs; install the rebuilt plugin and updated config together.

Use A=Attack, B=Special, R=Grab, ZR=Shield, X=Jump and ZL=Jump, with Tap Jump off. Kirby attack-cancel bair also needs Tilt Attack C-stick. The menu selects fighter-specific responses; it does not use a universal bair/forward-smash sequence. Standard includes gameplay policy and session-only RAM logging. Device testing remains required, including the Pichu-on-FD small-character baseline. No guaranteed frame-perfect coverage is claimed.

## Battle ledge menu

Standard includes ImGui and shares a matching imgui-smash host with Online Deluxe
when installed. See [the ledge menu guide](LEDGE_MENU.md) for prerequisites.
Runtime/mode admission is not certification of every battle/online environment.
No build or deployment was performed for this documentation change.

## Live diagnostic results in Workbench

Standard supports bounded live UDP logs through the shared transport, with
runtime streams OFF until explicitly enabled. Training permissions gate editing,
not stream activation or log delivery. The former in-game diagnostic/result HUD is removed;
ordinary menu and assist-state indicators remain. Use the
[Workbench setup and log guide](WORKBENCH.md#training-lan-editor-and-live-diagnostic-logs)
for activation, viewing, and safe saves. The Switch service uses UDP only;
localhost HTTP remains solely for the desktop browser/viewer.

Completed calibration reports still record available configured timing,
request/mapping/startup evidence, root spacing and waiting gates for all five
ledge response lists. They are available through enabled Workbench log delivery,
alongside mode, grab, configuration and performance reports. Missing metadata stays
unknown; configured frames are not measured hitboxes. Request or mapper evidence
alone does not prove the native move occurred. The live ring is bounded and
reports overwritten/truncated entries; Standard does not write plugin SD diagnostic logs.
