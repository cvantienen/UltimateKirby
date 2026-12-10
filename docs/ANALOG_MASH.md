# Analog-stick auto mash

Auto mash operates only in a native mashable **clatter** capture/bury state with
positive escape time. It requests full-strength **left stick**, not automatic
action-button presses or direct escape-timer edits.

Distinct eligible updates cycle **Right → Up → Left → Down → repeat**, with no
neutral gap or configurable cadence. Duplicate observations reuse output;
hitstop emits no new mash stick and pauses progress. A new episode, fighter
replacement or reversed clock restarts Right.

Enable the Auto mash row independently of ledge holds. Rust `auto_mash` fallback
is false. With `takeover = true`, competing physical action buttons, stick clicks
and C-stick are suppressed only while mashing; without takeover they pass through
while mash still owns left stick. See [Controls](CONTROLS.md),
[Fighter settings](FIGHTER_SETTINGS.md) and [Mode rules](MODE_RULES.md).

Mash has first safety priority. Clatter exit, disabled tool, stale session/input,
controller reassignment/disconnect or menu handoff removes its override.
Physical controls return immediately, without an extra forced neutral frame.
Controller storage is restored after native mapping.

`alternate_mash`, `mash_buttons_per_frame` and `mash_interval_frames` are retired
saved keys, not live speed controls. The generic `policies::tools::AutoMash`
button-pulse preset is different from live analog mash.

Source: `shared/input/live_input.rs::RawAutoControls` (public `live_input`) and
`src/live/observation/survival_sampling.rs`. Generated direction count is not a
verified simulation clock or proof of faster escape. See
[verification limits](MODE_RULES.md#verification).
