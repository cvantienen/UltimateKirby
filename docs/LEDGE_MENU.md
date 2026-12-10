# Saved ledge menu

Supplied-file values below are existing documentation snapshots, not reverified
deployment assets; inspect your active SD file. Rust/parser behavior is source-checked.

See the [complete editor action cheat sheet](EDITOR_ACTION_CHEATSHEET.md) for
every picker entry, its behavior, corresponding file syntax and examples. A
[styled searchable/printable table](EDITOR_ACTION_CHEATSHEET.html) is also available.

## Which menu and defaults am I using?

There is one unified menu in the Standard build. Actual Training Mode enables
its editing tools; other battles retain the same menu and saved choices without
Training-only editing. Every battle starts hidden. Minus opens/closes the menu.
A stock loss does not reset session choices; confirmed match end does.

Do not confuse Rust startup defaults, the editor's new-action presets, a saved
`default = true` recipe and your actual supplied SD file. Without a settings
source, Rust `LiveConfig` defaults Auto-tech/Auto-mash/Auto-DI/Auto-SDI OFF.
Configured values can change that. The supplied universal source explicitly
sets Auto-tech/DI/SDI ON and mash OFF, unlike the missing-setting fallback.
Per-fighter overrides still apply; supplied Lucina disables DI/SDI.
Menu construction starts Auto react, Grab
avoidance and Automatic grabs ON, then live startup settings/resolvers apply;
a mode with no matching recipe does not invent a custom response. Current live
Auto react has six events, no `auto_grab`, and no live legacy priority list.

The Standard build retains all valid `test...` IDs and `[TEST]` labels as ordinary
recipe choices. There is no build-specific catalog filtering. The retired Perf
and performance-log controls are not menu options. Diagnostic evidence does not
guarantee native acceptance, hit confirmation or hardware crash resolution.

The same category-based menu is used in Training and other battles. **Minus**
opens/closes it. **Hold L + D-pad** to move through rows or change values;
**L + ZL** cycles categories. Tap **L + R3** to select, or hold it to open
**Actions**. Without L, controller buttons retain their gameplay assignments,
including bare R3's default Ledge/Spacing mode swap. Navigation owns only its
controller inputs and does not change native physics or move data. Training
enables recipe editing, testing and saving; those tools are unavailable in other
battles. Appearance settings remain available in the same menu.

The separate tiny bottom HUD shows only the selected **Ledge / Spacing** mode,
with colored text on a dark translucent background. It remains visible when L is
released or the menus are hidden; outside battle or with the runtime disabled it
clears. Placement is screen-relative near the configured player's damage panel,
not attached to native damage UI objects; verify alignment in-game, especially
with alternate HUD layouts, teams or more than four players.

Ground and air automatic-retreat stick caps are editable independently under
**Fighter settings**, shown as percentages. See [Auto spacing](AUTO_SPACING.md)
for their input-only meaning and saved keys.

### Faster Training navigation

All selector pages use **Up/Down for rows** and **Left/Right for values**;
there is no axis swap between the older full page and grouped categories.
Press **ZL/ZR** on a selector or fighter settings page to switch directly between
**Ledge / Buttons / Reactions / Assists / Fighter**, without scrolling to the top.
The compact ledge home and its existing page links remain available.

Hold **R + Up/Down** to jump eight rows, or **R + Left/Right** to jump eight saved
choices on Training selectors. Fighter settings use **R + Up/Down** to jump eight
visible settings, stopping at either end. Hold ordinary directions for accelerated
scrolling or numeric adjustment; boolean settings still change once per press.
The rule list supports **ZL/ZR** or **R + Up/Down** for bounded eight-row jumps.
These shortcuts never save, delete, or reorder a sequence.

Inside the recipe editor the established shortcuts remain unchanged:
**ZL/ZR** moves between sequence steps; **R + Up/Down** reorders a step;
**ZL+ZR** opens Step tools. **B/R3** backs out without saving, retaining the
session draft; **Y alone** saves. Navigation controls stay owned through release
so they cannot accidentally become gameplay inputs when closing the menu.

