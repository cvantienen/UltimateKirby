# Battle recording and telemetry boundaries

The current native plugin implements bounded v5 binary Battle Logs, not the
historical UDP telemetry/remote editor/calibration-result streams. The portable
core remains an input-policy library; the logger lives in root
`src/game_reader/{sampling,queries,recording,recorder}.rs`.

The maintained [Workbench recording contract](../../../docs/WORKBENCH.md#battle-recordings)
owns activation, the fixed 18 MiB buffer, 128-byte header, typed 37+4 queries,
controller/coverage TLVs and 64-byte loss payloads. It also explains explicit FTP
retrieval/local import, versions 1–5 decoding and observation-map playback.

These are bounded callback observations, not full-game reconstruction or complete
controller/native API capture. Missing facts and unknown loss locations remain
unknown; mapped output does not prove ownership, acceptance or attribution.
Source/host checks do not establish Switch ABI, performance or online compatibility.
See [networking](../../../docs/UNIFIED_NETWORKING.md),
[timing](../../../docs/OBSERVATIONS_AND_TIMING.md) and
[Developer guide](DEVELOPER_GUIDE.md).
