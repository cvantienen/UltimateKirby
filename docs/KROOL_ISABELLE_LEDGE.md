# King K. Rool and Isabelle: melee and projectile configuration

K. Rool's profile prefix is `krool` (kind 69); Isabelle uses `isabelle` (70).
Their supplied lists/defaults are independent. Neither inherits compiled
belly-flop/slingshot scheduling, automatic fair-versus-bair selection or adaptive
hop behavior. Actions, not move names, determine delivery.

For K. Rool body/shockwave or front/rear smash coverage, keep separate data phases
separate. For Isabelle slingshot, write the hop, directional attack, wait and
drift explicitly; projectile emission is not projectile arrival. A Roll row
alone does not cause a chase to an endpoint. A shield-shot sequence should wait
for a confirmed block only if `shield_until_block` is actually authored.
Net grab uses independent reference facts and capture hands back control.
Drop spikes can take either fighter offstage; no label adds recovery.

## Configure, save and expand

Read the preserved reference for [Krool](fighters/krool.md) and [Isabelle](fighters/isabelle.md).
Use [Ledge trap](LEDGE_TRAP.md) for the shared saved-response lifecycle,
[configuration and saving](FIGHTER_CONFIGS.md) for profile files/restart, and
[tuning](FIGHTER_SETTINGS.md) for settings. Current activation is separate.
New prediction needs a verified adapter; see
[extension contracts](FIGHTER_CONFIGS.md#extend-the-rust-code).

Verify attack phases, projectile timing and capture handback with
[manual calibration](CALIBRATION_CARD.md). Reference tables are preserved
snapshots, not installed state or device certification.