Training retains the full layout: the ledge home has **Button recipes** and
**Assist modes** links (A/R3 or Left/Right opens them), **R3** edits,
**Recipe options** inside Step tools manages Add/Duplicate/Rename/Delete,
**Y** saves immediately, and **X** tests inside the editor. In the compact
selector **L3** tests/stops the highlighted recipe. Unsaved Training drafts can be selected
for testing but are discarded when the match ends. Save before leaving Training.
Outside active battles, hold Plus+Minus together for 0.35 seconds to toggle the
runtime master, then release both before another toggle. The independent match
lock blocks this gesture during play even when the master state is OFF.
A small top-left **Kirby Assist: ON/OFF** confirmation appears for 1.8 seconds,
then clears so it does not remain across unrelated screens.
**Auto-mash** is now an editable **ON/OFF** row, shared across fighters and
preserved through stocks, then reset to its normal startup setting next match. Minus does not
change mash. Disabling mash releases its cached input without disabling tech.

Default-layout L runs selected Ledge/Spacing, not an editable trigger row.
Bare R3 defaults to L mode swap; other empty slots use Default (`normal`, stable
ID `__normal_button`). Explicit saved defaults/manual recipes take precedence.
No automatic Up→R3 migration occurs; resolve saved conflicts explicitly.
`short_hop:1` is a separate tape. Release navigation keys before gameplay.

The menu uses a translucent dark rounded card with distinct category accents:
sky blue for Ledge, lavender for Buttons, amber for Reactions, rose for Assists
and green for Fighter settings. Selection, saved/unsaved feedback and list position use
text cues as well as color. The bounded navigation area keeps long lists compact. The Standard build uses one menu layout. Compact shows the selected option for every row. The wider
editor keeps numbered action summaries and their settings together, marks edited
steps, and highlights the exact selected value. The pinned header identifies
**STEP N / M** while the action list scrolls. **Action slots** at the bottom
expands the editor up to 32; reducing it removes only unused trailing slots.
No images, animation, font loading or additional UI library is used.

Every battle begins hidden. Visibility persists through
stock loss and closes outside battle. In Training, editing also works during entry/countdown once your fighter is
known. Lines are rebuilt only on selection revisions. No emoji font, texture,
asset loading, animation or live gameplay read was added; actual rendering cost
still needs device measurement. No native calibration-result card/stream is implemented in current source.

Move labels are shown exactly as authored in the fighter's sequence file, for
example `Down tilt`, `Forward smash` and `Shield > Up-B`. The former compact
display aliases (`Dtilt`, `SH Zair`, `Homing Msl` and similar) were removed, so
a name now reads the same in the menu, in the sequence file and in these docs.
Renaming a choice therefore changes only its label; move IDs, functions,
selection order and timing are unaffected.

Move names show the saved action without appended coverage estimates. The old
spacing-hint helper remains available in source but is no longer called by the
menu. This display behavior does not alter response timing, selection order or
input behavior.

The five ledge lists remain fighter-specific. Onstage
[roll reactions](ROLL_READ.md) use saved sequences and do not change the ledge
Roll list. The old
Y native combo/Finisher selector and binding remain removed. The compact selector
and editor use directly linked pages: five ledge lists, fighter-specific X/Y/D-pad
bindings, and available mode ON/OFF settings. Button choices include saved inputs and supported built-in roles. The editable B-reverse starter is an input tape, not a hidden D-pad command; ledge trump is a selectable built-in role.
No universal button recipes or shared edit cache remain. Menus are available
only in battle; arena/character-select editing and its SDK capture hooks are removed.
Automatic whiff punishing and auto-duck have been removed.

**Auto-reflect** appears in Assist modes only for a supported fighter with an
explicit `reflect_default` setting. Game & Watch is the first configured fighter,
enabled at startup in his supplied file. Left/Right toggles the current match's
mode; Training's Fighter settings edits and saves its startup default, prediction
envelope and timing allowance. Other fighters never inherit Bucket input.

