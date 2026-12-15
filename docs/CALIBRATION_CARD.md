# Calibration evidence and historical result cards

The former diagnostic recorder and UDP stream are not implemented. `LEDGE RESULT`,
`INPUT PATH` and automatic calibration cards remain historical features.
The current **battle recorder** saves bounded native snapshots, available queries,
controller metadata and capture losses; it does not generate those cards or prove
move acceptance. See [Workbench](WORKBENCH.md) for its coverage and limits.

This short page retains a calibration entry point and incoming links; it is not
an activation guide. See [Workbench](WORKBENCH.md) and
[Unified networking](WORKBENCH.md#networking-limitation) for the current support boundary.

## Record a manual trial

Record the installed build/catalog, exact fighter/choice/actions, active bindings,
stage, side, opponent, percent, position and facing. Separate the intended input,
any independently available mapping evidence, observed native startup and contact.
Do not infer all four from a move label or a desktop panel.

Repeat one setup and change one value at a time. Missing startup suggests checking
input/readiness before spacing. Observed startup without a hit is not proof of
why contact failed. Root gaps are not body/hitbox separation; catalog active spans
are reference facts, not measured live geometry. Raw recipes may have no move model.

<a id="neutral-get-up-attacks-that-execute-but-miss"></a>
## Neutral get-up attacks that execute but miss

Compare visible activity, target protection/recovery, spacing, height and facing
across repeated trials. Activity during protection suggests checking early timing;
late activity suggests lateness. These are cues, not verified causes. There are
no current automatic first-active/vulnerable-active diagnostic snapshots.

## Historical fields and limits

Older cards described request/mapped/native stamps, protection, gap/height,
optional windows, wait/end reasons and a four-second telemetry watchdog. Those
cards are historical, not current gameplay timing controls. Current battle logs
have their own versioned schema and availability/provenance rules; similar field
names do not make them replacements for old diagnostic cards. The retired
`src/diagnostics/` paths remain absent.

Native animation frames are motion-local; wall milliseconds include pauses/stalls
and cannot be converted into frame-perfect or network latency. Another hook can
change delivery independently. Documentation validation is not a device trial or
native timing measurement. See [execution](FIGHTER_EXECUTION.md) and
[timing](OBSERVATIONS_AND_TIMING.md).
