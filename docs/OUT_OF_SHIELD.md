# Out of shield: grab and configured backup

**Automatic grabs** is shield-only: try a legal front grab, then the selected
fighter's configured backup. It does not raise Shield from neutral, start an
unshielded dash-grab chase or borrow another fighter's Up-B. A vulnerable enemy
can qualify without previously hitting your shield only with a known recovery
opening long enough for the response. Actionable idle targets and unknown attack
startup no longer qualify as automatic recovery punishes.

## Configure

Use the Automatic grabs row and its Training list in [Controls](CONTROLS.md).
`out_of_shield_default` controls fighter startup inheritance. Current selection,
saved startup and action recipes are distinct; see
[Fighter settings](FIGHTER_SETTINGS.md) and [Sequence files](SEQUENCE_FILES.md).

The two simple recipe events are:

- `auto_shield_grab:MAX_X:MAX_Y`
- `auto_shield_backup:MAX_X:MAX_Y`

Ranges are root-space admission limits, not measured hitbox reach. Missing backup
means no backup attack; a fixed shielded-grab fallback has its own range settings.
An edited backup uses its own actions, with native Up-B readiness for direct Up-B
or legal shield-control readiness for other responses.

## Admission and ownership

Native grounded shield startup/hold and catch/shield readiness are required;
shieldstun, hitstop and capture do not permit fresh attacks. Front grabs require
a currently vulnerable, ordinarily grabbable target inside X/Y bounds and native
facing. Copied and live-follow targets both retain known actionable deadlines;
a punish must reach the target before that deadline. Moving targets also need a
valid startup projection. Rear/downed/tripped
bodies cannot receive an ordinary grab; a configured backup may cover either side
or a vulnerable downed body.

Active ledge admission suppresses new automatic-group searches. Held spacing
preserves admitted OOS defense rather than unconditionally clearing it. A usable
immediate Auto-react Up-B may replace an **undelivered** grab, not a delivered
Grab receipt. Physical Grab/native catch returns pummels and throws to the player.

## Delivery

Grab attempts are bounded to four delivered packets/native-progress frames;
duplicate polls do not spend the budget. After delivery an input-free receipt
can wait up to 24 distinct mapper updates/native-progress frames for catch.
Native catch/pull/hold/pummel/throw immediately ends tape ownership.

Direct Up-B also separates its bounded initial pulse from an input-free receipt.
Native confirmation resumes only remaining authored steps with their full budget;
no fighter-specific spin/drift tail is appended. Invalid target/scope/status,
interruption or expiry cancels. A separate six-native-progress-frame neutral
Shield tail bridges observed threat/block gaps while shield admission remains
valid; stop pauses it. A native-ready direct grab/Up-B may replace that tail only
when known startup (including input delay), projected reach and a known target
actionable deadline establish legal contact. Unknown timing retains Shield;
authored delays/actions are never shortened. Missing clocks are not safe-release
evidence: an armed tail waits conservatively for at most 24 non-stopped samples.
It does not authorize an attack during shieldstun.

Source: `policies/defense/out_of_shield.rs` and its `automatic.rs`, `simple.rs`
and `shield_up_b.rs` children. `Runtime` owns policy/output and acknowledgments;
public path remains `policies::out_of_shield`. Detailed `shield_hit` recipes are
not the current simple workflow. See [Reaction rules](REACTION_RULES.md) and
[verification limits](MODE_RULES.md#verification).
