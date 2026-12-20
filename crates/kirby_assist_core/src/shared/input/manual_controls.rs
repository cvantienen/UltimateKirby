//! Manual controller helpers, independent of native pointers and Skyline.
//! Left/right are absolute stick directions, not the fighter's facing direction.
//! The caller captures physical input first and restores native memory after
//! mapping; this module only proposes a trace and left-stick position.
//!
//! Menu bindings reserve physical triggers before `ManualOverlay::apply_controls`
//! combines one chosen stick proposal with button ownership. A button mask
//! names several buttons at once; `owned` includes intentional releases.
use crate::fighters::native_states::{situation, status};
use crate::shared::native_input::{
    ButtonTrace, MapperButtonOverlay, MAPPER_LEFT_STICK_DOWN,
    MAPPER_LEFT_STICK_LEFT, MAPPER_LEFT_STICK_RIGHT, MAPPER_LEFT_STICK_UP,
};

mod assist_handoff {
    //! Release-to-rearm for physical shield suppressed by an automatic punish.
    //! No timers, allocations, native queries or changes to requested assist inputs.
    use crate::fighters::native_states::{situation, status};
    use crate::shared::timing::NativeAttempt;
    use crate::shared::native_input::ButtonTrace;
    use crate::shared::observations::gameplay::GameplayContext;

    /// Keep a released manual jump from racing a new grounded automatic input
    /// while the native fighter has not acknowledged the queued jump yet.
    #[derive(Default)]
    pub struct ManualJumpFence {
        owner: Option<(u32, i32)>,
        held: bool,
        pending: bool,
        clock: NativeAttempt,
    }
    impl ManualJumpFence {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self {
                owner: None,
                held: false,
                pending: false,
                clock: NativeAttempt::new(),
            }
        }
        /// Checks whether a pending operation is stored.
        pub fn pending(&self) -> bool {
            self.pending
        }
        /// Updates the toggle state from the current button sample and match state.
        pub fn sample(&mut self, object: u32, kind: i32, held: bool, c: GameplayContext) -> bool {
            if self.owner != Some((object, kind)) {
                *self = Self::new();
                self.owner = Some((object, kind));
            }
            if !c.gameplay {
                *self = Self::new();
                return false;
            }
            if held && !self.held {
                self.pending = true;
                self.clock = NativeAttempt::new();
            }
            self.held = held;
            if self.pending {
                if c.status == status::JUMP_SQUAT || c.situation == situation::AIR {
                    self.pending = false;
                } else {
                    // A lag pause/duplicate mapper poll cannot spend this fence.
                    // Invalid/skipped animation samples cannot prove jump expiry.
                    self.clock.advance_pause(c, None, u16::MAX);
                    if self.clock.elapsed() >= crate::policies::move_input::ACCEPTANCE_TIMEOUT {
                        self.pending = false;
                    }
                }
            }
            held || self.pending
        }
    }

    /// Runtime Smash data carried by `AssistGuardHandoff`.
    #[derive(Default)]
    pub struct AssistGuardHandoff {
        blocked: u32,
        previous: Option<u32>,
    }
    impl AssistGuardHandoff {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self {
                blocked: 0,
                previous: None,
            }
        }
        /// Updates the toggle state from the current button sample and match state.
        pub fn sample(
            &mut self,
            active: bool,
            human: ButtonTrace,
            guards: u32,
            owned: u32,
            requested: u32,
        ) -> u32 {
            // A real release immediately rearms the physical button. A fresh press
            // is an intentional manual command, not an old hold to resurrect.
            let pressed = self.previous.map_or(human.pressed, |old| human.held & !old);
            self.previous = Some(human.held);
            self.blocked &= human.held & guards & !pressed;
            // Only an actually SUPPRESSED human guard needs release-to-rearm.
            // Direct shield grab/Up-B explicitly keeps guard; quarantining that
            // unchanged hold after a failed request drops a perfectly valid shield.
            if active {
                self.blocked |= human.held & guards & owned & !pressed;
            }
            self.blocked &= !requested;
            self.blocked
        }
    }
    #[cfg(test)]
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/unit/manual_controls_assist_handoff.rs"
    ));
}
pub use assist_handoff::{AssistGuardHandoff, ManualJumpFence};
/// `TURBO_TRIGGER` is a configuration value used by the Smash runtime.
pub const TURBO_TRIGGER: u32 = 1 << 16; // Canonical turbo role; physical source comes from button bindings.
/// `DPAD_UP` is a configuration value used by the Smash runtime.
pub const DPAD_UP: u32 = crate::shared::native_input::MAPPER_DPAD_UP;
/// `DPAD_RIGHT` is a configuration value used by the Smash runtime.
pub const DPAD_RIGHT: u32 = crate::shared::native_input::MAPPER_DPAD_RIGHT;
/// `DPAD_LEFT` is a configuration value used by the Smash runtime.
pub const DPAD_LEFT: u32 = crate::shared::native_input::MAPPER_DPAD_LEFT;
/// `DPAD_SIDES` is a configuration value used by the Smash runtime.
pub const DPAD_SIDES: u32 = DPAD_LEFT | DPAD_RIGHT;
/// `LEFT_STICK_DIRECTIONS` is a configuration value used by the Smash runtime.
pub const LEFT_STICK_DIRECTIONS: u32 = crate::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS;
/// `RIGHT_STICK_DIRECTIONS` is a configuration value used by the Smash runtime.
pub const RIGHT_STICK_DIRECTIONS: u32 = crate::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS;
/// `STICK_CLICKS` is a configuration value used by the Smash runtime.
pub const STICK_CLICKS: u32 = crate::shared::native_input::MAPPER_STICK_CLICKS;

