# Fighters: identity, configuration and support

The source registers **90 exact fighter-profile identities**, including all DLC
fighters, echoes, the three Pokémon forms, all three Miis, and Popo/Nana. This
is not a count of fighter-select portraits: a form/partner can have its own
native kind. The contiguous kind limit is 94 (Sora + 1); four non-playable IDs
inside that range are not registered profiles. Unknown kinds and missing
sections never borrow Kirby or another fighter's actions.

A **profile** tells the runtime which fighter it is and supplies independent
grab facts. A **recipe** tells it which controller inputs to request. The 90
profiles begin with empty menu lists in Rust; independent fighter TOML files supply options
at startup. Registration alone never enables an attack or creates a default
script. Five ledge rows are Neutral, Jump, Roll, Attack and Drop; eight profile
button slots are X, Y, D-pad directions, L3 and R3. Current control binding
support also includes configured hold/toggle tools; see [controls](CONTROLS.md).

## Capability is not roster coverage

The verified adapter registry is
`crates/kirby_assist_core/src/shared/controller/fighter_capabilities.rs`:

| Adapter | Supported identity |
| --- | --- |
| Standalone melee counter | Lucina only |
| Standalone projectile reflection/absorption | Mr. Game & Watch only |
| Trip and first-hit-fair follow-ups | Kirby only |

Native move abilities and saved recipe labels do not grant these adapters to
other fighters. Shared active tools have separate admission gates. Tilt-facing
schema rows are shown for Kirby/Yoshi/Lucina; a saved value is not activation.
[Settings and prerequisites](FIGHTER_SETTINGS.md) distinguish capability,
saved preference and current activation.

## Beginner path

1. Find your exact fighter below. Read **Configure**, supplied overrides and
   support limits before selecting a label.
2. Follow [configuration](FIGHTER_CONFIGS.md) to edit an existing option or make
   a new one. Use [sequence syntax](SEQUENCE_FILES.md), not a Rust move table.
3. Use [tuning](FIGHTER_SETTINGS.md) for prediction/spacing settings. A numeric
   reach is an estimate, not a hitbox edit; an at-startup flag is not the current
   mode switch.
4. Save in Training and wait for the result. External changes require restart;
   an installed file may differ from the repository snapshot.
5. [Calibrate execution](FIGHTER_EXECUTION.md) at repeatable spacing. No snapshot
   demonstrates on-device or online hit reliability.

<!-- BEGIN INDIVIDUAL FIGHTER LINKS -->

## Individual fighter pages

Each registered fighter form has its own source-based reference, including
all five file-authored lists, supplied defaults, input schedules and native fighter facts. These tables are repository snapshots, not live menu state.

