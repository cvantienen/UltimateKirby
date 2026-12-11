# Saved ledge menu

[Controls](CONTROLS.md) owns physical mapping and runtime activation;
[Sequence files](SEQUENCE_FILES.md) owns syntax, timing and save safety;
[Editor action reference](EDITOR_ACTION_CHEATSHEET.md) lists picker entries.

## Availability and navigation

One Standard menu is available during battles. It starts hidden every match;
**Minus** opens/closes. Choices/toggles survive stocks, not confirmed match end.
Actual Training permits editing, testing and saving; other battles allow only
saved choices/modes and appearance. No title/Arena/character-select editor.

**Hold physical L for all menu navigation and commands**, including Training.
Without L, buttons retain gameplay assignments. The tables and walkthrough below
omit this common modifier: for example “Y Save” means **L + Y**, with all other
command buttons released. Minus and compact **L3 Test** work without L. Use Actions when a
shortcut overlaps page navigation.

| Control while holding L | Behavior |
| --- | --- |
| D-pad Up/Down | Previous/next row or editor field; holding accelerates |
| D-pad Left/Right | Recipe/numeric adjustment; mode ON/OFF changes once per press; fighter booleans use R3 |
| R3 | Select/open focused page, recipe, rule, or boolean; not a hold-to-open Actions chord |
| ZL | Next category; Fighter settings advances available setting groups first |
| ZR | Open/close Actions; Up/Down selects, R3 confirms |
| R + D-pad, selectors | Jump eight rows/choices; does not save or reorder |
| R + Up/Down, Fighter settings | Eight successive visible rows; navigation wraps |
| R + Up/Down, rule list | Jump eight rules, bounded at the ends |
| B / Actions → Back | Return without saving |

Categories: **Ledge, Buttons, Reactions & Assists, Fighter settings, Appearance,
Battle logs**. Battle logs is read-only current recorder status, not Perf or a
calibration stream. Appearance is separate saved `menu.json` preference data.
ZL's category handler has precedence over editor shortcuts; **Actions → Previous
step / Next step / Step tools** avoids that conflict.

The compact selector contains Neutral, Jump, Roll, Getup Attack, Drop. Button
choices are fighter-specific X/Y, four D-pad directions, L3/R3. There are no
editable trigger rows. Empty R3 uses L mode swap; other empty slots use Default
(`normal`). Saved choices win; no automatic conflicting-slot migration occurs.
Default is not `short_hop:1`, which is a literal tape.

## Selections, status and limits

Ledge choices come exclusively from the selected fighter's startup-validated
`fighters/<name>.toml`; missing rows mean no response, never a compiled fallback.
Shared settings/templates come from `config.toml`. Labels retain authored names;
`[TEST]` entries remain ordinary choices. Onstage Auto react rolls and ledge Roll
are separate. Current six-event recipes have one recipe per event, no live rich
priority selector. Mode ON does not invent a tape or guarantee acceptance.

Settings, actual installed files and current switches may differ. Existing
supplied-value snapshots are not reverified here. Rust tech/mash/DI/SDI fallback
is OFF; the documented supplied tech/DI/SDI snapshot is ON, mash OFF. See
[settings defaults](SETTINGS_REFERENCE.md). Counter is Lucina-only, reflector
Game & Watch-only; retained labels do not supply a native adapter.

The translucent panel uses category accents plus text cues for selection,
saved/unsaved state and list position. The editor pins **STEP N / M** while its
bounded list scrolls; **Action slots** grows to 32 and shrinks only empty trailing
slots. Help follows saved appearance preference, while save/errors remain visible.
Hidden menus skip drawing; cached snapshots are not measured FPS/heat evidence.

A separate small **Ledge / Spacing** indicator remains visible during battle,
including with L released. Outside battle/master OFF it clears. Placement near
the configured player's damage panel is screen-relative, not attached to native
HUD objects; alternate HUD/team/many-player alignment needs device checking.

## Save and session lifecycle

Training **L + Y**, or **Actions → Save sequence / Save fighter settings**, starts
one immediate short-lived worker; busy requests are rejected, not queued. Wait
for success/error before leaving or another operation. No autosave on selection,
Test, Back or Minus. One exact validated snapshot is written, verified and
published; no SD parsing/writes occur on input/render callbacks.