/// Runtime Smash data carried by `ManualContext`.
#[derive(Clone, Copy, Debug)]
pub struct ManualContext {
    /// native fighter status.
    pub status: i32,
    pub situation: i32,
    /// native animation/motion ID.
    pub motion: u64,
    /// current native animation frame.
    pub frame: f32,
    /// native animation playback rate.
    pub rate: f32,
    pub stopped: bool,
    /// left/right facing sign.
    pub facing: f32,
}

/// Caps only physical horizontal movement without amplifying fine input.
pub fn auto_walk_stick(physical: [f32; 2], percent: f32) -> [f32; 2] {
    let cap = if percent.is_finite() {
        percent.clamp(0.0, 100.0) / 100.0
    } else {
        0.0
    };
    [
        if physical[0].is_finite() {
            physical[0].clamp(-cap, cap)
        } else {
            0.0
        },
        physical[1],
    ]
}

/// Movement helpers must not steer a jump, shield roll, grab or attack.
pub fn movement_only(buttons: u32, right: [f32; 2]) -> bool {
    use crate::shared::native_input::{MAPPER_A, MAPPER_B, SEQUENCE_GUARD_INPUTS, SEQUENCE_JUMP_BUTTONS};
    buttons & (MAPPER_A | MAPPER_B | SEQUENCE_GUARD_INPUTS | SEQUENCE_JUMP_BUTTONS | RIGHT_STICK_DIRECTIONS) == 0
        && right == [0.; 2]
}

/// Manual actions retain their physical sticks; authored inputs never call this helper.
pub fn auto_walk_input(
    physical: [f32; 2],
    right: [f32; 2],
    buttons: u32,
    percent: f32,
) -> Option<[f32; 2]> {
    if !physical.iter().all(|axis| (-1.0..=1.0).contains(axis))
        || !(0.0..=100.0).contains(&percent)
        || !movement_only(buttons, right)
    {
        None
    } else {
        Some(auto_walk_stick(physical, percent))
    }
}

/// Release only outward manual walking input at a known ledge gap.
/// This uses copied motion, not geometry searches or native position writes.
pub fn stop_walk_at_ledge(
    stick: [f32; 2],
    position: [f32; 2],
    velocity: [f32; 2],
    spot: crate::policies::ledge_trap::LedgeSpot,
    stand_distance: f32,
) -> [f32; 2] {
    stop_walk_at_ledge_with_delay(stick, position, velocity, spot, stand_distance, 0)
}

