# Current controls

Supplied-file values below are existing documentation snapshots, not reverified
deployment assets; inspect your active SD file. Rust/parser behavior is source-checked.

Use this page for physical buttons and mode activation. Use
[Settings and modes](SETTINGS_REFERENCE.md) for the complete configuration
layers, accepted keys, defaults, bounds and extension workflow; use
[Ledge menu](LEDGE_MENU.md) for exact page-specific edit/save controls.

The Standard build includes input-only gameplay assists and ImGui; current native
source does not implement telemetry/log streams or calibration-result delivery.
The retired **Perf** / performance-log controls are not menu options. A mode being ON means its eligibility checks may run, not that a move is
guaranteed. Recipe-driven reactions need a matching saved action tape.

Rust defaults, supplied SD values and current match selections differ. Supplied
tech/DI/SDI are ON but Rust fallback is OFF; mash is OFF in both. Check the active
file, fighter overrides and menu rather than assuming one universal default.

Ledge trump is an assignable **Built-in: Ledge trump**, not the retired standalone
ledge-trump mode. Spacing uses the L mode swap; Counter is selectable for
Lucina. The former universal Auto Defense policy and retired helper bindings
are not live features. Their detailed guides explain
support, prediction and interruption limits.

These bindings describe the current source with the supplied configuration.
Use the selected local controller (`player_index = 0` by default).

While spacing manually with ledge autopilot held, normal horizontal walking is
capped at **0.33** stick; nearly full horizontal input uses **0.50** with the
default config. The fast cap requires at least 95% horizontal and no more than
15% vertical input. Lighter stick inputs and vertical control remain available.

Onstage [roll reactions](ROLL_READ.md) use saved reaction sequences; the old
fixed grab/down-smash selector is removed. The separate ledge Roll row still
controls responses to ledge roll get-ups.

| Input | Action |
| --- | --- |
| Hold L | Run the selected L mode: ledge assistance or auto spacing |
| R3 without L | Default Ledge/Spacing mode swap; saved conflicting R3 assignments are not overwritten automatically |
| L + R3, visible menu | Tap to select; hold to open Actions, without swapping L mode |
| D-pad Up/Down, any selector page | Select the previous/next visible row; holding repeats with acceleration |
| D-pad Left/Right, any selector page | Change the hovered recipe or mode; hold to cycle recipes, but ON/OFF toggles change once per press |
| ZL/ZR, Training selector or fighter settings | Previous/next grouped category: Ledge, Buttons, Reactions, Assists, Fighter; works without scrolling to the top |
| Hold R + D-pad, Training selector | Jump eight rows with Up/Down or eight saved choices with Left/Right |
| Hold R + Up/Down, fighter settings | Jump eight visible settings, stopping at the beginning/end; ordinary Up/Down still wraps |
| ZL/ZR or hold R + Up/Down, Training rule list | Jump eight rules, stopping at the beginning/end; hold ordinary Up/Down to scroll |
| D-pad, recipe editor | Up/Down selects a field; Left/Right adjusts its value. Choose a different recipe in compact |
| D-pad, menu hidden | Current fighter's saved recipe/helper; empty ordinary slots use Default |
| Minus | Open the ledge home from hidden; close from any page |
| Hold Plus+Minus outside battle (~0.35 seconds) | Toggle the entire mod ON/OFF; works on Arena character select/results |
| Hold a retained supported Turbo t-bag assignment (not a fresh picker/default) | Fast crouch/creep; release to stop |
| Auto-mash row, Left/Right | Toggle mash ON/OFF |
| Press X | Current fighter's saved X binding; empty-slot fallback is Default |
| Press Y | Current fighter's saved Y recipe/helper; inspect its row rather than assuming passthrough |
| L3/R3 on a sequence-driven assist in Training | Open its simple event list (one recipe per event) |

The A+B jab-to-grab shortcut and old Y Finisher binding are removed. X/Y/D-pad
and L3/R3 bindings are fighter specific. L/R/ZL/ZR are not custom binding slots.
L retains its legacy fixed walk/ledge role on the default layout; R/ZL/ZR retain
the game's normal configured actions. Old saved trigger-binding sections are
rejected at startup and cannot consume or remap triggers. The internal built-in
`normal` token displays **Default**; literal `short_hop:1` is a separate tape. Configure an explicit tape when you need different input
behavior, and verify the current slot's displayed helper or saved recipe. Recipes run
once per fresh press or loop while held, according to the recipe setting.
Generic button-to-mode assignments are removed;
legacy rich reaction toggle metadata is dormant, not a current runtime workflow. Hard-coded
D-pad slide, B-reverse and Down-trump bindings are removed.

