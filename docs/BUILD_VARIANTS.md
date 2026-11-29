# Silent and diagnostic builds

The variants share gameplay source, local Training tools, RAM logging, runtime
configuration, and the **always-on unified UDP stream**. Kirby alone binds Switch
**4244** and sends to the computer's **4245**. AutoSmash-compatible connection,
game-context and fighter-observation packets, bounded live logs, and reliable
editor transactions share that transport; no separate 4242/4243/4245 Switch
listener is needed. Training/editor permissions still protect remote changes,
not the continuous observation stream. `diagnostic-stream` enables extended
diagnostic detail; `diagnostic-logging` remains its compatibility alias and never
enables SD/console logging. Default features remain silent (`imgui-menu` only).
Existing NROs must be rebuilt before these networking changes take effect.
See [unified networking](UNIFIED_NETWORKING.md) for clients, packet types and limits.

| Capability | Silent | Diagnostic |
| --- | --- | --- |
| Gameplay and config reading | Same | Same |
| Training config/sequence transfer over unified UDP | Explicit edit authorization | Explicit edit authorization |
| AutoSmash-compatible observations and connection stream | Always on | Always on |
| Training RAM logs and `tech_debug` behavior | Same | Same |
| Bounded live logs over unified UDP | Included when produced | Included when produced |
| Extended diagnostic fields | Excluded | Included |
| Plugin SD/console diagnostic logs | None | None |

The packager copies identical config bytes for both variants; it does not toggle
`tech_debug`. Build labels and artifact metadata differ to identify the binaries.

Both variants support the same Training-only add/duplicate/rename/delete tools
and separate ledge, button and assist-rule lists. Explicit saves use the existing single-worker/result-consumption path.
Worker completion and publication into the current live menu/library are separate
stages; consult [sequence saves](SEQUENCE_FILES.md) for admission and lifecycle.
Do not infer an atomic cross-file/runtime transaction from a successful write. Silent
excludes extended diagnostic detail; basic observations and network log transport,
local Training logger and performance instrumentation remain shared.

Silent is a compatibility build label, **not a network-off mode**: the unified
UDP listener starts automatically in both variants. It does **not** hide the loaded NRO or hooks, erase old logs, suppress crashes, or control Skyline/OS/game reporting. It is not a ban-prevention or hardware-indistinguishability guarantee.

Keep maintained docs aligned with changes. Only for an explicitly requested
release, append a short change summary to `[package].description` in `Cargo.toml`,
preserving all earlier entries; docs-only tasks do not change versions/descriptions. The
packager reads the accumulated description verbatim; it does not replace it
with a newly written summary.

## Build commands

Before compilation, the builder combines universal `deployment/ultimate/kirby_assist/sequences.txt`
with every `fighters/<fighter>.txt`, validates it and packages the result as the
Switch's single `sequences.txt`. It also refreshes `assembled/sequences.txt` for
host checks. This adds no game-time file processing. See [source layout](SEQUENCE_FILES.md).

If compilation reports E0015 for `ControllerOutput::default()` inside `State::new`,
the source needs the const-compatible empty struct initializer. The shared
startup constructor is `const fn`; ordinary `Default::default()` is not const.
This source fix applies to both variants without changing the empty output.

From the project root with a configured Skyline toolchain:

```sh
# Silent, optimized plugin. This is also the default for cargo skyline build --release.
cargo skyline build --release --no-default-features --features imgui-menu

# Diagnostic, optimized plugin.
cargo skyline build --release --no-default-features --features imgui-menu,diagnostic-stream
```

Each command writes `target/aarch64-skyline-switch/release/libkirby_assist.nro`. Copy that result before building the other variant, or use the helper below to keep them separate automatically.

```sh
python3 tools/build_variants.py
```