/// Outward movement already queued before the release still closes the gap.
pub fn stop_walk_at_ledge_with_delay(
    mut stick: [f32; 2],
    position: [f32; 2],
    velocity: [f32; 2],
    spot: crate::policies::ledge_trap::LedgeSpot,
    stand_distance: f32,
    delay_frames: u8,
) -> [f32; 2] {
    if !position
        .iter()
        .chain(velocity.iter())
        .chain(spot.edge.iter())
        .all(|v| v.is_finite())
        || !spot.inward.is_finite()
        || spot.inward.abs() != 1.0
        || !stand_distance.is_finite()
        || stand_distance < 1.0
        || (position[1] - spot.edge[1]).abs() > 6.0
        || !stick[0].is_finite()
        || stick[0] * spot.inward >= 0.0
    {
        return stick;
    }
    let clearance = (position[0] - spot.edge[0]) * spot.inward;
    let closing_speed = (-velocity[0] * spot.inward).max(0.0);
    let stopping_frames = 3.0 + f32::from(delay_frames);
    if clearance - closing_speed * stopping_frames <= stand_distance + 0.1 {
        stick[0] = 0.0;
    }
    stick
}

/// Runtime Smash data carried by `TurboSettings`.
#[derive(Clone, Copy, Debug)]
pub struct TurboSettings {
    /// Normalized horizontal stick magnitude (0.05..=0.6) during crouch and creep phases.
    pub walk_strength: f32,
}
impl TurboSettings {
    pub(crate) const MIN_WALK_STRENGTH: f32 = 0.05;
    pub(crate) const MAX_WALK_STRENGTH: f32 = 0.6;
}
impl Default for TurboSettings {
    /// Returns the default value for this type.
    fn default() -> Self {
        Self {
            walk_strength: 0.45,
        }
    }
}

/// Grounded idle/walk/run/turn/crouch states qualify. Do not change game
/// statuses to force the macro through attacks, grabs, hitstop, or aerial states.
pub fn turbo_movement_allowed(status: i32, situation: i32, stopped: bool) -> bool {
    situation == situation::GROUND
        && !stopped
        && ((status::WAIT..=status::TURN_RUN_BRAKE).contains(&status)
            || (status::SQUAT..=status::SQUAT_RV).contains(&status))
}

/// Runtime Smash data carried by `TurboOutput`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurboOutput {
    pub stick: Option<[f32; 2]>,
}