Training sequence assists open the simple event catalog with L3/R3: Up/Down
selects, A/R3 edits, X adds, Y manages, B/L3 returns. Editor Y saves; current
catalog has one recipe per event, not legacy numeric priority arbitration.

Grab avoidance forecasts ordinary standing/dash/pivot grabs using fighter facts,
requests a native-ready grounded spot dodge, and consumes an attempt only after
acceptance or terminal loss of the window. Command grabs are not modeled.
`auto_grab_dodged` requires assisted-dodge acceptance/recovery. See [grab dodge](GRAB_DODGE.md).

Effective held/toggled ledge assistance admits approximate grounded defensive
shielding; releasing the binding with toggle OFF disengages it. Grabs are not
attack-hitbox threats. Committed responses retain priority. Retired auto-duck,
Y Finisher and hard-coded D-pad routes do not run; use explicit saved tapes.

The unified Standard menu uses translucent rounded panels and category accents.
Training enables editing tools in the same layout. Help visibility follows the
saved appearance preference; save/error statuses and edited values remain visible.

## Controller mapping

### Training Modpack installed

Only when **Training Modpack detected + Training Mode**:

- **Press Minus:** open the ledge home; close from any page.
  Open the Button recipes / Assist modes / Ledge traps rows with Left/Right
  to switch pages directly.
  **Press R3 on compact:** open the highlighted recipe directly for editing.
  **R3 in the editor:** return to compact. **Minus:** close.
  The compact view shows Neutral, Jump, Roll, Getup Attack and Drop
  together; it switches saved responses without editing or managing recipes.
  The effective held ledge helper can remain active with the compact selector
  visible. Do not assume it is X: fixed/default-layout L and any saved helper
  assignment determine activation. D-pad navigation takes menu precedence.
  The assigned ledge binding takes over from a running recipe test.
  **L3** tests/stops the highlighted ledge recipe in Training’s compact selector. Ordinary A/B and
  other gameplay buttons pass through; a manual action cancels a running test.
  The first page contains five ledge lists; the second contains eight button bindings (X/Y, D-pad, L3/R3). The modes page shows
  every available mode and its current
  ON/OFF state or selected behavior; fighter/mode restrictions still apply.
  On compact and modes pages, Up/Down selects a row and Left/Right changes it.
  Action editing retains Up/Down for fields and Left/Right for values. Release
  each control before pressing it again. Menu navigation blocks
  and cancels D-pad specials, including held directions through closing/release.
- Supported gameplay tools retain their own startup/current switches and
  admission rules. Fixed L is not universally remapped to short hop and X is
  not universally autopilot; use the current fighter's button choices.
  Hard-coded slides and the old Y finisher are retired. Auto-mash remains an
  independent optional switch.
- Default **ZL+Up load / ZL+Down save** keeps our panel visible and resumes
  automatically on release, including held ledge-binding practice. No R3 tap needed.
- Real **Plus** or known Training menu/recording chords hand the complete
  controller back to Training and cancel pending assist input. After closing
  Training's menu/recording, **tap Minus** to resume with our menu visible.
- Leave Minus unassigned in Training's custom shortcuts. Custom Training chords
  beyond the defaults are not automatically detected.

