# Current controls

Kirby Assist simulates controller inputs; it never changes physics, hitboxes,
move definitions or fighter status. ON permits eligibility checks, not guaranteed
moves. Use the selected local physical controller (`player_index = 0` by default).

[Settings](SETTINGS_REFERENCE.md) owns keys/defaults;
[Ledge menu](LEDGE_MENU.md) owns editor commands;
[Sequence files](SEQUENCE_FILES.md) owns tapes and save safety.
Installed TOML, fighter overrides and current match choices can differ.

## Gameplay and menu controls

| Input | Action |
| --- | --- |
| Hold L | Selected L mode: Ledge assistance or Auto-Spacing & Attack |
| R3 without menu navigation | Default Ledge/Spacing swap; explicit saved R3 choices win |
| Minus | Open/close the battle menu; does not run turbo |
| Hold L + D-pad, visible menu | Up/Down selects; Left/Right changes recipe/numeric/mode values (toggles once per press) |
| L + R3, visible menu | Open/close contextual Actions; Up/Down selects and Right activates |
| L + ZL | Previous top-level page only |
| L + ZR | Next top-level page only |
| L + R + D-pad, selector | Jump eight rows/choices; normal direction holds accelerate |
| Actions → Edit/Manage/Step tools | Existing recipe editing operations; Test/Save permissions still require Training |
| Fighter settings + L + Up/Down | Traverse the entire visible setting list; no subgroup menus |
| Fighter settings + L + Left/Right | Change the selected value, including booleans, in any scene with a usable menu |
| Actions → Restore selected setting | Clear the selected fighter override |
| Actions → Save fighter settings | Save overrides wherever the local menu is available; wait for completion |
| Actions → Back | Return without saving |
| X/Y, D-pad, L3/R3 without navigation | Current fighter's saved recipe/helper; empty R3 uses L mode swap, others Default |
| Plus+Minus outside battle (~0.35 seconds) | Runtime master ON/OFF; release both before repeating |

**Physical L is the navigation modifier on every visible page, including
Training.** Without L, gameplay assignments remain effective. Do not use old
bare-D-pad or bare-Y editing instructions. L+R3 opens Actions. ZL/ZR only change top-level pages.
Categories are **Ledge, Buttons, Reactions & Assists, Fighter settings,
Appearance, Battle logs**. Appearance saves update only `[menu]` in `configs.toml`,
preserving shared `[settings]` and templates;
Battle logs is read-only status, not the retired Perf control.
Fighter values can be adjusted outside Training; permanent recipe saves and recipe tests retain Training permissions.
No editor is available on title, Arena results or character select.

Navigation owns its controls through release; release directions before hidden-menu
recipes. A committed button tape is not queued behind another input owner.
Run once and Loop while held are recipe settings. Missing event tapes do not
create automatic responses. Temporary choices/toggles survive stocks but reset
at confirmed match end. Saving a recipe is distinct from Save as startup default.

## Controller mapping

Default layout: map **A Attack, B Special, R Grab, ZR Shield, X and ZL Jump**.
Set **C-stick Tilt Attack** for Kirby's forward-facing attack-cancel bair and
physical tilt correction; keep Tap Jump OFF for directional recipes.
For C-stick facing correction, explicitly confirm its mapping in
`[settings]` of `configs.toml`:

```toml
auto_turn_tilts_c_stick_tilt_mapping = true
```

This defaults OFF so Smash Attack C-stick profiles remain untouched. Enable
individual fighter `tilt_turn_down`, `tilt_turn_forward`, and `tilt_turn_up`
settings, or use `auto_turn_tilts_active = true` with
`auto_turn_tilts = "down,forward,up"` for the standalone override. The settings
are available for every fighter; existing startup defaults are unchanged.
Correction angles the existing sticks toward a fresh tracked opponent in the
same mapper call, without creating an attack button or changing the tilt axis.
A-button correction requires a stable physical direction and moderate analog
input (dominant axis above 0.5, neither axis above 0.65), or a matching native
tilt status. Fresh/full-stick A flicks remain physical to avoid converting
smashes. Native startup can lock facing before a later correction; this is
input assistance, not a guaranteed mid-animation reversal.
Raw sequence buttons pass through the game's mapping: different mappings can
change or prevent a move. The built-in jump delivery path also marks mapped Jump.

`control_layout = "brother"` translates canonical assisted inputs to **R/ZR Jump,
ZL Shield, L Special, X Grab, A Attack**, including R+ZR two-button short hop.
It does not rewrite Smash's saved controller profile. Physical L remains menu
navigation; trigger custom bindings are disabled in both layouts.