| Fighter | Fighter | Fighter |
| --- | --- | --- |
| [Banjo And Kazooie](fighters/banjo_and_kazooie.md) | [Bayonetta](fighters/bayonetta.md) | [Bowser](fighters/bowser.md) |
| [Bowser Jr.](fighters/bowser_jr.md) | [Byleth](fighters/byleth.md) | [Captain Falcon](fighters/captain.md) |
| [Charizard](fighters/charizard.md) | [Chrom](fighters/chrom.md) | [Cloud](fighters/cloud.md) |
| [Corrin](fighters/corrin.md) | [Daisy](fighters/daisy.md) | [Dark Pit](fighters/dark_pit.md) |
| [Dark Samus](fighters/dark_samus.md) | [Diddy Kong](fighters/diddy_kong.md) | [Donkey Kong](fighters/donkey.md) |
| [Dr. Mario](fighters/dr_mario.md) | [Duck Hunt](fighters/duck_hunt.md) | [Falco](fighters/falco.md) |
| [Fox](fighters/fox.md) | [Ganondorf](fighters/ganondorf.md) | [Greninja](fighters/greninja.md) |
| [Hero](fighters/hero.md) | [Ice Climbers (Nana)](fighters/ice_climbers_nana.md) | [Ice Climbers (Popo)](fighters/ice_climbers.md) |
| [Ike](fighters/ike.md) | [Incineroar](fighters/incineroar.md) | [Inkling](fighters/inkling.md) |
| [Isabelle](fighters/isabelle.md) | [Ivysaur](fighters/ivysaur.md) | [Jigglypuff](fighters/jigglypuff.md) |
| [Joker](fighters/joker.md) | [Kazuya](fighters/kazuya.md) | [Ken](fighters/ken.md) |
| [King Dedede](fighters/king_dedede.md) | [King K. Rool](fighters/krool.md) | [Kirby](fighters/kirby.md) |
| [Link](fighters/link.md) | [Little Mac](fighters/littlemac.md) | [Lucario](fighters/lucario.md) |
| [Lucas](fighters/lucas.md) | [Lucina](fighters/lucina.md) | [Luigi](fighters/luigi.md) |
| [Mario](fighters/mario.md) | [Marth](fighters/marth.md) | [Mega Man](fighters/mega_man.md) |
| [Meta Knight](fighters/meta_knight.md) | [Mewtwo](fighters/mewtwo.md) | [Mii Brawler](fighters/mii_brawler.md) |
| [Mii Gunner](fighters/mii_gunner.md) | [Mii Swordfighter](fighters/mii_swordfighter.md) | [Min Min](fighters/min_min.md) |
| [Mr. Game & Watch](fighters/mr_game_and_watch.md) | [Mythra](fighters/mythra.md) | [Ness](fighters/ness.md) |
| [Olimar](fighters/olimar.md) | [Pac-Man](fighters/pacman.md) | [Palutena](fighters/palutena.md) |
| [Peach](fighters/peach.md) | [Pichu](fighters/pichu.md) | [Pikachu](fighters/pikachu.md) |
| [Piranha Plant](fighters/piranha_plant.md) | [Pit](fighters/pit.md) | [Pyra](fighters/pyra.md) |
| [R.O.B.](fighters/rob.md) | [Richter](fighters/richter.md) | [Ridley](fighters/ridley.md) |
| [Robin](fighters/robin.md) | [Rosalina & Luma](fighters/rosalina_and_luma.md) | [Roy](fighters/roy.md) |
| [Ryu](fighters/ryu.md) | [Samus](fighters/samus.md) | [Sephiroth](fighters/sephiroth.md) |
| [Sheik](fighters/sheik.md) | [Shulk](fighters/shulk.md) | [Simon](fighters/simon.md) |
| [Snake](fighters/snake.md) | [Sonic](fighters/sonic.md) | [Sora](fighters/sora.md) |
| [Squirtle](fighters/squirtle.md) | [Steve](fighters/steve.md) | [Terry](fighters/terry.md) |
| [Toon Link](fighters/toon_link.md) | [Villager](fighters/villager.md) | [Wario](fighters/wario.md) |
| [Wii Fit Trainer](fighters/wii_fit_trainer.md) | [Wolf](fighters/wolf.md) | [Yoshi](fighters/yoshi.md) |
| [Young Link](fighters/young_link.md) | [Zelda](fighters/zelda.md) | [Zero Suit Samus](fighters/zero_suit_samus.md) |

<!-- END INDIVIDUAL FIGHTER LINKS -->

## Group-specific walkthroughs

- [Kirby/Yoshi](KIRBY_YOSHI_LEDGE.md): separate follow-ups, tilts and explicit drift.
- [Starting cast](STARTING_CAST.md): exact profile keys rather than copied timing defaults.
- [Luigi/Falcon](FIGHTER_ADDITIONS.md): registration and distinct grab facts.
- [Samus/Dark Samus](SAMUS_LEDGE.md): tether airborne guards and projectile travel.
- [K. Rool/Isabelle](KROOL_ISABELLE_LEDGE.md): disconnected phases and slingshot direction.
- [Sonic](SONIC_LEDGE.md): charge/recovery assumptions.
- [Pac-Man/Mac](PACMAN_MAC_LEDGE.md): resource and grounded-versus-aerial choices.
- [Roster/data distinction](NON_DLC_ROSTER.md) and [data lifecycle](FIGHTER_DATA.md).