/// Cleans up a deliberate full-stick reversal during a native dash/run. The
/// two-update hold is advanced by the shared game tick, never mapper polls, so
/// online input sampling cannot shorten the pivot window.
#[derive(Default)]
pub struct DashPivotAssist {
    last_direction: i8,
    active_direction: i8,
    dash_walk_direction: i8,
    updates_left: u8,
    last_tick: Option<i64>,
    last_output: TurboOutput,
}
impl DashPivotAssist {
    /// A higher-priority tool must not leave movement queued for handback.
    pub fn cancel_pending(&mut self) {
        *self = Self::default();
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(
        &mut self,
        tick: i64,
        status: i32,
        situation: i32,
        stopped: bool,
        physical_stick: [f32; 2],
    ) -> TurboOutput {
        // Revalidate before the duplicate cache: landing/stop/damage and fresh
        // physical vertical input can change between mapper polls online.
        if situation != situation::GROUND
            || stopped
            || !(status::WAIT..=status::TURN_RUN).contains(&status)
            || !physical_stick.iter().all(|v| (-1.0..=1.0).contains(v))
            || physical_stick[1].abs() > 0.3
            || physical_stick[0].abs() < 0.1
        {
            *self = Self::default();
            return TurboOutput::default();
        }
        if self
            .last_tick
            .is_some_and(|last| tick < last || tick.saturating_sub(last) > 1)
        {
            *self = Self::default();
        }
        if self.last_tick == Some(tick) {
            // A duplicate native tick can still contain newer physical input
            // online. Never replay an old reversal or walk cap against it.
            if self.last_output.stick.is_some_and(|stick| {
                stick[0] * physical_stick[0] < 0.
                    || (stick[0].abs() >= 0.8) != (physical_stick[0].abs() >= 0.8)
                    || stick[0].abs() >= 0.8 && !(status::DASH..=status::TURN_RUN).contains(&status)
            }) {
                self.cancel_pending();
                return TurboOutput::default();
            }
            return self.last_output;
        }
        let x = physical_stick[0];
        let direction = if x >= 0.8 {
            1
        } else if x <= -0.8 {
            -1
        } else {
            0
        };
        // Native common statuses 3..=8 cover dash/turn-dash/run/brake/turn-run.
        // Do not reshape ordinary walking, crouching, attacks, or aerial input.
        let movement_status = (status::DASH..=status::TURN_RUN).contains(&status);
        if !movement_status || direction == 0 {
            self.updates_left = 0;
            self.active_direction = 0;
        }
        if movement_status
            && direction != 0
            && self.last_direction != 0
            && direction == -self.last_direction
        {
            self.active_direction = direction;
            self.updates_left = 2;
        }
        // A full dash followed by a deliberate same-direction stick ease is a
        // dash-walk gesture. Keep the eased input at the fastest value below
        // the digital dash threshold; a continuously full stick still runs.
        if status == status::DASH && direction != 0 {
            self.dash_walk_direction = direction;
        }
        // Full deflection starts at |x| = 0.8 on either side. The early
        // return above already excludes neutral and invalid samples.
        let same_side = x * f32::from(self.dash_walk_direction) > 0.;
        let dash_walking = direction == 0 && same_side;
        if !same_side {
            self.dash_walk_direction = 0;
        }
        if direction != 0 {
            self.last_direction = direction;
        }
        let output = if self.updates_left != 0 {
            self.updates_left -= 1;
            TurboOutput {
                stick: Some([f32::from(self.active_direction), 0.0]),
            }
        } else if dash_walking {
            TurboOutput {
                stick: Some([f32::from(self.dash_walk_direction) * 0.49, 0.0]),
            }
        } else {
            TurboOutput::default()
        };
        self.last_tick = Some(tick);
        self.last_output = output;
        output
    }
}

/// Runtime Smash data carried by `TurboState`.
#[derive(Default)]
pub struct TurboState {
    direction: i8,
    next_phase: u32,
    last_tick: Option<i64>,
    last_output: TurboOutput,
}
impl TurboState {
    /// A selected button binding runs one crouch update and one gentle
    /// facing-direction walk update per cycle. Duplicate input updates reuse
    /// their output; releasing the binding or losing movement eligibility stops.
    pub fn sample_teabag(
        &mut self,
        settings: TurboSettings,
        tick: i64,
        held: bool,
        facing: f32,
        gameplay: bool,
        can_move: bool,
    ) -> TurboOutput {
        let direction = if facing.is_finite() && facing.abs() >= 0.5 {
            if facing < 0.0 {
                -1
            } else {
                1
            }
        } else {
            0
        };
        if !held || !gameplay || !can_move || direction == 0 {
            *self = Self::default();
            return TurboOutput::default();
        }

        if self.direction != direction || self.last_tick.is_some_and(|last| tick < last) {
            *self = Self::default();
            self.direction = direction;
        }
        if self.last_tick == Some(tick) {
            return self.last_output;
        }
        // Start creeping on the first crouch phase rather than spending the
        // initial update planted. Native crouch/walk rules still apply.
        let crouching = self.next_phase == 0;
        // Never propagate NaN into native controller memory if a direct caller
        // bypasses the validated text parser.
        let strength = if settings.walk_strength.is_finite() {
            settings.walk_strength.clamp(
                TurboSettings::MIN_WALK_STRENGTH,
                TurboSettings::MAX_WALK_STRENGTH,
            )
        } else {
            0.25
        };
        let output = TurboOutput {
            stick: Some([
                f32::from(direction) * strength,
                if crouching { -1.0 } else { 0.0 },
            ]),
        };
        self.next_phase = (self.next_phase + 1) % 2;
        self.last_tick = Some(tick);
        self.last_output = output;
        output
    }
}

/// Result consumed by the native mapper; tech/mash button ownership is composed
/// first. The shared stick overlay accepts analog mash as well as D-pad tools,
/// owning stick/attack/shield fields only while the active policy requests them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ManualFrame {
    pub buttons: ButtonTrace,
    pub stick: [f32; 2],
    pub owned_buttons: u32,
}
impl ManualFrame {
    /// Exclude recipe inputs and menu-reserved buttons from player jump intent.
    pub fn manual_jump(&self) -> bool {
        self.buttons.held & !self.owned_buttons & crate::shared::native_input::SEQUENCE_JUMP_BUTTONS != 0
    }
}