Custom slots are fighter-specific **X/Y, four D-pad directions, L3/R3**.
L/R/ZL/ZR saved binding headers are rejected and cannot remap triggers. Default
layout L retains walking/ledge or selected spacing behavior. A+B jab-to-grab,
Y Finisher and hard-coded slide/B-reverse/Down-trump routes are removed.

## Built-in assignments

The fresh picker offers **Default**, **Ledge trump**, **L mode swap**, **Counter**.
Counter is Lucina-only. `builtin = "normal"` means Default (stable ID
`__normal_button`), not Short hop. Use `actions = "short_hop:1"` for that tape.
Retained `ledge_assist`, `turbo_teabag` and `counter_toggle` remain loadable but
are not fresh picker entries. Turbo alternates Down/release per local input update;
its saved creep setting controls stick strength, not native speed.

Explicit saved defaults/manual choices precede supported empty-slot fallbacks.
Old spacing/Defense helper names are rejected; use L mode swap for Spacing.
Spacing does not enable Auto-shield: its toggle is independent. With both enabled,
an admitted shield response temporarily pauses spacing, which resumes after the
threat/guard tail ends. Spacing still observes incoming attacks for emergency
retreat when Auto-shield is OFF.
Universal Auto Defense is dormant, distinct from ledge shielding and OOS.
[Migration](SETTINGS_REFERENCE.md#retired-saved-names-require-migration) distinguishes
rejected names from retained compatibility grammar.

Held ledge assistance permits configured approximate grounded shielding. One
Auto Walk toggle caps eligible physical horizontal movement in held ledge and
spacing modes, with separate 0–100% caps. Fine/vertical input is preserved;
attacks, Special, grabs, C-stick attacks and authored recipes bypass the cap.
The known ledge stop cannot stop momentum or position automatically.
[L versus toggle](LEDGE_MENU.md#l-and-the-autopilot-toggle).

## Training Modpack coexistence

Only when **Training Modpack detected + Training Mode**:

- Minus opens/closes our panel; leave Minus unassigned in custom Training shortcuts.
- Default **ZL+Up load / ZL+Down save**, without the L navigation modifier, keeps
  our panel visible and resumes on release, including held-binding practice.
- Real Plus and recognized Training menu/recording chords hand the controller
  back to Training and cancel pending assist input. Tap Minus after closing
  Training's tool to resume with our panel visible.
- Custom Training chords beyond recognized defaults are not automatically detected.

No companion hook is required. [Compatibility](INTEGRATION.md#training-modpack).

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
This switch does not enable historical UDP telemetry; battle recording has its
own startup setting.
After a successful toggle, a tiny translucent
**Kirby Assist: ON** or **Kirby Assist: OFF** confirmation appears in the top-left
for 1.8 seconds. It is not left visible across unrelated game screens.
The startup `enabled = false` setting remains a permanent no-hook disable until
the game is restarted with the setting changed.

Arena spectating does not authorize assistance. A fresh callback-discovered fighter,
matching native controller ownership and identity recheck are required. Missing,
expired, CPU/recycled/other-controller routes pass through and clear local state,
without changing master preference or querying network services.

## Mode behavior

[Mode rules](MODE_RULES.md) defines admission/commitment priorities. Automatic
tech and damage-stick tools use startup/current switches, not mash's switch.
SDI yields the final three launch-input frames to DI; Survival is the default,
Adaptive retains survival behavior and explicit Escape can worsen survival.
See [DI/SDI](DI_SDI.md). Kirby Idle crouch needs safe non-passable ground and a
nearby enemy (fallback X45/Y20); Tilt face changes physical C-stick direction,
not Attack edges. [Posture](INPUT_RECIPES.md).

Onstage rolls use saved Auto react tapes, separate from ledge Roll. Grab avoidance
models ordinary standing/dash/pivot grabs, not command grabs. Repeated grabs
rearm on observed motion/status changes, rewinds or a confirmed grab end. Hitstop
preserves an admitted request without predicting frozen motion. Held-shield and
grounded jump-startup responses require native spot-dodge readiness; tech and
committed owners remain protected. A mapped receipt requires Down+Guard without
roll, jump or grab contamination; it is not proof that native dodge succeeded.
Automatic grabs use
shielded front-target admission and `auto_shield_grab`/`auto_shield_backup`;
`auto_grab_dodged` follows confirmed assisted dodge. Active Spacing is distinct
from held-L walking; Counter is Lucina-only. No retained metadata restores
Yoshi jab-lock or universal Auto Defense.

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