The helper defaults to building both silent and diagnostic sequentially.
`-v silent` or `-v diagnostic` selects one. It verifies the NRO header and selected
logger/message markers, snapshots binary/config and checks ZIP contents.
**Default building does not upload.** Explicit `-upload`/`--upload` runs the
multi-Switch uploader after successful packaging and requires `-v all`; this is
a device-write operation, not a validation flag. Do not run any build/upload
command below without the task's explicit authorization. It supports Python 3.9 or newer. On Python versions before 3.11, install `requirements-docs.txt` to provide the `tomli` TOML-reader backport. If your Cargo cache needs an isolated directory, pass `--cargo-home /path/to/cache`; this changes only the build process's environment.

Outputs:

```text
releases/kirby_assist-<version>-silent.zip
releases/kirby_assist-<version>-diagnostic.zip
releases/silent/atmosphere/...
releases/diagnostic/atmosphere/...
```

The ZIP version is read from `Cargo.toml`, for example
`kirby_assist-1.1.8-silent.zip`. Different release versions keep separate archives.

After the selected builds finish, the helper creates separate flat folders in
`Latestbuild-<version>`:

```text
Latestbuild-<version>/
    silent/
        libkirby_assist.nro
        config.txt
        RELEASE_SUMMARY-<version>.txt
        kirby_assist-<version>-source.zip
    diagnostic/
        libkirby_assist.nro
        config.txt
        RELEASE_SUMMARY-<version>.txt
        kirby_assist-<version>-source.zip
```

Build both folders with `python3 tools/build_variants.py -v all`. A single-variant
build refreshes only its own folder; it leaves the other variant unchanged.
Each NRO/config is copied from that variant's staged release, not from the shared
Cargo output. Each summary is labeled with its version and SILENT or DIAGNOSTIC variant, and the source ZIP is generated
once and copied byte-for-byte with SHA-256 verification. The separate uploader selects one of these folders by version and variant.
Building without the explicit `-upload` flag never uploads.

The source backup contains the project under a `kirby_assist_v2/` folder.
Generated `target`, `releases`, cache, and Git metadata directories are excluded.
The helper reopens the archive and verifies its CRC and file list. Older backups
and legacy flat files at the Latestbuild root are left untouched; use the new
variant subfolders for current outputs.
The output directory is beside the project and uses `Latestbuild-<RELEASE_VERSION>`;
change `[package].version` in the root `Cargo.toml` to create a separate release directory.
That is the single release-version source: the builder reads it and Rust uses
`CARGO_PKG_VERSION` for the diagnostic startup message. Cargo updates its lockfile
when building; the core library has its own independent package version.

All maintained guides and assets are packaged under `docs/`, alongside the
root `mkdocs.yml` and `requirements-docs.txt`. New pages are picked up
automatically. See [maintaining the docs](MAINTAINING.md) for preview and build
commands. Generated `site/` HTML and `.venv-docs/` are excluded from source ZIPs.

Set `[package].description` in the root `Cargo.toml` to the desired release
summary. On each run, the builder generates or overwrites
`releases/RELEASE_SUMMARY-<version>.txt` using exactly that parsed string, with no
extra heading or appended newline. TOML multiline strings are supported. A
missing, empty or whitespace-only description stops the build before compilation.
Each packaged summary prepends a version and build label to that description:

```text
Kirby Assist 1.1.0
Build: DIAGNOSTIC

Huge Update
```

Silent packages use `Build: SILENT`. The labeled summary is included in the
variant ZIP and copied to its matching Latestbuild folder. The top-level
`releases/RELEASE_SUMMARY-<version>.txt` and source ZIP retain the common description
without a variant label because the source is shared. The uploader transfers
the selected Latestbuild variant's summary without modifying it.

With no `-v` flag, both variants are built, including when using `--cargo-home`. Use `-v silent` or `-v diagnostic` to build just one variant. The long alias `--variant` remains accepted.

## Separate FTP uploader

Close Smash, start the Switch FTP server, then select the built version and variant:

```sh
# Silent build (also the default if -s/-d is omitted):
python3 tools/upload_switch.py 192.0.2.10 -v 1.1.2 -s

# Diagnostic build; additional confirmation applies on the saved silent-IP route:
python3 tools/upload_switch.py 192.0.2.10 -v 1.1.2 -d

# Validate the selected local files and display paths without connecting:
python3 tools/upload_switch.py 192.0.2.10 -v 1.1.2 -s --dry-run

# Compare installed bytes against that build without writing or backing up:
python3 tools/upload_switch.py 192.0.2.10 -v 1.1.2 -s --verify-only
```

