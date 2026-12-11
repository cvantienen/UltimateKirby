# Fighter input execution and calibration

Ledge responses are file-authored controller timelines, not hidden compiled
recipes or native-acceptance retry schedules. Labels describe choices; inspect
actual actions in [configuration](FIGHTER_CONFIGS.md) and
[sequence syntax](SEQUENCE_FILES.md).

<a id="kirby-neutral-nair-walk-example"></a>
## Explicit timing example

Teaching example, not the supplied Kirby default:

```ini
[kirby.neutral.my_timing_example]
name = "Timing example"
start_delay = 2
actions = "Short Hop, wait:1, Neutral Air, wait:2, up_special:1"
```

Recognition is frame zero: 0–1 wait, 2 Jump, 3 release, 4 neutral A,
5–6 release, 7 Up+B. Native jump squat/startup is not inserted automatically.
`wait:0` spends no released frame. Adjacent actions sharing a button hold it;
insert a release when a new edge matters. Full-hop holds must be explicit.

Directions can be opponent-, facing- or screen-relative. Facing/range/block
predicates wait or cancel according to their authored variant; they never force
status or facing. `range:fighter_range` is an estimate, not exact body contact.
Grounded shield-to-Up+B may retain Shield through input routing, not status edits.

## Progress and acceptance

Tapes use copied native motion progress/rate, not sleep or controller-poll counts.
Duplicates/hitstop do not spend waits. Permitted locked-opponent fallback replaces
rather than adds clocks. Invalid or excessively gapped progress cancels instead
of backfilling taps. No learned network offset retunes authored timing.

Request → mapped packet → native startup → contact are separate evidence.
Readiness, landing, shield recovery, spacing, resource setup and online delay can
still defeat a tape. F34/F14/F31 chart targets are calibration references, not
universal get-up clocks or compiled leads. Separate multihit active spans; emission
of a projectile is not arrival.

## Repeatable trial

Record installed build/catalog, exact fighter/choice/actions and active bindings.
Fix stage, side, opponent, percent, position and facing. Verify one input's mapping
and correct startup before adjusting spacing/timing. Change one value per trial;
repeat both sides, misses, target loss, hitstop, interruption and manual takeover.
Compare offline/online only with separately authorized device trials.

The six automatic events are roll, spot dodge, air dodge, shield grab, shield
backup and after avoiding a grab; ledge Roll is separate. `auto_grab` is retired
and rejected. Host data/tables do not prove native delivery or matchup reliability.
See [Calibration cards](CALIBRATION_CARD.md) and [fighter data](FIGHTER_DATA.md).