/// Shared controller history across manual and automatic input.
#[derive(Default)]
pub struct ManualOverlay {
    buttons: MapperButtonOverlay,
    last_requested: u32,
    guard_handoff: AssistGuardHandoff,
    had_stick_override: bool,
}
impl ManualOverlay {
    /// The first admitted poll may follow ordinary physical passthrough.
    pub fn from_previous_buttons(previous: u32) -> Self {
        Self {
            buttons: MapperButtonOverlay::from_previous_buttons(previous),
            ..Self::default()
        }
    }

    pub fn previously_held(&self, buttons: u32) -> bool {
        use crate::shared::native_input::{SEQUENCE_GRAB_BUTTONS, SEQUENCE_JUMP_BUTTONS};
        let previous = self.buttons.previous_manual_buttons();
        // Switching physical sources does not release the shared mapped action.
        previous & buttons != 0 || [SEQUENCE_GRAB_BUTTONS, SEQUENCE_JUMP_BUTTONS]
            .into_iter().any(|group| buttons & group != 0 && previous & group != 0)
    }

    /// A held human button cannot generate a new press without a release.
    /// Only retryable policies may defer a pulse. Authored inputs stay literal.
    pub fn needs_release(&self, owner: Option<crate::shared::controller::action_owner::Owner>, requested: u32) -> bool {
        use crate::shared::controller::action_owner::Owner;
        use crate::shared::native_input::{MAPPER_A, MAPPER_B};
        let pulse = match owner {
            Some(Owner::Counter | Owner::Reflect) => MAPPER_B,
            Some(Owner::Spacing) => MAPPER_A,
            _ => return false,
        };
        self.previously_held(requested & pulse)
    }

    /// Do not turn an old held shield into a new dodge when automation releases it.
    pub fn apply_for_owner(
        &mut self,
        owner: Option<crate::shared::controller::action_owner::Owner>,
        human: ButtonTrace,
        physical_stick: [f32; 2],
        consumed: u32,
        output: crate::shared::observations::gameplay::ControllerOutput,
    ) -> ManualFrame {
        use crate::shared::controller::{action_owner::Owner, mode_rules::ModeRules};
        use crate::shared::native_input::{fully_owned, SEQUENCE_GUARD_BUTTONS, SEQUENCE_GUARD_INPUTS};
        let tech = owner == Some(Owner::Safety);
        let blocked = self.guard_handoff.sample(
            tech || owner.is_some_and(ModeRules::automatic) || fully_owned(output.owned),
            human,
            SEQUENCE_GUARD_INPUTS,
            if tech { output.owned } else { output.owned & SEQUENCE_GUARD_BUTTONS },
            output.requested,
        );
        self.apply_controls(
            human, physical_stick, TurboOutput { stick: output.stick }, consumed,
            output.requested, output.owned | blocked,
        )
    }

    /// Applies the supplied configuration or action.
    pub fn apply(
        &mut self,
        human: ButtonTrace,
        physical_stick: [f32; 2],
        output: TurboOutput,
    ) -> ManualFrame {
        self.apply_controls(human, physical_stick, output, 0, 0, 0)
    }

