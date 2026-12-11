# Networking status

**The current Rust plugin does not implement the historical unified UDP transport.**
The inspected native and core source contains no UDP socket, ASOB/ASRQ/ASLG sender,
or telemetry/logging pump. Earlier guides describing always-running Switch streams,
fixed UDP ports, remote editors, and delivery protocols are obsolete for this plugin.

Desktop Workbench retains only the optional Training editor transport; the live monitor,
telemetry viewer, and capture tooling have been removed. The transport requires a compatible peer; their presence does not mean Kirby Assist
publishes that data. FTP installation is separate and remains available through
explicit release tools.

See [Workbench](WORKBENCH.md), [build/install](BUILD.md), and
[observations](OBSERVATIONS_AND_TIMING.md). Restoring native transport would be a
new implementation task, not a documentation or layout change.
