//! Prepare on report copies. Only this consumer applies the temporary controller overlay.
// Only generated axes are constrained. An unchanged physical packet passes through.
pub(crate) fn overlay_changed(before: &Controller, after: &Controller) -> Option<bool> {
    let axes = |r: &Controller| [r.left_stick_x, r.left_stick_y, r.right_stick_x,
        r.right_stick_y, r.left_trigger, r.right_trigger];
    let mut changed = before.current_buttons != after.current_buttons
        || before.previous_buttons != after.previous_buttons || before.just_down != after.just_down
        || before.just_release != after.just_release;
    for (i, (old, new)) in axes(before).into_iter().zip(axes(after)).enumerate() {
        if old.to_bits() == new.to_bits() { continue; }
        let min = if i < 4 { -1.0 } else { 0.0 };
        if !(min..=1.0).contains(&new) { return None; }
        changed = true;
    }
    Some(changed)
}

#[cfg(not(test))]
pub(crate) fn submit_input(index: i32, before: &Controller, after: &Controller, flags: u64) -> bool {
    use api::input::{AssistedInput, AssistedState, REPORT_ASSISTED};
    let Some(changed) = overlay_changed(before, after) else { return false };
    let _: Option<()> = crate::reader_client::call(REPORT_ASSISTED, &AssistedInput {
        index, flags: Some(flags | (u64::from(changed) << 2)),
        state: Some(AssistedState {
            buttons: after.current_buttons,
            sticks: [after.left_stick_x, after.left_stick_y, after.right_stick_x, after.right_stick_y],
            triggers: [after.left_trigger, after.right_trigger],
        }),
    });
    changed
}

/// `pad` is the validated native controller for this synchronous v7 mapper call only.
#[cfg(not(test))]
pub(crate) unsafe fn apply_input(pad: *mut c_void, r: &Controller) {
    let pad = pad.cast::<api::controller_layout::Controller>();
    (*pad).current_buttons = r.current_buttons;
    (*pad).previous_buttons = r.previous_buttons;
    (*pad).just_down = r.just_down;
    (*pad).just_release = r.just_release;
    (*pad).left_stick_x = r.left_stick_x;
    (*pad).left_stick_y = r.left_stick_y;
    (*pad).right_stick_x = r.right_stick_x;
    (*pad).right_stick_y = r.right_stick_y;
    (*pad).left_trigger = r.left_trigger;
    (*pad).right_trigger = r.right_trigger;
}
pub(crate) use api::{MappedInputs, Report as Controller};
use kirby_assist_core::{
    bridge::api,
    shared::native_input::{selected_controller_mapper, MAPPER_SLOT_COUNT},
};
use std::ffi::c_void;
pub(crate) type CallbackGuard<'a> = api::controller_layout::CallbackGuard<'a>;

/// The reader already unwrapped the native controller and copied its physical report.
/// # Safety
/// A non-null, aligned report must be valid for this synchronous mapper callback.
pub(crate) unsafe fn selected_controller(
    report: *mut c_void,
    index: i32,
    player_index: u32,
) -> Option<*mut Controller> {
    let report = report.cast::<Controller>();
    if report.is_null() || !report.is_aligned() || !(0..MAPPER_SLOT_COUNT).contains(&index) {
        return None;
    }
    selected_controller_mapper(player_index, (*report).npad, index).map(|_| report)
}

/// Reads the held, previous, pressed, and released native button masks.
/// # Safety
/// `controller` must point to a valid controller with the pinned layout.
pub(crate) unsafe fn trace(controller: *const Controller) -> ButtonTrace {
    ButtonTrace {
        held: (*controller).current_buttons,
        previous: (*controller).previous_buttons,
        pressed: (*controller).just_down,
        released: (*controller).just_release,
    }
}
/// Reads the native connection byte without changing its interpretation.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn connected(controller: *mut Controller) -> u8 {
    (*controller).connected
}

/// Copies the current native mapper result without retaining a native borrow.
/// # Safety
/// `output` must point to a readable, aligned native mapper result during the copy.
pub(crate) unsafe fn mapped_inputs(output: *const c_void) -> MappedInputs {
    *output.cast::<MappedInputs>()
}
use kirby_assist_core::shared::native_input::ButtonTrace;
const WRITABLE_REPORT_BUTTONS: u32 = {
    use kirby_assist_core::shared::native_input::*;
    GAMEPLAY_BUTTONS | MAPPER_MENU | MAPPER_LEFT_STICK_DIRECTIONS
};

/// Owns a snapshot of all input fields temporarily overwritten by mapping.
pub(crate) struct ControllerRestore {
    /// Native controller pointer whose temporary overlay must be reverted.
    pub(crate) controller: *mut Controller,
    /// Copied held/previous/pressed/released button history.
    pub(crate) physical: ButtonTrace,
    /// Copied left-stick X/Y values.
    pub(crate) stick: [f32; 2],
    /// Copied right-stick X/Y values.
    pub(crate) right_stick: [f32; 2],
    /// Copied left/right analog trigger values.
    pub(crate) triggers: [f32; 2],
}