    /// Compose an additional hold control through the SAME button history.
    /// Separate chained histories could fabricate edges when ownership changes.
    pub fn apply_controls(
        &mut self,
        human: ButtonTrace,
        physical_stick: [f32; 2],
        output: TurboOutput,
        extra_consumed: u32,
        requested_buttons: u32,
        owned_buttons: u32,
    ) -> ManualFrame {
        let previous_request = std::mem::replace(&mut self.last_requested, requested_buttons);
        // Invalid proposals relinquish stick ownership, including its prior
        // direction history, without dropping an independent button request.
        let output = TurboOutput {
            stick: output.stick.filter(|s| s.iter().all(|v| v.is_finite())),
        };
        if output.stick.is_none()
            && extra_consumed == 0
            && owned_buttons == 0
            && requested_buttons == 0
        {
            // One final history update releases any synthetic attack/shield
            // before returning ownership to fresh physical input.
            let buttons = self.buttons.apply_raw(human, 0, 0);
            let owned_buttons = if self.had_stick_override {
                LEFT_STICK_DIRECTIONS
            } else {
                0
            };
            self.had_stick_override = false;
            return ManualFrame {
                buttons,
                stick: physical_stick,
                owned_buttons,
            };
        }
        // The physical trigger was read before this call. Remove the D-pad
        // from all four words, including its history, so no taunt edge leaks.
        let physical = human.held | human.previous;
        let consumed = crate::shared::native_input::reserved_button_aliases(extra_consumed, physical);
        let owned_buttons = crate::shared::native_input::physical_button_aliases(owned_buttons);
        let human = remove_consumed(human, consumed);
        // Raw direction bits accompany the normalized stick floats. Without
        // owning those bits, a physically held direction could disagree with
        // the automated stick value during the original mapper's button queries.
        let mut owned = consumed | owned_buttons;
        let mut requested = requested_buttons;
        if let Some([x, y]) = output.stick {
            owned |= LEFT_STICK_DIRECTIONS;
            // Analog values remain authoritative. These coarse direction bits
            // keep full crouch input consistent without marking gentle walking
            // as a fully deflected digital stick direction.
            for (active, direction) in [
                (x >= 0.5, MAPPER_LEFT_STICK_RIGHT),
                (x <= -0.5, MAPPER_LEFT_STICK_LEFT),
                (y >= 0.5, MAPPER_LEFT_STICK_UP),
                (y <= -0.5, MAPPER_LEFT_STICK_DOWN),
            ] {
                if active && consumed & direction == 0 {
                    requested |= direction;
                }
            }
        }
        let affected = owned
            | if self.had_stick_override {
                LEFT_STICK_DIRECTIONS
            } else {
                0
            };
        self.had_stick_override = output.stick.is_some();
        ManualFrame {
            // Menu controls can share buttons with a configured recipe. Physical
            // menu presses were filtered above; retain explicitly owned macro
            // presses and their final release even when ownership ended this poll.
            buttons: remove_consumed(
                self.buttons.apply_raw(human, requested, owned),
                consumed & !(owned_buttons | previous_request),
            ),
            stick: output.stick.unwrap_or(physical_stick),
            owned_buttons: affected,
        }
    }
}

