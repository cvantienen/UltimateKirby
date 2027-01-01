# Fighters

Use the exact profile key in the roster when naming a fighter TOML file or section. For example, `fighters/kirby.toml` can contain `[kirby.settings]` and `[kirby.neutral.practice]`. A registered profile can use shared assistance and supplied recipes. Only Kirby has automatic trip and first-hit forward-air follow-ups. [Configure a fighter](SETTINGS_REFERENCE.md#fighter-overrides)

## Automatic response timing

The supplied files have one recipe for each of six automatic events. The startup test exercises a ready grounded fighter facing a target. A missing timing entry blocks admission even if the recipe parses. Check [development commands](DEVELOPMENT.md#verification) after editing.

Post-shieldstun grab startup uses the fighter chart. The Trainer entries use [Squirtle](https://ultimateframedata.com/pt_squirtle) at 10 frames, [Ivysaur](https://ultimateframedata.com/ivysaur) at 17 and [Charizard](https://ultimateframedata.com/pt_charizard) at 12. For simultaneous neutral or vertical jump attacks missing from the ranked out-of-shield list, the estimator adds the [three-frame jump squat](https://ultimateframedata.com/pt_charizard) to the first known active frame. This estimate does not apply to split jump inputs.

## Downloads

| Reference | Contents |
| --- | --- |
| [Supplied recipes](reference/fighter-recipes.csv) | Slots, IDs, labels, explicit defaults, timing, reactions, built-ins, and ordered actions |
| [Fighter overrides](reference/fighter-overrides.csv) | Explicit values supplied by each fighter file |
| [Fighter facts](reference/fighter-facts.csv) | Baseline stats, inclusive animation-frame spans, landing lag, and approximate grab reach |

The recipe table includes saved hold-to-counter bindings. The tables omit retired counter toggles and reflector settings. Manual down-special recipes remain listed, even when named Counter. Compare with your installed TOML before assuming a default or override. Native frame data describes animations, while recipe durations describe input. Separate active spans preserve multihit gaps. Blank entries indicate unavailable reference data.

## Code organization

- `crates/game_reader` supplies native battle observations. Kirby Assist evaluates policies from copied facts; only the mapper overlays controller inputs.
- `crates/kirby_assist_core/src/assistance/` contains reusable movement, ledge, reaction, and defense engines. `assistance/controller.rs` arbitrates proposals.
- `crates/kirby_assist_core/src/shared/` owns copied observations, controller input types and timing. Native state vocabulary and fighter data remain shared references, not native gameplay writes.
- Out-of-shield immediate grab/up-special responses share `assistance/out_of_shield/simple.rs`; configured responses stay in `automatic.rs`. Both retain distinct delivery receipts and yield through the same controller ownership system.

## Shared helpers and fighter settings

- **Spacing and shield grabs** use the same rules for every fighter. Native reach, timing and saved settings can differ. A single tilt tap uses the first or light hit when unambiguous. Distance and equipment variants need additional evidence.
- **Shield backups** use the current fighter’s saved recipe. Immediate up smashes, jump attacks and up specials each require their own native permission. A missing backup leaves the player in control if a grab is unavailable.
- **Up-special drift** comes from the saved controller sequence. The current fighter’s native recovery states confirm the move. A change to an unrelated state ends the response. Ordinary throws remain manual.
- **Idle crouch** is available to everyone and starts off. **Tilt turning** is configurable in every profile. All turn directions start off. The included Kirby and Lucina profiles explicitly enable down tilt. Lucina also enables up tilt.
- **Kirby only:** `fighters/kirby.rs` handles confirmed side-/down-tilt trips and first-hit forward-air follow-ups. Follow-ups retain their press/release through duplicate native frames; changed trip-target facts can cancel a follow-up but cannot advance another smash flick.
- **[Hold to counter](ASSISTS.md)** is available on Y for Incineroar (frame 3), Lucario and Little Mac (5), Marth and Lucina (6), Palutena, Shulk and Corrin (7), Roy, Chrom, Greninja and Bayonetta (8), and Ike (9). These are defensive startup frames before input delay. Only Lucina ships with the binding selected. Counter toggle and automatic reflectors are retired. You can still assign a manual `down_special` recipe.

## Fighter-specific notes

- **Luigi** and **Captain Falcon** have separate grab references and profile keys.
- **Samus and Dark Samus** have independent profiles. Check airborne state before R when writing tether inputs and account for missile travel.
- **K. Rool and Isabelle** keep separate body-hit and projectile assumptions. Disconnected active spans, slingshot travel, and offstage movement matter when calibrating their recipes.
- **Sonic, Pac-Man, Little Mac, and Ness** need explicit actions and conditions for charge, resource, projectile, or recovery behavior. Check ground state before choosing a grounded attack or jump response.
- **Pyra/Mythra** and **Popo/Nana** have separate native identities. Save before changing forms. Pyra and Mythra ship with Custom starter rows. The Ice Climbers share the selected-human controller eligibility checks.

Practice on both facings at a repeatable distance in offline Training. Record fighter, slot, initial position, configured actions, mapped input, and native startup. [Game Logger](WORKBENCH.md#game-logger) can help identify missing evidence.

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