This uses stock Training Modpack and no additional hook/companion. Standalone Switches and non-Training modes use **Minus** for our menu. See
[compatibility](INTEGRATION.md#training-modpack).

Map **A to Attack**, **B to Special**, **R to Grab**, **ZR to Shield**, and
**both X and ZL to Jump**. Kirby's forward-facing attack-cancel bair also needs
**C-stick set to Tilt Attack**. Keep Tap Jump off for directional input recipes.
Recipes change raw inputs before your mapping, so a different mapping can
change or prevent their intended actions. The built-in jump helper also marks
the final mapped Jump input so its physical assignment does not depend on X being Jump.

Set `control_layout = brother` for R/ZR Jump, ZL Shield, L Special, X Grab and
A Attack. Trigger custom mappings are disabled in this layout too. Saved X/Y,
D-pad and stick-click choices remain effective; L3 can still be assigned a helper. Assisted canonical inputs are
translated back to those physical buttons, including R+ZR for a two-button
short hop; Minus remains the menu control.

## Remap built-in button actions

Current selectable built-ins are **Default**, **Ledge trump**, **L mode swap
(ledge / spacing)** and **Counter**. Counter admission remains Lucina-only.
`builtin = normal` now labels Default; `__normal_button` is its stable ID,
not an authored short-hop tape. Use `actions = short_hop:1` for explicit jump
input instead of the rejected `builtin = short_hop` name.

An explicit saved default wins, then a manual recipe, then the supported slot
fallback. R3 defaults to L mode swap; other slots default to Default. Fixed L
keeps the existing walking/ledge or selected spacing behavior. The old empty
L3 Auto-defense, D-pad Down Turbo and R3 Counter fallback claims are obsolete.

Saved `auto_defense_hold`/`auto_defense_toggle` and
`auto_spacing`/`auto_spacing_toggle` helper names are rejected. Use the L
mode swap for spacing; universal held-defense is dormant, distinct from active
ledge guard and OOS. Legacy turbo/ledge/counter-toggle identities retained in
source are not all offered by `Builtin::MENU`. Check the selected row and
[retired-name migration](SETTINGS_REFERENCE.md#retired-saved-names-require-migration).

## Runtime master switch

Auto-mash starts OFF in the Standard build. Enable it explicitly from its menu row if
wanted; enabling the runtime master does not turn auto-mash on by itself.

On Arena character select or results, hold **Plus+Minus together for about
0.35 seconds** to toggle Kirby Assist. Release both for at least 0.15 seconds
before toggling again. Taps, partial releases, missing controller samples and a
chord carried out of a match do not toggle the mod.
The independent battle lock prevents this gesture during intro/gameplay/pauses,
even while master OFF. Small read-only presence checks maintain the lock outside
mapper callbacks. OFF cancels assistance, overlays, association and menu state;
mapper input passes through. ON requires a fresh validated association and restores
configured preferences, not every optional mode. An already-started save may finish.
No native transport/logging service is enabled by this switch.
After a successful toggle, a tiny translucent
**Kirby Assist: ON** or **Kirby Assist: OFF** confirmation appears in the top-left
for 1.8 seconds. It is not left visible across unrelated game screens.
The startup `enabled = false` setting remains a permanent no-hook disable until
the game is restarted with the setting changed.

Arena spectating does not authorize assistance. A fresh callback-discovered fighter,
matching native controller ownership and identity recheck are required. Missing,
expired, CPU/recycled/other-controller routes pass through and clear local state,
without changing master preference or querying network services.

## Menu behavior

The unified menu starts hidden at every battle entry; **Minus** opens/closes it.
**L + ZL** cycles categories, **L + Up/Down** moves through rows and
**L + Left/Right** changes choices or toggles. Tap **L + R3** to select; hold it
to open Actions. Bare R3 keeps its configured gameplay binding, defaulting to
Ledge/Spacing mode swap. Training enables editing tools in this same menu.
Navigation suppresses its owned inputs, not unrelated gameplay buttons.
Closing the menu skips menu drawing. The separate small
bottom mode indicator remains visible during battle, showing the selected Ledge
or Spacing mode even when L is released. Its screen-relative placement near the
configured player's damage panel needs an in-game check for the current HUD layout.

Training retains the full editor: page links, R3 editing, step tools and
**Step tools → Recipe options** for Add/Duplicate/Rename/Delete/Save as startup default. **Y** saves immediately
using one temporary worker; wait for completion before another save. No queue or
outside-battle wait. At confirmed match end, menu/editor data is freed and next
match loads saved recipe defaults. Unsaved edits/selections are discarded.

Opening/closing the menu or changing a saved choice cancels pending manual-tool
inputs. Release directions held while closing before using a hidden-menu tool.
Minus toggles visibility and no longer triggers turbo teabag. Native safety can interrupt when needed. An acquired ledge setup is
protected from competing configured actions until its response finishes.

Temporary mode toggles survive stocks but reset with the match menu session. Disabling mash does not disable tech. Automatic tech and SDI otherwise follow their startup settings;
selected DI/SDI responses own gameplay input rather than yielding to physical
stick movement. SDI stops for the final three launch-input frames; automatic DI
defaults to Survival. Legacy Adaptive also uses survival behavior. Explicit
Escape remains available but can worsen survival. See [DI/SDI behavior](DI_SDI.md).

See [the menu](LEDGE_MENU.md), [shortcuts](TURBO_CONTROLS.md),
[ledge trump](LEDGE_TRUMP.md), [recovery cover](LEGACY_FEATURES.md#two-frame-and-regrab-punish), and
[fighters](FIGHTERS.md).

Kirby has **Idle crouch**. Every fighter has a **Tilt face** ON/OFF row,
initially ON; its per-fighter direction settings default to down tilt for Kirby/Yoshi/Lucina
and OFF otherwise.
Idle crouch requires an enemy within 45 horizontal / 20 vertical units and starts
immediately when Kirby is idle; passable platforms remain excluded.
See [input recipes and posture](INPUT_RECIPES.md). For overlay shortcut conflicts
and stats setup, see [Training and monitoring](TRAINING_MONITOR.md). Minus
replaces the old two-stick chord and no longer runs turbo teabag.

Do not infer active Yoshi jab-lock/tech-chase behavior from retained dormant
helpers or old row names; current file-authored responses need explicit admission.


The current **Auto-Spacing & Attack** built-in is active code, distinct from
manual held-L walking and explicit Walk/Run/Drift recipe steps. It has
fighter-specific engagement/retreat settings and L mode-swap activation; see
[Auto-Spacing & Attack](AUTO_SPACING.md). Counter is Lucina-only; the former
universal Auto Defense policy is dormant, not another active spacing helper. See
[Counter](AUTO_COUNTER.md) and [Auto Defense](LEGACY_FEATURES.md#universal-auto-defense).

## Menu availability and saves

Battle-only selector; Training-only editor/test/save. No Arena/title/character-select
editor. Plus+Minus master toggle is outside-battle only. Minus opens/closes;
L+ZL cycles categories; L+R3 selects/opens Actions; bare R3 keeps its binding.

Y alone starts one short-lived Training save worker. Busy Save/Delete is rejected,
not queued. Wait for success/error. Verified replacement/backups remain; saved
recipes survive, match drafts/selections do not. See [save safety](SEQUENCE_FILES.md#in-game-save-safety).

Automatic grabs/Grab avoidance use `auto_shield_grab`, `auto_shield_backup` and
`auto_grab_dodged` responses, not live long-form `shield_hit` priority rules.
Fighter settings edits startup switches/forecast separately from current mode ON/OFF.

Button activation is Run once or Loop while held; the latter repeats the full tape
until release. Repeated taps offers A/B/three tilts with released gap and total duration.
A opens Step tools; ZL/ZR jumps steps; R+Up/Down reorders with delay/settings.
B backs out without saving; Y saves/X tests. See [editor commands](LEDGE_MENU.md#faster-recipe-editing).

## Buttons during automatic input sequences

A committed input owner finishes before another configured button sequence can
start. Buttons pressed during that ownership are not queued; release and press
again to use them afterward. Short-hop and turbo helpers also require release
if pressed during a committed sequence. Damage/tech safety preserves ordinary
jump input, including built-in jump bindings and unconditional one-frame
jump-only recipes, so recovery inputs can still buffer. The held ledge-assist helper and menu navigation
remain available. A real ledge acquisition and native safety can still preempt
automatic reactions; general punish modes cannot interrupt a committed ledge
sequence or automatic grab. These rules use existing observations, not added
frame waits or online wall-clock compensation.

Fixed native jump triggers (Default ZL; Brother R/ZR) suspend automatic punish
modes and return their controls immediately. A fresh shield press cancels an
active Auto react tape except its initial grounded B input. In the air, fresh
shield still hands back control for an air dodge. An already held shield allows
its OOS reaction.
This exception does not mix inputs into committed ledge or explicit button tapes.
Game inputs already queued online and native recovery cannot be undone.

Universal built-in helpers resolve from the captured physical button once, so
assigning a helper to another retained custom button does not remap it again. Held ledge
assistance remains active throughout its own response. Short hop preserves its
own held source while delivering the hop, consumes the held tail, and permits
a fresh airborne jump after release. Unrelated input tapes still block new
button sequences until release. Visible-menu D-pad navigation takes priority
over a helper assigned to that D-pad direction; the ledge binding remains usable in the compact
selector. Saved recipe selections and defaults are not reset by these fixes.

An always-on ledge watch without an acquired ledge response yields to manual
short hop and turbo t-bag. A real reserved ledge visit or committed ledge sequence keeps priority.

Built-in jump press/release and walk/turbo stick overrides are retained in the
final mapped controller packet, after physical-source consumption. This only
runs for the selected built-in owner. Sequence-generated controller buttons
retain their ordinary configured control-layout meaning and never invoke custom
button assignments. Normal/manual input and competing sequence owners bypass
this built-in delivery step. No game statuses, moves or physics are modified.

The held walk helper continues to cap manual movement after a ledge response
finishes; the response completing does not turn off a still-held walk modifier.

The turbo helper alternates Down/release per local input update. Fixed L retains
legacy autopilot takeover in hidden and compact menus; it cannot be reassigned
to short hop or another recipe.

L3 defaults to Default, not Turbo or Auto Defense; saved fighter choices can override it. In Training's compact
selector, L3 tests the hovered recipe and R3 opens editing; physical bindings
have page-specific menu precedence. See [Ledge menu](LEDGE_MENU.md) before
attempting a gameplay helper while an editor page is open.
