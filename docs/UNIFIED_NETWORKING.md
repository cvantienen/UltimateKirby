# Networking status

**Native binary battle logging and networking are different boundaries.**
The current plugin implements a bounded v5 `KBRYREC` recorder and idle file-save
worker, not the historical unified UDP transport, ASOB/ASRQ/ASLG sender or remote
editor. Earlier always-running Switch streams, fixed UDP ports and delivery
protocols are not current setup instructions.

Recordings are retrieved explicitly over FTP or imported locally; they are not
live telemetry or full-game replays. See the
[recording contract](WORKBENCH.md#battle-recordings).

Desktop Workbench retains only the optional Training editor transport; the live monitor,
telemetry viewer, and capture tooling have been removed. The transport requires a compatible peer; their presence does not mean Kirby Assist
publishes that data. FTP installation is separate and remains available through
explicit release tools.

See [Workbench](WORKBENCH.md), [build/install](BUILD.md), and
[observations](OBSERVATIONS_AND_TIMING.md). Restoring native transport would be a
new implementation task, not a documentation or layout change.