/// Apply consumption after history reconstruction too: old native trigger
/// history must never reappear as a synthetic taunt press/release.
fn remove_consumed(trace: ButtonTrace, mask: u32) -> ButtonTrace {
    ButtonTrace {
        held: trace.held & !mask,
        previous: trace.previous & !mask,
        pressed: trace.pressed & !mask,
        released: trace.released & !mask,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/manual_controls.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/manual_controls_takeover.rs"]
mod takeover_tests;

mod takeover {
    /// Constant-size physical-input history for explicit sequence handback.
    #[derive(Clone, Copy, Default)]
    pub struct ManualTakeover {
        previous: Option<(u32, [f32; 4])>,
        epoch: u64,
        action_epoch: u64,
    }
    impl ManualTakeover {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self {
                previous: None,
                epoch: 0,
                action_epoch: 0,
            }
        }
        /// Returns the current session epoch.
        pub fn epoch(&self) -> u64 {
            self.epoch
        }
        /// Returns the requested stick direction.
        pub fn stick(&self) -> [f32; 2] {
            self.previous
                .map_or([0.; 2], |(_, axes)| [axes[0], axes[1]])
        }
        /// Physical gameplay-button/C-stick edges, separate from movement intent.
        /// Committed automation reads the owner's frozen policy snapshot.
        pub fn action_epoch(&self) -> u64 {
            self.action_epoch
        }
        /// Checks whether shield input is currently held.
        pub fn shield_held(&self) -> bool {
            self.previous
                .is_some_and(|(buttons, _)| buttons & crate::shared::native_input::MAPPER_ZR != 0)
        }
        /// Recheck the latest physical report before committing a spacing poke.
        pub fn spacing_attack_clear(&self, status: i32) -> bool {
            use crate::shared::native_input::{SEQUENCE_GUARD_INPUTS, SEQUENCE_JUMP_BUTTONS};
            self.previous.is_some_and(|(buttons, _)| {
                buttons & (SEQUENCE_GUARD_INPUTS | SEQUENCE_JUMP_BUTTONS) == 0
            }) && self.stationary_assist(status)
        }

        /// A fresh action or deliberate shield roll takes priority over a
        /// passive guard tail after contact clears.
        pub fn manual_shield_action(&self) -> bool {
            use crate::shared::native_input::*;
            self.previous.is_some_and(|(buttons, axes)| {
                buttons & (MAPPER_A | MAPPER_B | SEQUENCE_JUMP_BUTTONS | SEQUENCE_GRAB_BUTTONS) != 0
                    || axes[2].abs() > 0.2 || axes[3].abs() > 0.2
                    || buttons & SEQUENCE_GUARD_BUTTONS != 0
                        && (axes[0].abs() > 0.7 || axes[1] < -0.7)
            })
        }
        /// Native WAIT can lag a fresh run input. Stationary assists must inspect
        /// the physical stick too; an existing shield still permits OOS actions.
        pub fn stationary_assist(&self, status: i32) -> bool {
            use crate::shared::native_input::*;
            self.previous.is_some_and(|(buttons, axes)| {
                if !axes.iter().all(|v| v.is_finite())
                    || buttons & (MAPPER_A | MAPPER_B | MAPPER_R) != 0
                    || axes[2].abs() > 0.2
                    || axes[3].abs() > 0.2
                {
                    return false;
                }
                let cap = if matches!(
                    status,
                    crate::fighters::native_states::GUARD_ON
                        | crate::fighters::native_states::GUARD
                ) && buttons & MAPPER_ZR != 0
                {
                    0.7
                } else {
                    0.2
                };
                axes[0].abs() <= cap && axes[1].abs() <= cap
            })
        }
        /// Grounded offense may use a held horizontal walk/run input. Native or
        /// freshly pressed shield keeps the stricter tilt/roll gate; manual attacks,
        /// C-stick, and strong vertical jump/drop intent keep player priority.
        pub fn grounded_grab_assist(&self, status: i32) -> bool {
            use crate::shared::native_input::*;
            self.previous.is_some_and(|(buttons, axes)| {
                if buttons & MAPPER_ZR != 0
                    || matches!(
                        status,
                        crate::fighters::native_states::GUARD_ON
                            ..=crate::fighters::native_states::GUARD_DAMAGE
                    )
                {
                    return self.stationary_assist(status);
                }
                axes.iter().all(|v| v.is_finite())
                    && axes[1].abs() <= 0.7
                    && axes[2].abs() <= 0.2
                    && axes[3].abs() <= 0.2
                    && buttons & (MAPPER_A | MAPPER_B | MAPPER_R) == 0
            })
        }
        /// Updates the toggle state from the current button sample and match state.
        pub fn sample(&mut self, buttons: u32, sticks: [f32; 4]) {
            use crate::shared::native_input::*;
            let mask = MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y | MAPPER_R | MAPPER_ZR | MAPPER_ZL;
            let axis_changed = |(new, old): (&f32, &f32)| {
                new.is_finite()
                    && old.is_finite()
                    && ((new.abs() > 0.25) != (old.abs() > 0.25) || (*new - *old).abs() > 0.2)
            };
            if let Some((old_buttons, old)) = self.previous {
                let pressed = buttons & !old_buttons & mask != 0;
                let moved = sticks.iter().zip(&old).any(axis_changed);
                if pressed || moved {
                    self.epoch = self.epoch.wrapping_add(1);
                }
                let cstick_moved = sticks[2..].iter().zip(&old[2..]).any(axis_changed);
                if pressed || cstick_moved {
                    self.action_epoch = self.action_epoch.wrapping_add(1);
                }
            }
            self.previous = Some((buttons, sticks));
        }
    }
}
pub use takeover::ManualTakeover;