**Recipe options → Save as startup default** saves current actions/name/settings
and clears other defaults in that fighter/slot. It is not available for active
assist rules, permanent Default or untouched empty Custom templates. Ordinary
Save is separate from current selection. Unchanged saves validate/read back
without replacement or backup rotation. Settings-only saves preserve recipe actions.
[Transaction and recovery details](SEQUENCE_FILES.md#in-game-save-safety).

Visible editing waits for completion without queuing invisible edits. Worker
handles/snapshots remain alive until completion; cleanup is deferred if needed.
A completed save remains persistent even if the editor closes. Unsaved match
choices/drafts, Undo, clipboard, names and render caches are freed at confirmed
match end, not death/respawn. New matches resolve current saved defaults.
External replacement requires restart; do not race it against an in-game save.
Host/source checks do not establish that a hardware save crash is resolved.

## Beginner walkthrough: create, test, name and save

1. Enter actual Training and press Minus. Pick an opponent ledge situation or a
   manual Button recipe row. L + R3 opens its editor; editing the built-in opens a separate
   Custom draft rather than destroying the permanent built-in.
2. Up/Down focuses an action. Actions → Step tools → Choose action opens the picker; Left/Right
   changes group, Up/Down highlights, R3 confirms, B cancels. New actions preserve
   compatible settings/delay, but Short/Full hop choose their 1/4-frame presets.
   Imported inputs retain original payloads and can be selected again.
3. Adjust **Delay before**, **Hold input for**, axes/direction and other fields
   with Left/Right. Delay is neutral time before the action; hold is its input
   time. Grow Action slots only as needed; delete unused Empty slots before Save.
4. X tests explicitly. In compact Training L3 tests/stops; R3 edits. Preview is
   not automatic ledge trapping and does not turn a mode ON. Native acceptance
   can still fail; stop the test before changing context.
5. Actions → Manage recipe → Rename edits the label. **Alphabet**: Left/Right moves
   the cursor, Up/Down changes a character, X inserts a space after it, A erases
   a whole character through Actions → Confirm selected item / erase character.
   Actions → Alphabet / term picker switches the naming mode. **Terms**: Up/Down replaces
   the label with a term. Y accepts the name **in memory**, B cancels. Then Y
   again in the editor saves. Unicode is retained/edited on character boundaries;
   the limit is 64 UTF-8 bytes, not 64 arbitrary non-ASCII characters.
6. Y (with L only) saves; release other buttons. Wait for success/error. One exact
   validated snapshot is written; busy requests are not queued. Undo changes
   memory, not a completed save: Save again to persist the undone version.
7. Manual Recipe options → Save as startup default saves the draft and clears
   other defaults in that fighter/slot. Active assist rules cannot use it. Add
   makes a blank draft, Duplicate a separate identity; neither persists until
   Save. Delete requires confirmation (R3), then starts its write; B cancels first.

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

The Standard build uses the same editor controls and corner-anchored card.
The selected step expands its settings onto separate lines; other steps stay
compact. The pinned step header and scrolling focus identify the current value.
Compact ledge selection and its gameplay controls are unchanged.

| Editor control | Action |
| --- | --- |
| A | Manage recipe; Actions → Step tools opens step operations |
| Actions → Previous / Next step | Jump steps, skipping settings; avoids ZL category precedence |
| Hold R + Up / Down | Move the selected step up / down; its delay/settings move with it |
| Up / Down | Select a field; holding scrolls faster |
| Left / Right | Adjust the field; numeric holds accelerate |
| B | Back to parent tools; from editor fields, back to the selector |
| R3 | Confirm/open focused field; use Back to leave |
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
**R3** confirms the focused entry, and **B** cancels; Actions supplies contextual commands. Browsing and cancelling do not change a recipe;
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
Use R3 or Left/Right to toggle, Up/Down to select, and B to return. **Controller
input** also exposes both sticks and their independent screen/facing/opponent
horizontal references, allowing movement + C-stick + buttons simultaneously.
This is canonical input; the game’s configured mappings/state determine the move.
There are no separate duplicate Hold A, Fsmash/Usmash/Dsmash, Dash+A or specific
button-combination shortcuts. Choose the combined A entries or Controller input.
Legacy saved actions remain compatible. The legacy Ledge fallback direction is
not offered for new selections; use Toward saved ledge when that is intended.

## Copy another recipe as a template

Open the **destination** recipe with R3, open **Actions → Step tools**, then **Copy recipe / use template...** in Step tools. **Left/Right** selects any of the current fighter's
five ledge categories or eight button categories, skipping empty groups;
**Up/Down** chooses a source.
**R3** confirms the focused source, replacing actions and timings in memory;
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

## Reaction recipe settings

Current automatic recipes open from **Reactions & Assists → Auto react →
L + R3**: enemy roll, spot dodge, air dodge, shield Grab, assisted-grab-dodge
follow-up and shield backup. Automatic grabs and Grab avoidance open subsets of
those same recipes. One saved recipe per event; + Add chooses only a missing
event. Current automatic grabs start only while shielding, not an unshielded
approach. R3 edits; Actions offers Manage focused rule / Add rule; B returns. Retained list shortcuts are page-specific. The simple editor exposes
maximum X and height, not legacy priorities/state/side/toggle fields.
See [current rule setup](REACTION_RULES.md#configure-in-training).

### Reaction activation groups

Simple events use their assist's ON/OFF control. Retained long-form toggle-group
metadata is dormant model/grammar, not live button reservation or priority
arbitration. Ordinary ledge/button editors do not expose reaction tagging.
Template copying preserves destination reaction/activation/identity.

## Fighter settings in Training

Open **Minus**, hold L, select **Fighter settings** and press **R3** to enter. This separate page exists only in Training, in the Standard build.
Up/Down selects a setting; Left/Right adjusts numeric values, R3 toggles booleans, **X** restores that setting's
configured startup value, **Y** (with L only) saves the fighter's overrides, and **B / Actions → Back** returns.  Minus closes. Existing defaults and each explicit recipe's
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

### Settings-save isolation

Settings edits and save/error status remain separate from the appearance help
preference. Use contextual Actions for commands on the focused page.

On Fighter settings, release other buttons and press **Y** (with L only) to save. A chord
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
calculations are added. Reference/help visibility follows the saved appearance preference; it never changes saved recipes or automation.

Saves use one immediate worker, not a queue; current plugin exposes no diagnostic stream for worker statistics.

## Non-Training selector switching

Outside Training the selector changes saved choices/modes, not drafts or files.
Cursor movement can reuse cached text; actual choice/page/mode changes refresh it.
Hidden menus skip drawing and session-generation checks prevent stale snapshots.

Opening/navigating/closing the selector does not cancel a committed held ledge
response; changing its recipe/mode cancels old pending input. Explicit button
previews stop on menu takeover. One-choice cycling is a no-op; toggles change
once per press. Release navigation keys before gameplay.

Training compact: bare L3 tests/stops; L+R3 edits and L+X tests. Hidden R3 defaults to
L mode swap, others to Default after saved defaults/manual recipes resolve.
Fixed L has no editable binding row. No measured FPS/temperature claim follows.
