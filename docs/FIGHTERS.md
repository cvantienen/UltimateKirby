# Fighters

Use the exact profile key in the roster when naming a fighter TOML file or section. For example, `fighters/kirby.toml` can contain `[kirby.settings]` and `[kirby.neutral.practice]`. A registered profile can use shared assistance and supplied recipes. Character-specific adapters have their own eligibility. [Configure a fighter](SETTINGS_REFERENCE.md#fighter-overrides)

## Automatic response timing

The supplied files have one recipe for each of six automatic events. The startup test exercises a ready grounded fighter facing a target. A missing timing entry blocks admission even if the recipe parses. Check [development commands](DEVELOPMENT.md#verification) after editing.

Post-shieldstun grab startup uses the fighter chart. The Trainer entries use [Squirtle](https://ultimateframedata.com/pt_squirtle) at 10 frames, [Ivysaur](https://ultimateframedata.com/ivysaur) at 17 and [Charizard](https://ultimateframedata.com/pt_charizard) at 12. For simultaneous neutral or vertical jump attacks missing from the ranked out-of-shield list, the estimator adds the [three-frame jump squat](https://ultimateframedata.com/pt_charizard) to the first known active frame. This estimate does not apply to split jump inputs.

## Downloads

| Reference | Contents |
| --- | --- |
| [Supplied recipes](reference/fighter-recipes.csv) | Slots, IDs, labels, explicit defaults, timing, reactions, built-ins, and ordered actions |
| [Fighter overrides](reference/fighter-overrides.csv) | Explicit values supplied by each fighter file |
| [Fighter facts](reference/fighter-facts.csv) | Baseline stats, inclusive animation-frame spans, landing lag, and approximate grab reach |

The tables come from repository files. Compare with your installed TOML before assuming a default or override. Native frame data describes animations, while recipe durations describe input. Separate active spans preserve multihit gaps. Blank entries indicate unavailable reference data.

## Code organization

Start in `crates/kirby_assist_core/src/fighters/`. Each fighter’s `Runtime` owns its current proposals and attempt history. Follow `sample` in `kirby.rs` for forward-air and trip follow-ups, `sample_counter` in `lucina.rs` for counter and confirmed aim, or `sample_reflect` in `game_and_watch.rs` for Oil Panic. Clearing a proposal does not necessarily cancel an attempt.

- `src/game_reader/acquisition/collection.rs` reads native facts. `decisions.rs` passes copied facts and ownership permissions to each runtime. Only the mapper applies controller inputs.
- `crates/kirby_assist_core/src/assistance/` contains reusable movement, ledge, reaction, and defense engines. `assistance/controller.rs` arbitrates proposals. `assistance/counter.rs` forecasts threats; Lucina execution, eligibility and aiming live in `fighters/lucina.rs`.
- `crates/kirby_assist_core/src/shared/` owns copied observations, controller input types and timing. Native state vocabulary and fighter data remain shared references, not native gameplay writes.
- Out-of-shield immediate grab/up-special responses share `assistance/out_of_shield/simple.rs`; configured responses stay in `automatic.rs`. Both retain distinct delivery receipts and yield through the same controller ownership system.

Registered profiles do not imply that every fighter supports Counter or Oil Panic. The fighter-specific admission checks remain mandatory, including when shared engines are reused.

## Fighter-specific notes

- **Kirby, Yoshi, Lucina** have their own tilt-direction preferences. Kirby also has idle crouch, confirmed side-/down-tilt trip follow-up, and a first-hit Fair follow-up. Follow-ups retain their press/release through duplicate native frames; changed trip-target facts can cancel a follow-up but cannot advance another smash flick. Lucina alone has the configured Counter adapter.
- **Mr. Game & Watch** has a bucket adapter. Eligibility depends on fresh projectile facts and a bucket gauge below three. It submits Down+B, awaits native startup even if the projectile disappears, and returns control for manual play. Receipt waiting remains bounded by native progress and mapper polls. Bucket discharge is manual.
- **Bowser** uses saved drift and grab responses. Ordinary native throws remain manual. **Luigi** and **Captain Falcon** have separate grab references and profile keys.
- **Samus and Dark Samus** have independent profiles. Check airborne state before R when writing tether inputs and account for missile travel.
- **K. Rool and Isabelle** keep separate body-hit and projectile assumptions. Disconnected active spans, slingshot travel, and offstage movement matter when calibrating their recipes.
- **Sonic, Pac-Man, Little Mac, and Ness** need explicit actions and conditions for charge, resource, projectile, or recovery behavior. Check ground state before choosing a grounded attack or jump response.
- **Pyra/Mythra** and **Popo/Nana** have separate native identities. Save before changing forms. Pyra and Mythra ship with Custom starter rows. The Ice Climbers share the selected-human controller eligibility checks.

Practice on both facings at a repeatable distance in offline Training. Record fighter, slot, initial position, configured actions, mapped input, and native startup. [Battle Logs](WORKBENCH.md#battle-logs) can help identify missing evidence.

## Roster

<!-- BEGIN GENERATED FIGHTER INDEX -->

| Fighter | Profile (kind) | Fighter | Profile (kind) |
| --- | --- | --- | --- |
| Banjo And Kazooie | `banjo_and_kazooie` (84) | Bayonetta | `bayonetta` (64) |
| Bowser | `bowser` (15) | Bowser Jr. | `bowser_jr` (58) |
| Byleth | `byleth` (86) | Captain Falcon | `captain_falcon` (11) |
| Charizard | `charizard` (38) | Chrom | `chrom` (27) |
| Cloud | `cloud` (62) | Corrin | `corrin` (63) |
| Daisy | `daisy` (14) | Dark Pit | `dark_pit` (31) |
| Dark Samus | `dark_samus` (4) | Diddy Kong | `diddy_kong` (39) |
| Donkey Kong | `donkey_kong` (1) | Dr. Mario | `dr_mario` (18) |
| Duck Hunt | `duck_hunt` (59) | Falco | `falco` (20) |
| Fox | `fox` (7) | Ganondorf | `ganondorf` (24) |
| Greninja | `greninja` (53) | Hero | `hero` (83) |
| Ice Climbers (Nana) | `ice_climbers_nana` (76) | Ice Climbers (Popo) | `ice_climbers` (75) |
| Ike | `ike` (35) | Incineroar | `incineroar` (71) |
| Inkling | `inkling` (65) | Isabelle | `isabelle` (70) |
| Ivysaur | `ivysaur` (37) | Jigglypuff | `jigglypuff` (12) |
| Joker | `joker` (82) | Kazuya | `kazuya` (92) |
| Ken | `ken` (61) | King Dedede | `king_dedede` (42) |
| King K. Rool | `krool` (69) | Kirby | `kirby` (6) |
| Link | `link` (2) | Little Mac | `littlemac` (52) |
| Lucario | `lucario` (44) | Lucas | `lucas` (40) |
| Lucina | `lucina` (22) | Luigi | `luigi` (9) |
| Mario | `mario` (0) | Marth | `marth` (21) |
| Mega Man | `mega_man` (49) | Meta Knight | `meta_knight` (29) |
| Mewtwo | `mewtwo` (25) | Mii Brawler | `mii_brawler` (72) |
| Mii Gunner | `mii_gunner` (74) | Mii Swordfighter | `mii_swordfighter` (73) |
| Min Min | `min_min` (87) | Mr. Game & Watch | `mr_game_and_watch` (28) |
| Mythra | `mythra` (91) | Ness | `ness` (10) |
| Olimar | `olimar` (43) | Pac-Man | `pacman` (55) |
| Palutena | `palutena` (54) | Peach | `peach` (13) |
| Pichu | `pichu` (19) | Pikachu | `pikachu` (8) |
| Piranha Plant | `piranha_plant` (81) | Pit | `pit` (30) |
| Pyra | `pyra` (90) | R.O.B. | `rob` (45) |
| Richter | `richter` (68) | Ridley | `ridley` (66) |
| Robin | `robin` (56) | Rosalina & Luma | `rosalina_and_luma` (51) |
| Roy | `roy` (26) | Ryu | `ryu` (60) |
| Samus | `samus` (3) | Sephiroth | `sephiroth` (89) |
| Sheik | `sheik` (16) | Shulk | `shulk` (57) |
| Simon | `simon` (67) | Snake | `snake` (34) |
| Sonic | `sonic` (41) | Sora | `sora` (93) |
| Squirtle | `squirtle` (36) | Steve | `steve` (88) |
| Terry | `terry` (85) | Toon Link | `toon_link` (46) |
| Villager | `villager` (48) | Wario | `wario` (33) |
| Wii Fit Trainer | `wii_fit_trainer` (50) | Wolf | `wolf` (47) |
| Yoshi | `yoshi` (5) | Young Link | `young_link` (23) |
| Zelda | `zelda` (17) | Zero Suit Samus | `zero_suit_samus` (32) |

<!-- END GENERATED FIGHTER INDEX -->