Replace `192.0.2.10` with your Switch's IP address; it is a documentation-only
example address.

`-v` / `--version` is required. `-s` / `--silent` and `-d` / `--diagnostic`
are mutually exclusive. The selected source is always beside the project:

```text
AutoSmashMod/Latestbuild-1.1.2/silent/
AutoSmashMod/Latestbuild-1.1.2/diagnostic/
```

The old `UPLOAD` folder is no longer used; no manual copying is needed. Paths do
not depend on the current working directory. The uploader never builds or extracts
archives. It validates the selected folder, release-summary version and Build label,
NRO header and diagnostic markers, and optional source ZIP structure/CRCs before FTP.
A missing version/variant folder or mismatched metadata stops the operation.

FTP defaults to port **5000**, anonymous login, and SD root **/**. Optional settings
are `--port 21`, `--root /sdcard`, `--user NAME`, and
`--password-env SWITCH_FTP_PASSWORD`. The uploader's extra diagnostic confirmation applies when targeting an address
ending in `.106`, unless its explicit route override is supplied. It is not a
universal diagnostic prompt; dry runs return before connection and verification
does not ask that write confirmation. Confirm the target/variant yourself.

The direct uploader reads current assembled sequence sources in addition to
prepared binary/config/summary. By default it writes **inactive**
`/ultimate/kirby_assist/sequences.upload.txt`, preserving active `sequences.txt`.
Restarting does not activate that staged copy. `--replace-sequences
--smash-closed` selects active replacement, with the same backup/readback checks.
Guided Workbench shipping deliberately uses active replacement and first imports
Silent's active source; see [Workbench](WORKBENCH.md).

The other fixed installation destinations remain:

```text
/ultimate/kirby_assist/config.txt
/ultimate/kirby_assist/RELEASE_SUMMARY.txt
/ultimate/kirby_assist/kirby_assist-source.zip  # when present in the selected build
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
    kirby_assist-source.zip  # if selected and previously installed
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

## Install exactly one variant

1. Fully close Smash.
2. Extract your chosen ZIP and copy its `atmosphere/` and `ultimate/` directories to the SD-card root.
3. Replace the existing plugin and config. Both variants install as `libkirby_assist.nro` at the same path. Do not rename them and load both.
4. Restart Smash. Use Player 1 (`player_index = 0`), select your fighter, and use the [required controller mapping](CONTROLS.md#controller-mapping).

Both variants support configured ledge-assist bindings, fighter-specific button
sequences/builtins, and battle-only menu pages for ledge traps, button configs
and mode settings. `Builtin::Normal` serializes as `normal` but displays **Short
hop**; there is no separate Normal passthrough builtin. A slot resolves its saved
explicit default, then its first manual recipe, then its builtin fallback. Empty
fallbacks are L3 AutoDefense, Down Turbo, and Short hop elsewhere, except supported
empty R3 uses Counter. These are fallback rules, not proof of the supplied fighter
choices; see the verified [controls reference](CONTROLS.md).
Hard-coded D-pad B-reverse/Down-trump triggers are removed;
ledge trump is available as a button built-in and is unassigned by default.
Grab dodge is available in both builds; the current supplied universal section
enables it, as does the Rust fallback. Other gates differ: supplied auto-tech,
DI/SDI and takeover are ON while their Rust fallbacks are OFF. See
[the settings reference](SETTINGS_REFERENCE.md) for the exact distinction. Both universal defensive
modes run file-authored responses and have per-fighter saved startup switches. Diagnostic-only tools/logging
remain excluded from silent. See [current controls](CONTROLS.md). Logging and
instrumentation can add diagnostic overhead without changing authored input timing.

## What silent actually excludes

The logger module, background writer thread/queue, explicit console printing, SD log path, startup directory/file creation, queued tech messages, and logging-only counters are guarded by compile-time `cfg` attributes. A disabled log macro also removes its message expression, so diagnostic formatting is not evaluated in the silent build.

The plugin still reads the master `SD:/ultimate/kirby_assist/sequences.txt` (or legacy `config.txt` fallback), loads through Skyline, scans the executable, installs its hooks, and changes raw button states plus the left stick during the held turbo control. Normal native calls and runtime failure paths still exist. Do not interpret an absent diagnostic string as proof that a module or gameplay change cannot be observed.

Silent does not delete/truncate previous `status.log` or `performance.log` files; an old file may therefore remain unchanged after switching variants. If config is invalid, the mod is disabled, or the executable signature is unsupported, the silent build returns without giving a diagnostic. Switch to the diagnostic build to investigate.

Diagnostic writes to console, with ordinary evidence in `SD:/ultimate/kirby_assist/status.log` and enabled Perf timing/health reports in `SD:/ultimate/kirby_assist/performance.log`. Both files reset at plugin startup. Its first line identifies `Kirby Assist diagnostic build <version>`. `tech_debug = false` disables detailed tech messages but leaves basic/startup logging enabled.

## Diagnostic performance

Gameplay hooks no longer open or write the SD log. They submit messages with
`try_send` to a 128-message queue; one diagnostic-only worker keeps the file open,
buffers console/file output and flushes about every 250 ms. If output stalls and
the queue fills, new messages are dropped and a later `diagnostic queue: dropped`
line reports the count. Gameplay never waits for the file/console writer.

Bulky general ledge observations are capped at eight messages per second, even
when readiness or input requests chatter. `tech_debug=true` also enables a waiting
snapshot at most twice per second. `periodic=true` identifies those snapshots;
`coalesced_updates` counts suppressed observations. Tech-edge logging remains.

Roll grabs use a dedicated `roll grab trace:` report instead of those general
snapshots and repeated mapper lines. Each attempt has a fixed 32-checkpoint ring,
plus retained first-observation, first-request, first-native-start, last-wait and last
snapshots. Movement is sampled at most eight times per second; request, mapping,
native-start and outcome edges are recorded immediately as copied numbers. The
background writer formats the entire report after capture, the roll window ends,
tracking ends, release, menu changes or session cancellation. A three-second
diagnostic watchdog also finishes a report without changing gameplay. Look for:

- `no_grab_requested_check_last_gate`: inspect the final movement/readiness/timing gate.
- `request_not_seen_by_mapper`: the policy proposed a grab, but no matching mapper sample was observed.
- `overlay_not_delivered...`: inspect mapper priority/expired-observation gates.
- `raw_button_not_mapped_to_CATCH...`: the physical grab button did not produce logical Grab.
- `mapped_CATCH_no_native_start_observed`: mapped Grab was seen without observed grab startup.
- `native_grab_started_no_capture_observed`: the animation started; inspect spacing, facing and protection timing.
- `capture_confirmed`: native capture was observed and control handed back.

For automatic Grab troubleshooting, `grab mapping comparison` lines record up
to eight mapper polls per manual R or Out of shield Grab press, including the winning owner, raw
button histories, sticks, triggers, and mapped buttons before and after the
mod's adjustments. Compare a manual R press with Out of shield disabled against
an automatic attempt with physical controls released. These lines show mapper
inputs and outputs, not proof that the game started a grab.

Reports include own/enemy positions and motion frames, speed/facing, endpoint and
signed gaps, configured usable reach, active frames, raw/adjusted vulnerability
opening, recovery deadline, request/animation counts, raw/mapped button evidence
and cancellation reason. `overwritten` reports ring saturation; logger queue
drops are reported separately. Signed target gap is negative behind the fighter.
Reach remains an approximate root-based envelope, not a measured hurtbox or grab
collision. A report pinpoints the observed stage of failure; it cannot prove every
collision cause or infer missing native observations. No additional game queries,
fighter scans, timing compensation or input changes are added. Silent builds
exclude the recorder, core telemetry fields, formatting and logger entirely.

For testing, try a few rolls from different starting distances, include a miss
and a success, release L after each trial, then allow one second before collecting
`SD:/ultimate/kirby_assist/status.log`. `tech_debug=false` reduces unrelated tech
details; focused grab reports still work. No per-frame SD writes or screenshots
are needed.

This reduces logging overhead but is not an on-device FPS guarantee. The final
buffered messages can be lost in a crash/power loss; allow at least a moment for
the worker to flush before collecting the log. Silent has no logger thread/queue.
The source change needs a new diagnostic NRO to take effect.

## Verification and remaining limits

The helper checks that our selected log markers are absent from the silent NRO and present in the diagnostic NRO. This is a binary/source check, not a measurement of Nintendo telemetry, panic output, other plugins, or every dependency's failure behavior. `VALIDATION.json` records hashes and the exact feature selection for each package.

On hardware, compare the existing SD log's timestamp/content before and after running the silent variant; it should not be created or changed by this plugin. Then install diagnostic and verify a fresh log appears. Compare ordinary movement, mash, tech, release, pause/resume, and controller reconnect behavior with each variant. Those two-variant hardware checks have not been performed here.

These are broader reference checks for an authorized implementation/release task,
not commands executed for this docs review. Prefer the focused core checks in
[Development](DEVELOPMENT.md#test-and-validate); Skyline checks require explicit
plugin-build authorization. Diagnostic health implementation is
`src/diagnostics/performance/health.rs`, with private tests under
`tests/unit/diagnostics/performance/`, not a separate `src/health.rs` target.

```sh
cargo test --manifest-path crates/kirby_assist_core/Cargo.toml
cargo clippy --manifest-path crates/kirby_assist_core/Cargo.toml --all-targets -- -D warnings
cargo skyline clippy --no-default-features
cargo skyline clippy --no-default-features --features diagnostic-logging
```

The source includes [predictive grounded ledge assistance](LEDGE_TRAP.md) plus [analog-stick mashing](ANALOG_MASH.md). Ledge fixes include exact hanging-status checks, missed-option recovery, startup-aware shield grabs, and tilt retries after a release without an extra timer. Each fighter's saved menu choices resolve its actual response; verify the
current supplied fighter sources rather than assuming a universal neutral-air
default from a historical release. Captures always return manual control, without automatic pummel or throw. Host checks do not refresh release ZIPs; install the rebuilt plugin and updated config together.

Use A=Attack, B=Special, R=Grab, ZR=Shield, X=Jump and ZL=Jump, with Tap Jump off. Kirby attack-cancel bair also needs Tilt Attack C-stick. The menu selects fighter-specific responses; it does not use a universal bair/forward-smash sequence. Both variants share the gameplay policy; silent keeps logging compiled out. Device testing remains required, including the Pichu-on-FD small-character baseline. No guaranteed frame-perfect coverage is claimed.

## Battle ledge menu

Both release variants include `imgui-menu`, sharing a matching imgui-smash host with Online Deluxe when installed. The [ledge menu guide](LEDGE_MENU.md) documents controls and prerequisites. The input engine uses the same runtime/mode admission in both logging variants;
that is not certification of every battle mode or online environment. No build or deployment was performed for this source change.


## Live diagnostic results in Workbench

Both builds provide bounded live UDP logs through the always-on shared stream;
Training permissions gate editing, not log delivery. The former in-game diagnostic/result HUD is removed;
ordinary menu and assist-state indicators remain. Use the
[Workbench setup and log guide](WORKBENCH.md#training-lan-editor-and-live-diagnostic-logs)
for activation, viewing, and safe saves. The Switch service uses UDP only;
localhost HTTP remains solely for the desktop browser/viewer.

Completed calibration reports still record available configured timing,
request/mapping/startup evidence, root spacing and waiting gates for all five
ledge response lists. They are available in Workbench and `status.log`, alongside
mode, grab, configuration and performance reports. Missing metadata stays
unknown; configured frames are not measured hitboxes. Request or mapper evidence
alone does not prove the native move occurred. The live ring is bounded and
reports overwritten/truncated entries; SD logs remain a separate fallback.