This mode watches eligible incoming weapon/item hitboxes and requests Down+B
only from native-ready movement, ordinary jumps/falls, or its own already accepted
Bucket. It yields to manual action buttons, held shield, committed punishes/grabs,
safety, editor/preview controls and all held/toggled ledge trapping. Grounded rear
shots may require a confirmed turn first; rear shots in the air do not trigger it.
Full Bucket, catch/reflect/end states, lost threats and interruptions release the
request. It never automatically discharges oil. See
[projectile configuration and limits](SEQUENCE_FILES.md#automatic-projectile-reflection).

All five ledge response lists are built exclusively from the selected fighter's
validated in-memory `sequences.txt` definitions on activation. File order,
`name`, `default`, `start_delay` and ordered actions define
the menu and its behavior. No compiled choices are appended and missing entries
have no fallback. Changing a selection caches that file timeline; no files or
strings are read while playing. Diagnostic `[TEST]` sections are ordinary file
choices available in Standard. See [the action/timing guide](SEQUENCE_FILES.md).
Long editor recipes
scroll vertically while the selected step remains identified in the pinned header.

The adapter caches labels until a menu revision and resolves response metadata
only after fighter/choice changes. Drawing reads a cached snapshot, with no
native fighter or opponent queries. Full ledge/movement observations, including
ground-support rays, run only while ledge or trump needs them. Enabled
Roll reactions use shared opponent observations without ground rays.
A released trigger still permits an in-flight trump to finish. Active
move timing is not throttled. Baseline mash, tech and SDI remain automatic.

This caching limits repeated configuration work; device heat and frame time
have not been profiled. Source edits do not update an installed NRO. See
[current controls](CONTROLS.md) and [fighter guides](FIGHTERS.md); rebuild and
install separately to use source changes.


## Frozen diagnostic calibration results

Current source does not implement native calibration-result/log delivery.
Historical result-card/RAM-stream descriptions are not available controls; desktop
archives are separate tooling. See [monitoring status](TRAINING_MONITOR.md).

Minus closes immediately without discarding selections. Kirby has Idle crouch;
Kirby/Yoshi/Lucina support directional Tilt face tuning. Inputs remain subject to
native readiness, mapping, ownership and current mode admission.

## Shared editing and save limits

Standard uses the Training-only recipe manager. **Y Save**
starts one temporary worker immediately in Training; there is no pending-save
queue or outside-battle wait. While a save runs, the visible editor waits without queuing invisible edits
or repeated Save/Delete requests. Other explicit save requests are rejected
as busy; no second snapshot is retained. Keep Smash running until
success or error appears. SD reads, validation, backup and verified replacement
run on that worker, not on the input/render callback. Its 2 MiB stack is released
after completion and worker cleanup.

An available local Training editor can save even while gameplay input is
temporarily unavailable. Press **Y alone**; holding another button shows a
release-buttons message instead of silently ignoring Save. This also applies
to Step tools and input pickers. Saves remain unavailable outside Training.
Large valid files keep their compact layout if decorative section headings
would exceed 512 KiB; formatting does not reject an otherwise valid edit.

In **Step tools → Recipe options → Save as startup default**, the current recipe is saved and its category
gets exactly one `default = true`; other choices in that fighter/category become
nondefault. This works for ledge and button recipes. The permanent Default built-in
and untouched empty Custom template cannot be saved this way. See
[save safety](SEQUENCE_FILES.md#in-game-save-safety).

Successful writes replace the compact indexed saved catalog on the save worker.
Only the selected fighter expands owned live recipes and automatic rules; other
fighters retain dormant definitions. Fighter changes release the previous live
menu and rule cache. Diagnostic names are copied into bounded owned labels so
reports remain valid after those menus are released. At match end all per-fighter
menu records, selections, drafts, Undo, name edits, temporary mode toggles and
render snapshots are released. Death/respawn alone does not discard them; cleanup
waits for the existing match guard to unlock. Fresh matches load current saved
recipes/defaults from the catalog, without gameplay SD reads or repeated static
menu publication. The startup reference data and saved catalog remain loaded as
configuration. External FTP edits still require restarting Smash.

Explicit **Check** actions can require grounded/airborne states, shielding,
facing-relative enemy position or horizontal distance. Zero wait requires the
condition immediately; a positive wait bounds the wait and ends the remaining
recipe on failure. A true check continues on the same update. These use copied
facts without new native queries; enemy checks require a fresh observation of the
same target. See [checks and button holds](SEQUENCE_FILES.md#editing-button-holds-and-checks).


## Beginner walkthrough: create, test, name and save

1. Enter actual Training and press Minus. Pick an opponent ledge situation or a
   manual Button recipe row. R3 opens its editor; editing the built-in opens a separate
   Custom draft rather than destroying the permanent built-in.
2. Up/Down focuses an action. A → Choose action opens the picker; Left/Right
   changes group, Up/Down highlights, A applies, B cancels. New actions preserve
   compatible settings/delay, but Short/Full hop choose their 1/4-frame presets.
   Imported inputs retain original payloads and can be selected again.
3. Adjust **Delay before**, **Hold input for**, axes/direction and other fields
   with Left/Right. Delay is neutral time before the action; hold is its input
   time. Grow Action slots only as needed; delete unused Empty slots before Save.
4. X tests explicitly. In compact Training L3 tests/stops; R3 edits. Preview is
   not automatic ledge trapping and does not turn a mode ON. Native acceptance
   can still fail; stop the test before changing context.
5. A → Recipe options → Rename edits the label. **Alphabet**: Left/Right moves
   the cursor, Up/Down changes a character, X inserts a space after it, A erases
   a whole character, ZL switches to predefined terms. **Terms**: Up/Down replaces
   the label with a term. Y accepts the name **in memory**, B cancels. Then Y
   again in the editor saves. Unicode is retained/edited on character boundaries;
   the limit is 64 UTF-8 bytes, not 64 arbitrary non-ASCII characters.
6. Y **alone** saves; release other buttons. Wait for success/error. One exact
   validated snapshot is written; busy requests are not queued. Undo changes
   memory, not a completed save: Save again to persist the undone version.
7. Manual Recipe options → Save as startup default saves the draft and clears
   other defaults in that fighter/slot. Active assist rules cannot use it. Add
   makes a blank draft, Duplicate a separate identity; neither persists until
   Save. Delete requires A confirmation then starts its write; B cancels first.

Copying keeps destination name/reaction/activation, but source actions, holds,
start/timeouts and `ground_only` can come with the tape. Review safety after copy.
Step clipboard carries one action and before-delay. One Undo snapshot is not a
multi-step history. No cross-fighter copy is implicit. Release menu command keys
before gameplay; their quarantine prevents a held navigation key replaying.

### Example: two distinct presses in the editor

Choose Neutral A / Nair in step 1 with hold 1. Insert another Neutral A / Nair
with hold 1 and Delay before 2; set start delay 2. File equivalent:
`start_delay = 2` and `actions = press:a:1, wait:2, press:a:1`. The release gap
creates another edge; adjacent A steps merely hold A. Test, name, Save and wait.
This schedules inputs, not a promise that two native jabs occur.

## Faster recipe editing

The Standard build share the same editor controls and wider corner-anchored editor card.
The selected step expands its settings onto separate lines; other steps stay
compact. The pinned step header and scrolling focus identify the current value.
Compact ledge selection and its gameplay controls are unchanged.

| Editor control | Action |
| --- | --- |
| A | Open Step tools for the current step |
| ZL / ZR | Jump directly to the previous / next step, skipping its settings |
| Hold R + Up / Down | Move the selected step up / down; its delay/settings move with it |
| Up / Down | Select a field; holding scrolls faster |
| Left / Right | Adjust the field; numeric holds accelerate |
| B | Back to parent tools; from editor fields, back to the selector |
| R3 | Done: return to compact or the assist rule list, closing any popup |
| Y / X | Explicit Save / Test of the current recipe, including from Step tools/pickers |

Step tools offer **Choose action**, **Insert before**, **Insert after**,
**Duplicate step**, **Move up/down**, **Delete step**, **Undo last edit**,
**Copy step**, **Paste step before/after**, and **Recipe options**. The step
clipboard carries the action, settings and before-delay between this fighter’s
recipes in the current editor session. Pasting uses the same limits and Undo
as other edits. Recipe options opens rename/add/duplicate/delete/default controls.
Delete removes the selected action and its own delay, shifting later steps
without changing their settings. Insert creates a blank slot without adding
frames. Duplicate copies the selected action and delay. Limits are checked
before changes are accepted; the previous recipe stays intact on rejection.
Undo stores only one previous recipe snapshot for that fighter's editor and
covers numerical, action-selection and structural changes. It is not an
unbounded history and does not undo a completed SD save automatically; press Y
to save an undone recipe if desired.

Choose action opens presets grouped as attacks/aerials/tilts,
jumps/jump attacks, specials, defense, movement, controller inputs, checks and
repeated taps. Each fixed entry appears in one category; dynamic saved inputs
remain in their separate group.
**Left/Right** changes group, **Up/Down** chooses an action (hold to scroll),
**A** applies, and **B** cancels. Browsing and cancelling do not change a recipe;
reselecting its current action preserves customized values. Choosing a different
action keeps the selected step’s delay and, where compatible, its hold duration.
Short/Full hop explicitly choose 1/4-frame pulses. Selecting a saved imported
input restores that saved payload, including its hold duration.
**B** returns to the parent tools or editor; from editor fields it returns to
the selector. Onstage reaction pickers omit actions requiring a ledge anchor. Opponent-facing blocks remain available; ledge-facing blocks do not.
Save/Test rejects incomplete conditional blocks and invalid reactions without
starting playback or writing a file; an incomplete draft suspends only its own
automatic rule. Rename preserves existing Unicode characters and edits whole
characters; X inserts after the cursor, with the existing 64-byte name limit.

**Buttons** on an input opens eight independent A/B/X/Y/L/R/ZL/ZR toggles.
Use A or Left/Right to toggle, Up/Down to select, and B to return. **Controller
input** also exposes both sticks and their independent screen/facing/opponent
horizontal references, allowing movement + C-stick + buttons simultaneously.
This is canonical input; the game’s configured mappings/state determine the move.
There are no separate duplicate Hold A, Fsmash/Usmash/Dsmash, Dash+A or specific
button-combination shortcuts. Choose the combined A entries or Controller input.
Legacy saved actions remain compatible. The legacy Ledge fallback direction is
not offered for new selections; use Toward saved ledge when that is intended.

Picker processing runs only in the editor. Idle tool/picker frames reuse cached
UI text; no new gameplay observations, native hooks, polling workers, files or
background processing are added. Edits touch at most 32 slots. The one undo
snapshot is allocated only by an edit . Existing save behavior and gameplay clocks remain unchanged. Controller input
uses the existing literal timeline and mapper, with no readiness checks or game
writes; target-based references use the existing observed opponent. Source checks cannot replace on-device layout/performance testing.


## Copy another recipe as a template

Open the **destination** recipe with R3, press **A**, and choose **Copy recipe
from...** in Step tools. **Left/Right** selects any of the current fighter's
five ledge categories or eight button categories, skipping empty groups;
**Up/Down** chooses a source.
**A** replaces the destination's complete action sequence and timings in memory;
**B** cancels. Use Undo last edit if needed, then **Y** explicitly saves.
To create a new option rather than edit an existing one, use Step tools →
Recipe options → Add first, or
open a Custom template, then copy into it.

Copies include all actions, before-delays, sequence start delay, timeout and
spatial timeout. Unsaved source edits are used. The source recipe is untouched;
the destination keeps its name, identity/default selection and independent Run
once / Loop while held setting. A ledge destination never gains button looping.
Default built-in, empty templates, deleted entries and the destination itself are
excluded. Sources are limited to this fighter; no cross-fighter lookup occurs.

Only source identities/names are collected when explicitly opening the chooser.
Actions are resolved on confirmation, not copied into a retained roster. The
chooser list is freed on apply/cancel/editor close or input reset, . Idle frames do not rebuild it. Copying
uses the existing bounded Undo and Save paths without files, game queries or
additional background work.

## Hidden-menu work

Menus/editor tools are battle-only and editing/testing is Training-only. Hidden
menus skip drawing; cached UI work is not proof of zero rendering cost or a heat
fix. The outside-battle master gesture remains independently match-locked.
Save completion and match cleanup use existing guarded callbacks, not draw-time
file I/O. Current source has no native telemetry/logger transport.

## Reaction recipe settings

Current automatic recipes are grouped under **Assist modes → Auto react →
L3/R3**: enemy roll, spot dodge, air dodge, shield Grab, assisted-grab-dodge
follow-up and shield backup. Automatic grabs and Grab avoidance open subsets of
those same recipes. One saved recipe per event; + Add chooses only a missing
event. Current automatic grabs start only while shielding, not an unshielded
approach. A/R3 edits, X adds, Y manages and B/L3 returns. The simple editor exposes
maximum X and height, not legacy priorities/state/side/toggle fields.
See [current rule setup](REACTION_RULES.md#configure-in-training).

### Reaction activation groups

Simple events use their assist's ON/OFF control. Retained long-form toggle-group
metadata is dormant model/grammar, not live button reservation or priority
arbitration. Ordinary ledge/button editors do not expose reaction tagging.
Template copying preserves destination reaction/activation/identity.

## Fighter settings in Training

Open **Minus → Fighter settings** on the ledge home, then press **Left/Right**
or **R3** to enter. This separate page exists only in Training, in the Standard build.
Up/Down selects a setting; Left/Right adjusts it, **X** restores that setting's
configured startup value, **Y alone** saves the fighter's overrides, and **R3** returns
to ledge choices. Minus closes. Existing defaults and each explicit recipe's
movement/timing values remain unchanged unless edited. Ledge, button-sequence and reaction-rule responses are
suspended while this settings page owns the controls.

| Setting | Meaning |
| --- | --- |
| Walking stick % | Baseline for the restored legacy walking curve: partial horizontal input uses a slightly lower cap, and full horizontal stick uses 50%. Fine input and crouching are preserved. |
| Grab reach estimate | 1–60 world-unit estimate used by `grab:fighter_range` and derived grab-approach calculations. Does not extend an actual grab. |
| Ledge acquire X / Y | Horizontal/vertical target acquisition limits, used when **Use acquire/follow limits** is ON. |
| Ledge follow X / Y | Limits for retaining an acquired ledge target, with that same switch ON. |
| Ledge stand distance | Stop gap for held ledge-binding manual walking toward the known ledge; also the automatic stance offset. Toggling autopilot ON alone does not limit movement. |
| Auto-position stick % | Stick strength for that automatic stance path. |
| Manual walking cap | Existing manual-spacing switch; ON permits the walking-speed cap. |
| Auto ledge stance | Existing automatic positioning switch. Eligible automatic positioning also requires manual spacing OFF and acquire/follow limits ON; file recipes continue to own their movement. |
| Use acquire/follow limits | ON enables the four distance limits. OFF retains existing distance-agnostic tracking. |

Each field shows its configured value and whether it uses a default or an override.
The displayed walking baseline uses the legacy curve, including its 50% full-stick
cap. Saved values above 45% remain accepted but clamp to 45% for the partial-stick
baseline. The previous exact-cap override has been removed.
Distances use world units; percentages limit simulated analog input, not native
fighter speed. Explicit `walk`, `drift`, grab numeric checks and other recipe
parameters retain their own values. Startup/delay/frame timing remains in recipes.
Additional analytical settings are exposed where relevant to the fighter:

| Setting group | What the values mean |
| --- | --- |
| Shield warning X/Y and scan X/Y | Approach warning envelope and candidate cutoff, not attack reach. |
| Shield body width/height/depth | Estimated controlled-fighter envelope used for incoming-hit prediction. |
| Shield forecast and tail hold | Prediction horizon and brief retention after a threat. |
| Grab-dodge padding/height | Extra contact allowance and vertical tolerance around attacker grab estimates. |
| Tech body/probe offsets and padding | Read-only floor/wall/ceiling prediction probe placement. |
| Crouch range/height | When the nearby-opponent crouch helper can apply. |

Unedited values preserve the existing policy. Some defaults are generic
estimates, not measured hurtbox dimensions; move/grab facts use fighter reference
data where available. These settings change the assist's decisions, never actual
hitboxes, grab length, movement physics or native move timings. Current simple-event X/Y limits remain separate from fighter tuning; legacy
side/priority metadata is dormant.

Y uses the existing one-at-a-time Training save worker and the same verified
`sequences.txt` temporary/backup replacement. There is no autosave, new hook,
background polling or new opponent scan. Overrides are resolved with selected
recipes on configuration changes; matches reuse copied numbers. Enabling existing
automatic positioning can enable its existing collision work. The page itself
adds no collision work, and unedited settings preserve prior behavior.

The **Ledge trap mode** switch keeps the assist active without holding the ledge binding. That binding remains
reserved; with the toggle ON it adds the manual walking limits without restarting
the already-active autopilot. Either activation source disables Auto react,
automatic grabs/shield backup and grab avoidance, including their opponent searches.
Their saved switches stay unchanged; fresh checks resume when both ledge sources are OFF. Always-on assist continues the existing tracking/defense work; it has a
larger active duty cycle than holding the binding only at ledge. CPU observation timings
alone cannot establish total console load or explain temperature.

<a id="manual-walking-stop-distance"></a>
### L and the autopilot toggle

| Ledge trap mode toggle | Ledge binding released | Ledge binding held |
| --- | --- | --- |
| OFF | Ledge autopilot inactive | Ledge tracking/responses plus eligible grounded walking-speed and ledge-gap limits |
| ON | Ledge tracking/responses active; no manual walking limits | Same ongoing autopilot plus eligible walking-speed and ledge-gap limits |

The original walking curve is restored: fine input/crouching is preserved,
partial input uses the configured baseline minus 0.02 (clamped 0.1–0.45), and full
horizontal stick uses 0.5. Ledge stand distance releases only outward walking input
near an already-tracked ledge, using copied velocity for a small look-ahead.
Walking away remains available. No known ledge means no distance stop; momentum
can carry the fighter beyond the gap. Explicit recipe movement, attack direction
and existing post-response hand-back retain their priority.

The assigned ledge-binding source is consumed with the menu hidden and on both
unified menu pages, including R3 transitions, preventing its native game
action from leaking. Compact navigation pauses/resumes held ledge-binding readiness; full editing suspends
playback. While the toggle is ON, pressing L does not cancel/restart a running
ledge response. Existing passive ledge shielding, when enabled in configuration,
follows effective autopilot activation rather than requiring physical L.

Held L and toggle activation feed one assist; no duplicate tracker is started.
B inputs explicitly requested by a recipe remain available. The distance stop
uses the known anchor and existing local observations, with no new ledge search.

### Editing hints and settings-save isolation

Training recipe editors, step tools and add/rename/delete dialogs show their
control hints again. Fighter settings keeps navigation/reset/save/back hints
visible alongside save status. Quick gameplay selectors retain their compact
presentation; hint strings are cached when the menu changes.

On Fighter settings, release other buttons and press **Y alone** to save. A chord
is rejected with an on-screen message. A settings-only save uses the same temporary worker and verified canonical-file
readback/replacement. The worker validates all recipes and reloads saved configuration;
changing fighter settings does not rewrite authored recipe actions. A menu edit,
a disk save and live startup/current switches are separate states.

### Saved-ledge directions and facing blocks

In a movement step, change **Direction** to **Toward saved ledge** or **Away from
saved ledge**. Existing strength/duration/distance controls still apply. The
**Conditions / checks** picker also contains **If facing ledge**, **If back to
ledge**, and **End facing block**. Place actions between each opening marker and
its end marker. Only the block matching your sequence-start facing executes.
No nested blocks; missing anchors stop safely. See
[facing-dependent recipe examples](SEQUENCE_FILES.md#facing-dependent-ledge-recipes).
These use copied facing/position and the existing anchor, with bounded forward
skips; no new hooks, SD reads, collision searches or automatic move-data changes.

### Repeated saves without edits

Y on an unchanged saved recipe reports **Already saved; file unchanged**.
Validation/readback still refresh the saved baseline without replacement or backup
rotation. Actual edits/renames/deletes/default changes use the normal transaction.
Do not infer crash resolution from a successful save.

### One response per ledge visit

A get-up response is consumed when that visit first starts its selected recipe.
Releasing/reholding the ledge binding, a menu edit, or another assist interrupting it cannot
restart the same visit's sequence just because the opponent is still standing
with a recorded previous get-up status. An already-handled visit waits for a new
ledge visit rather than reserving another response. The original response's
inputs/timing are unchanged while it remains active.

A newly observed ledge grab rearms the opponent. A newly entered native cliff
get-up state can also establish a visit when its hang was missed; a standing
fighter's previous-status field alone cannot. The tracker holds at most eight
small opponent records, uses existing observations, and is cleared for a new
match or controlled fighter/object. Explicit editor tests and button-loop recipes
keep their independent activation behavior.

Held-L walking uses only the current/most recently observed opponent cliff
position retained by this tracker. It never falls back to the automatic stance
finder or a platform-floor edge. The remembered edge survives L release and
ordinary assist cancellation within the match. A newly observed visit with no
known anchor clears the old edge until an actual cliff position is observed.
No anchor means speed limiting only; no guessed distance stop. No additional
stage probes, roster scans, save workers or physics changes are introduced.

### Save worker lifetime

Explicit Training saves retain their temporary worker handle until it exits.
Cached menu-text replacement and cleanup are deferred during the save; the
existing panel stays visible, and visible-editor inputs wait without queuing
hidden edits or another held Save. Normal gameplay detection is not paused.
Completion polling checks that the worker has finished before joining it; file
I/O stays off the input/render threads. Match-end cached-text cleanup is retried
once saving finishes. Temporary-file verification and recovery backups remain.

This hardening addresses the observed save-start/menu-text destruction overlap.
The crash report showed a null write while freeing cached C strings;
on-device confirmation is still required to establish that the crash is resolved.

### Training frame references

While editing a recipe, focus a move or its settings to see the selected
fighter's startup, active frames, total frames and landing lag (when available).
The action picker previews the highlighted move before applying it. Ground/air
aliases show both move references; specials label the referenced form. Missing
or ambiguous data is not substituted with another fighter's timing. Editing
custom stick values can make an input ambiguous, in which case no named-move
hint is shown. Hold duration is controller-input time, not attack startup.

Neutral get-up, ledge roll, jump and get-up attack recipes also show a cached
roster average for total duration and invulnerability end, with the total-duration
range. These are reference entries, not the current opponent's exact timing or
a countdown from recognition. Actual invulnerability and recovery can vary.
Existing sequence schedule hints still describe input delivery only.

References use the already compiled fighter tables. Their text is rebuilt with
the existing menu cache on selection/edit changes; the small roster summary is
computed once lazily. No new hooks, opponent scans, file reads or gameplay-frame
calculations are added. Help visibility follows the saved appearance preference; hints never change saved recipes or automation.

Saves use one immediate worker, not a queue; current plugin exposes no diagnostic stream for worker statistics.

### Legacy separate assist rule lists (not current live unified lists)

Historical Roll/OOS/Spot punish/Grab dodge priority lists are not current live
instructions. Current Auto react has six events and one recipe per event; Automatic
grabs and Grab avoidance open subsets of that catalog. Rules stay out of manual
ledge/button selectors and cannot become manual startup defaults.
See [current reaction controls](#reaction-recipe-settings) and
[retained grammar](SEQUENCE_SYNTAX_CHEATSHEET.md#legacy-reaction-grammar-accepted-does-not-mean-active).

### Cached text after saving

Save-safe menu snapshot ownership does not establish hardware crash resolution.
Only complete snapshots of the current fighter/session are displayed; contention
retains the last complete snapshot. Backup/readback and worker isolation remain.
See [fighter settings](FIGHTER_SETTINGS.md) for accepted keys; retired punish/roll
fields cannot activate current simple-event automation.

## Non-Training selector refresh and switching

Outside Training the selector changes saved choices/modes, not drafts or files.
Cursor movement can reuse cached text; actual choice/page/mode changes refresh it.
Hidden menus skip drawing and session-generation checks prevent stale snapshots.

Opening/navigating/closing the selector does not cancel a committed held ledge
response; changing its recipe/mode cancels old pending input. Explicit button
previews stop on menu takeover. One-choice cycling is a no-op; toggles change
once per press. Release navigation keys before gameplay.

Training compact: L3 tests/stops, R3 edits; editor X tests. Hidden R3 defaults to
L mode swap, others to Default after saved defaults/manual recipes resolve.
Fixed L has no editable binding row. No measured FPS/temperature claim follows.

## Menu maintenance checks

Leaving Training permission closes tools/lists/dialogs/previews and restores
manual selections; drafts remain until confirmed match cleanup. No edit/save tools
become available in non-Training battles. B/L3 returns from reaction lists to the
same assist row; + Add offers missing events only. Fighter settings returns home.

Closing hides immediately; save-safe cleanup releases snapshots without blocking.
Master/match checks do not depend on menu visibility. Every battle starts hidden;
Minus controls visibility thereafter. Host checks cannot verify native renderer,
input acceptance or hardware cost. Generic templates remain inert and copy only
into explicit destination drafts.
