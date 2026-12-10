# Fighter data: reference facts, not live geometry

`data/Ultimate_stats.json` is embedded at build time and parsed once by core
`fighters/fighter_data.rs`. Schema 1 has 90 exact native-kind records, separate
from profile/menu registration. Editing SD recipes cannot change this asset.
Initialization validates before hooks; no battle-time JSON/network fallback or
other-fighter substitution exists.

## Lookup contracts

Kinds are strictly ordered/unique. `fighter(kind)` binary-searches exact identity;
unknown kinds return `None`. Initialization stores success or error in `OnceLock`;
`all()` expects success, not error recovery. Named/motion move lookup requires
one unambiguous match. Missing, compound and nonfinite numbers remain unavailable
or require caller validation.

| Fact | Meaning / limit |
| --- | --- |
| Raw stats and move strings | Catalog facts, not per-instance physics |
| Optional total/landing lag | Reference timing, not observed acceptance |
| Inclusive active spans | Separate windows; gaps are not continuous activity |
| Motion hashes / whiff eligibility | Candidate identification and narrow estimate admission |
| Grab first/last/root reach | Approximate root-based reference, not animated catch geometry |

For spans 6–7 and 15–21, 8–14 is inactive. Unknown reach may display as zero in a
profile; that is not a fabricated usable grab range. Ambiguous grab variants
with different active intervals return no reference.

## Recovery and caching

Recovery estimates require supported grounded attack status/motion, matching
catalog/native end timing, vulnerability, completed active spans, no current
attack/contact/cancel and positive finite remaining progress. Failure yields no
estimate, not activation of a retired whiff-punish mode.

The eight-slot `FighterDataCache` binds object ID plus kind, clears unknown
identity and stores references/copied identity, never mutable native pointers.
Predictions do not become exact hitboxes, future poses or confirmed contact.

## Maintenance

Change canonical records only with reviewed fighter-specific evidence and asset
permission. Preserve identity/order, uncertainty and separated spans; coordinate
profile validation and generated snapshots. Authorized reference commands are
`python3 tools/validate_fighter_data.py` and
`python3 tools/maintenance/update_fighter_docs.py --check`.

This refresh did not read/edit the asset or run those commands. Existing host/build
verification establishes only source/reference contracts, not Switch delivery,
physics, collision or online timing. See [configuration](FIGHTER_CONFIGS.md).
