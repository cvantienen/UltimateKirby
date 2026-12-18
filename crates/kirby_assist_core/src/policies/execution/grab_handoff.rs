//! Mapper receipt shared by ledge/button tapes, automatic responses and manual
//! Catch. Never turn a delivered Grab into a competing Special/throw packet.
use crate::shared::controller::action_owner::native_grab_active;
use crate::shared::controller::action_owner::Intent;
use crate::shared::controller::action_owner::Owner;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;
use crate::policies::ledge_trap::sequence_interrupted;
use crate::policies::ledge_trap::NativeAttempt;
use crate::shared::native_input::SEQUENCE_GRAB_BUTTONS;
use crate::shared::native_input::MAPPER_ZR;
/// Runtime Smash data carried by `GrabHandoff`.
#[derive(Default)]
pub struct GrabHandoff {
    pending: bool,
    target: Option<u32>,
    owner: Option<Owner>,
    delivery: crate::policies::move_input::DeliveryBudget,
    previous_request: bool,
    previous_catch: bool,
    native_clock: NativeAttempt,
    native_context: Option<GameplayContext>,
    enemy_clock: NativeAttempt,
    enemy_id: Option<u32>,
    packets: u8,
    last_packet: Option<i64>,
}
/// Airborne, caught or otherwise interrupted fighters cannot be waiting on a Grab.
fn receipt_ends(status: i32, situation: i32) -> bool {
    situation != crate::fighters::native_states::situation::GROUND
        || native_grab_active(status)
        || sequence_interrupted(status)
}
impl GrabHandoff {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            pending: false,
            target: None,
            owner: None,
            delivery: crate::policies::move_input::DeliveryBudget::new(),
            previous_request: false,
            previous_catch: false,
            native_clock: NativeAttempt::new(),
            native_context: None,
            enemy_clock: NativeAttempt::new(),
            enemy_id: None,
            packets: 0,
            last_packet: None,
        }
    }
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    /// Checks whether a pending operation is stored.
    pub fn pending(&self) -> bool {
        self.pending
    }

    /// New receipts require a known grounded state that can buffer a grab.
    pub fn can_queue(status: i32, situation: i32) -> bool {
        status >= 0 && !receipt_ends(status, situation)
    }
    /// Admission must retain a queued Grab from another owner. Discarding its
    /// receipt can turn a new ledge Special into a throw when Catch arrives late.
    pub fn reserve_ledge_inputs(&self) -> bool {
        !self.pending || self.owner == Some(Owner::Ledge)
    }
    pub fn grab_packet(mut out: ControllerOutput) -> ControllerOutput {
        if out.requested & SEQUENCE_GRAB_BUTTONS != 0 {
            out.requested &= SEQUENCE_GRAB_BUTTONS | MAPPER_ZR;
            out.stick = Some([out.stick.map_or(0., |s| s[0]), 0.]);
            out.native_short_hop = false;
        }
        out
    }
    /// Records the time of the latest fighter observation.
    pub fn observe(&mut self, valid: bool, status: i32, situation: i32) {
        if !valid || receipt_ends(status, situation) || self.delivery.exhausted() {
            self.clear_receipt();
            if !valid {
                self.previous_request = false;
                self.previous_catch = false;
            }
        }
    }
    /// Forget the receipt but keep the request/catch edge memory and the last
    /// native sample, so a held button is not mistaken for a new request.
    fn clear_receipt(&mut self) {
        *self = Self {
            previous_request: self.previous_request,
            previous_catch: self.previous_catch,
            native_context: self.native_context,
            ..Self::new()
        };
    }
    /// Live observations expire on native progress, not controller polls. A
    /// missing/frozen observation cannot prove a queued Catch has expired.
    /// This receipt emits no input while awaiting acknowledgment.
    pub fn observe_native(&mut self, valid: bool, context: Option<GameplayContext>) {
        if !valid {
            *self = Self::new();
            return;
        }
        let Some(c) = context else {
            return;
        };
        self.native_context = Some(c);
        if receipt_ends(c.status, c.situation) {
            self.clear_receipt();
        } else if self.pending {
            self.native_clock.advance_pause(c, None, u16::MAX);
            if self.native_clock.elapsed() >= crate::policies::move_input::ACCEPTANCE_TIMEOUT {
                self.clear_receipt();
            }
        }
    }
    /// Held shield can have a static animation even while the game advances.
    /// Reuse a current opponent motion already read by the active watch; never
    /// poll another fighter or count controller ticks as simulated frames.
    pub fn observe_enemy_progress(&mut self, c: GameplayContext, enemy: Option<Opponent>) {
        if !self.pending {
            return;
        }
        let sample = enemy
            .filter(|e| self.target.is_none_or(|id| id == e.id))
            .and_then(|e| e.motion.map(|m| (e, m)))
            .filter(|(_, motion)| {
                !c.stopped
                    && crate::shared::timing::clock_known(motion.kind, motion.frame, motion.rate)
            });
        let Some((enemy, motion)) = sample else {
            self.track_enemy(None);
            return;
        };
        self.track_enemy(Some(enemy.id));
        self.enemy_clock.advance_pause(
            GameplayContext {
                status: enemy.status,
                motion_kind: motion.kind,
                motion_frame: motion.frame,
                motion_rate: motion.rate,
                ..c
            },
            None,
            u16::MAX,
        );
        if self.enemy_clock.elapsed() >= crate::policies::move_input::ACCEPTANCE_TIMEOUT {
            self.clear_receipt();
        }
    }
    /// The opponent clock restarts whenever the watched opponent changes or a
    /// sample is missed.
    fn track_enemy(&mut self, id: Option<u32>) {
        if id.is_none() || self.enemy_id != id {
            self.enemy_clock = NativeAttempt::new();
            self.enemy_id = id;
        }
    }
    pub fn shield_packet(out: ControllerOutput, right: Option<[f32; 2]>) -> bool {
        out.requested == MAPPER_ZR
            && out.stick.is_none_or(|s| s == [0.; 2])
            && right.is_none_or(|s| s == [0.; 2])
    }
    pub fn restrict(&self, intents: &mut [Intent]) {
        if self.pending {
            for i in intents {
                if !crate::shared::controller::mode_rules::ModeRules::permits_grab_wait(i.owner, self.owner)
                {
                    i.present = false;
                }
            }
        }
    }
    /// Same owner's remaining neutral-axis Grab pulse is safe. At its first
    /// other action, abort playback and retain only this input-free receipt.
    pub fn permits(
        &self,
        owner: Option<Owner>,
        out: ControllerOutput,
        right: Option<[f32; 2]>,
    ) -> bool {
        if !self.pending || owner == Some(Owner::Safety) || Self::shield_packet(out, right) {
            return true;
        }
        let own = owner.is_some() && owner == self.owner;
        let idle = out.requested == 0 && out.stick.is_none_or(|s| s == [0.; 2]);
        let grab_pulse = self.packets < 4
            && out.requested & SEQUENCE_GRAB_BUTTONS != 0
            && out.requested & !(SEQUENCE_GRAB_BUTTONS | MAPPER_ZR) == 0
            && out.stick.is_none_or(|s| s[1] == 0.);
        own && right.is_none_or(|s| s == [0.; 2]) && (idle || grab_pulse)
    }
    /// Called after the original mapper, once per delivered controller tick.
    pub fn mapped(
        &mut self,
        tick: i64,
        owner: Option<Owner>,
        requested_grab: bool,
        native_catch: bool,
        eligible: bool,
    ) {
        self.mapped_for(tick, owner, None, requested_grab, native_catch, eligible);
    }

    /// Only the initiating assisted input can assign a target to the receipt.
    pub fn mapped_for(
        &mut self,
        tick: i64,
        owner: Option<Owner>,
        target: Option<u32>,
        requested_grab: bool,
        native_catch: bool,
        eligible: bool,
    ) {
        let new_grab_request = requested_grab && !self.previous_request;
        let new_native_catch = native_catch && !self.previous_catch;
        let fresh = new_grab_request || new_native_catch;
        if eligible && !self.pending && fresh {
            self.clear_receipt();
            self.pending = true;
            self.owner = owner;
            if new_grab_request {
                self.target = target;
            }
            if let Some(c) = self.native_context {
                self.native_clock.advance_pause(c, None, u16::MAX);
            }
        }
        self.previous_request = requested_grab;
        self.previous_catch = native_catch;
        if self.pending {
            self.delivery.mapped(tick);
            if (requested_grab || native_catch) && self.last_packet != Some(tick) {
                self.packets = self.packets.saturating_add(1);
                self.last_packet = Some(tick);
            }
        }
    }
}