impl ControllerRestore {
    /// Apply a raw report to the live controller captured for this poll.
    /// Unknown native bits stay physical and trigger axes can only be released.
    pub(crate) unsafe fn apply(
        &self,
        mut buttons: ButtonTrace,
        left: [f32; 2],
        right: [f32; 2],
        suppressed: u32,
    ) -> bool {
        use kirby_assist_core::shared::native_input::*;
        if !left.into_iter().chain(right).all(f32::is_finite) {
            return false;
        }
        let merge = |physical, proposed| {
            (physical & !WRITABLE_REPORT_BUTTONS) | (proposed & WRITABLE_REPORT_BUTTONS)
        };
        buttons.held = merge(self.physical.held, buttons.held);
        buttons.previous = merge(self.physical.previous, buttons.previous);
        for pair in [
            MAPPER_DPAD_LEFT | MAPPER_DPAD_RIGHT,
            MAPPER_DPAD_UP | MAPPER_DPAD_DOWN,
        ] {
            if buttons.held & pair == pair && self.physical.held & pair != pair {
                buttons.held = (buttons.held & !pair) | (self.physical.held & pair);
            }
            if buttons.previous & pair == pair && self.physical.previous & pair != pair {
                buttons.previous = (buttons.previous & !pair) | (self.physical.previous & pair);
            }
        }
        // Derive changed edges from the report. Preserve untouched native history.
        let changed = (buttons.held ^ self.physical.held)
            | (buttons.previous ^ self.physical.previous)
            | ((buttons.pressed ^ self.physical.pressed)
                | (buttons.released ^ self.physical.released))
                & WRITABLE_REPORT_BUTTONS;
        buttons.pressed =
            (self.physical.pressed & !changed) | (buttons.held & !buttons.previous & changed);
        buttons.released =
            (self.physical.released & !changed) | (buttons.previous & !buttons.held & changed);
        let axis = |v: f32| v.clamp(-1., 1.);
        self.write(
            buttons,
            if left == self.stick {
                left
            } else {
                left.map(axis)
            },
            if right == self.right_stick {
                right
            } else {
                right.map(axis)
            },
            report_trigger_axes(self.triggers, suppressed, self.physical.held),
        );
        true
    }

    unsafe fn write(
        &self,
        buttons: ButtonTrace,
        left: [f32; 2],
        right: [f32; 2],
        triggers: [f32; 2],
    ) {
        let controller = self.controller;
        (*controller).current_buttons = buttons.held;
        (*controller).previous_buttons = buttons.previous;
        (*controller).just_down = buttons.pressed;
        (*controller).just_release = buttons.released;
        [(*controller).left_stick_x, (*controller).left_stick_y] = left;
        [(*controller).right_stick_x, (*controller).right_stick_y] = right;
        [(*controller).left_trigger, (*controller).right_trigger] = triggers;
    }

    pub(crate) unsafe fn restore(self) {
        self.write(self.physical, self.stick, self.right_stick, self.triggers);
    }
}

pub(crate) unsafe fn consume_menu_input(
    controller: *mut Controller,
    consumed: u32,
) -> Option<ControllerRestore> {
    use kirby_assist_core::shared::native_input::{report_trigger_axes, reserved_button_aliases};
    let physical = trace(controller);
    let consumed = reserved_button_aliases(consumed, physical.held | physical.previous)
        & WRITABLE_REPORT_BUTTONS;
    if consumed == 0 {
        return None;
    }
    let saved = ControllerRestore {
        controller,
        physical,
        stick: [(*controller).left_stick_x, (*controller).left_stick_y],
        right_stick: [(*controller).right_stick_x, (*controller).right_stick_y],
        triggers: [(*controller).left_trigger, (*controller).right_trigger],
    };
    let buttons = physical.without(consumed);
    // A menu-only packet preserves the native stick values. Invalid axes can
    // veto a generated report without reintroducing reserved button edges.
    saved.write(
        buttons,
        saved.stick,
        saved.right_stick,
        report_trigger_axes(saved.triggers, consumed, physical.held),
    );
    Some(saved)
}

/// Reads physical left-stick axes at the caller's existing sampling point.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn left_stick(controller: *mut Controller) -> [f32; 2] {
    [(*controller).left_stick_x, (*controller).left_stick_y]
}

/// Reads physical right-stick axes at the caller's existing sampling point.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn right_stick(controller: *mut Controller) -> [f32; 2] {
    [(*controller).right_stick_x, (*controller).right_stick_y]
}

/// Reads physical analog-trigger axes at the caller's existing sampling point.
/// # Safety
/// `controller` must be a live, aligned native controller.
pub(crate) unsafe fn triggers(controller: *mut Controller) -> [f32; 2] {
    [(*controller).left_trigger, (*controller).right_trigger]
}