## Reference conventions

- **Bold** means the preserved file's saved default, not a Rust fallback or
  current menu selection. Labels may differ from actions: inspect ordered inputs.
- Profiles start with empty menu lists in Rust. Missing selections do not borrow
  another fighter's script. Fighter TOML configuration is loaded at startup, not loaded
  as a fighter-specific file during a match.
- Native move frames are inclusive animation-frame references, not input-to-hit
  delays. Separate active phases stay separate; ambiguous/compound entries are
  not newly verified. Stats are baseline facts, not live instance modifiers.
- Grab reach is an approximate root-based reference, not animated geometry.
  A recipe must request any range check explicitly; no timing gate follows from
  a table. The game decides input acceptance and move behavior.
- Assistance requests controller inputs only; it does not change hitboxes,
  physics, move definitions, animation rates or fighter status.

### Saved assist records

These historical configuration records are separate from selected ledge/button
recipes and do not prove current trigger admission. Auto React uses one sequence
per event; old priority numbers are not live arbitration. `auto_grab` is rejected
by the current parser; current automatic grabs require shielding.
Vulnerable-ledge punishment is retired. Consult the active configuration and
[settings reference](FIGHTER_SETTINGS.md) rather than reviving legacy names.

### Manual calibration

Use [execution/calibration](FIGHTER_EXECUTION.md) to check both facings, repeatable
spacing, grounded/airborne state, resources, emitted inputs and native acceptance.
Include hitstop, interruptions and online arrival. Explicit `start_delay`, waits,
movement and drift control delivery; they do not guarantee contact or recovery.
No learned-delay compensation or on-device hit reliability is established by
these tables. A result card records manual observations, not certification.

## Sources and maintenance

Paths are relative to the repository root:

| Content | Source |
| --- | --- |
| Exact identity and empty presets | `crates/kirby_assist_core/src/fighters/fighter_profiles.rs` |
| Verified adapter capability | `crates/kirby_assist_core/src/shared/controller/fighter_capabilities.rs` |
| Input-policy tuning schema | `crates/kirby_assist_core/src/fighters/fighter_tuning.rs` |
| Native stats and move-frame catalog | `data/Ultimate_stats.json` |
| Recipe/override assets | `deployment/ultimate/kirby_assist/fighters/<fighter>.toml` |
| Independent shared settings/templates | `deployment/ultimate/kirby_assist/configs.toml` |
| Shared input runner | `crates/kirby_assist_core/src/policies/ledge_trap.rs` |

Individual pages contain marked generated reference blocks plus maintained
Configure/support guidance. All 90 pages and this index were refreshed from the
explicitly authorized 91 assets: `data/Ultimate_stats.json` and each registered
`deployment/ultimate/kirby_assist/fighters/<profile>.toml` file. No shared
`configs.toml` or other data/deployment contents were needed for this generation.

`tools/maintenance/update_fighter_docs.py` reads independently owned fighter
TOML, preserving authored choice order, defaults and text outside generated
markers. Its shared template follows these concise conventions; missing/malformed
fighter files fail before pages are written. The generator and `--check` both
completed successfully. Tables now reflect those repository assets, not installed
or unsaved menu state, native input acceptance or on-device reliability.
Maintained override/support notes remain separate from generated facts; future
regeneration requires the same explicit asset-read permission.

[Add responses](FIGHTER_CONFIGS.md) using existing actions under the exact profile
key. New primitives/adapters require reviewed Rust changes and a separately
authorized build/install. External file edits require a Smash restart; a saved
Training draft and current activation are distinct. No code, asset, Switch build
or upload changes are part of this documentation update.
