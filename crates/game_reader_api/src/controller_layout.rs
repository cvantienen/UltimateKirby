//! Shared pinned v7 controller prefix. Never store a native pointer beyond its mapper callback.
use crate::Report;
use std::sync::atomic::{AtomicBool, Ordering};

/// Prevents nested native callbacks from entering shared state.
pub struct CallbackGuard<'a>(&'a AtomicBool);

impl<'a> CallbackGuard<'a> {
    pub fn acquire(busy: &'a AtomicBool) -> Option<Self> {
        busy.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Self(busy))
    }
}

impl Drop for CallbackGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Size of the opaque native gyro/repeat prefix.
const CONTROLLER_GYRO_REPEAT_BYTES: usize = 0x58;
/// Size of the native controller color/flag byte group.
const CONTROLLER_COLOR_FLAGS_BYTES: usize = 0x17;
/// Number of trailing native flag bytes before the NPad ID.
const CONTROLLER_TRAILING_FLAGS_BYTES: usize = 8;
/// Number of auto-repeat words represented by the native prefix.
const CONTROLLER_AUTOREPEAT_WORDS: usize = 3;
/// Expected byte offset of the current held-button word.
const CONTROLLER_CURRENT_BUTTONS_OFFSET_BYTES: usize = 8;
/// Expected byte offset of the previous held-button word.
const CONTROLLER_PREVIOUS_BUTTONS_OFFSET_BYTES: usize = 0xc;
/// Expected byte offset of the left-stick X value.
const CONTROLLER_LEFT_STICK_X_OFFSET_BYTES: usize = 0x10;
/// Expected byte offset of the left-stick Y value.
const CONTROLLER_LEFT_STICK_Y_OFFSET_BYTES: usize = 0x14;
/// Expected byte offset of the left-trigger value.
const CONTROLLER_LEFT_TRIGGER_OFFSET_BYTES: usize = 0x18;
/// Expected byte offset of the right-stick X value.
const CONTROLLER_RIGHT_STICK_X_OFFSET_BYTES: usize = 0x20;
/// Expected byte offset of the right-stick Y value.
const CONTROLLER_RIGHT_STICK_Y_OFFSET_BYTES: usize = 0x24;
/// Expected byte offset of the right-trigger value.
const CONTROLLER_RIGHT_TRIGGER_OFFSET_BYTES: usize = 0x28;
/// Expected byte offset of the native just-pressed mask.
const CONTROLLER_JUST_DOWN_OFFSET_BYTES: usize = 0x88;
/// Expected byte offset of the native just-released mask.
const CONTROLLER_JUST_RELEASE_OFFSET_BYTES: usize = 0x8c;
/// Expected byte offset of native auto-repeat history.
const CONTROLLER_AUTOREPEAT_OFFSET_BYTES: usize = 0x90;
/// Expected byte offset of the native controller-style field.
const CONTROLLER_STYLE_OFFSET_BYTES: usize = 0x9c;
/// Expected byte offset of the native connection flag.
const CONTROLLER_CONNECTED_OFFSET_BYTES: usize = 0xbb;
/// Expected byte offset of the native NPad identifier.
const CONTROLLER_NPAD_OFFSET_BYTES: usize = 0xc4;
/// Pinned native prefix. Padding preserves the offsets of later fields.
#[repr(C)]
pub struct Controller {
    /// Native vtable pointer at byte offset zero.
    pub vtable: usize,
    /// Current held-button bitfield.
    pub current_buttons: u32,
    /// Previous poll's held-button bitfield.
    pub previous_buttons: u32,
    /// Left-stick horizontal axis in the native controller layout.
    pub left_stick_x: f32,
    /// Left-stick vertical axis in the native controller layout.
    pub left_stick_y: f32,
    /// Left analog-trigger value.
    pub left_trigger: f32,
    /// Padding word preserving the pinned right-stick offset.
    pub left_padding: u32,
    /// Right-stick horizontal axis in the native controller layout.
    pub right_stick_x: f32,
    /// Right-stick vertical axis in the native controller layout.
    pub right_stick_y: f32,
    /// Right analog-trigger value.
    pub right_trigger: f32,
    /// Padding word preserving the pinned native field offsets.
    pub right_padding: u32,
    // Rest of the native gyro/repeat prefix remains untouched.
    /// Opaque native gyro/repeat bytes between analog inputs and edge history.
    pub sticks_gyro_repeat: [u8; CONTROLLER_GYRO_REPEAT_BYTES],
    /// Buttons newly pressed in the current poll.
    pub just_down: u32,
    /// Buttons released in the current poll.
    pub just_release: u32,
    /// Native auto-repeat history words.
    pub autorepeat: [u32; CONTROLLER_AUTOREPEAT_WORDS],
    /// Native controller style identifier.
    pub style: u32,
    /// Native controller/player ID value.
    pub controller_id: u32,
    /// Opaque native color and flag bytes.
    pub colors_and_flags: [u8; CONTROLLER_COLOR_FLAGS_BYTES],
    /// Native connected-state byte.
    pub connected: u8,
    /// Opaque trailing flag bytes before the NPad identifier.
    pub trailing_flags: [u8; CONTROLLER_TRAILING_FLAGS_BYTES],
    /// Native NPad identifier used to validate the controller route.
    pub npad: u32,
}
// Compile-time checks catch mistakes in OUR declared layout. They cannot prove
// that an unknown/new game executable uses that same layout.
const _: () = {
    assert!(
        std::mem::offset_of!(Controller, current_buttons)
            == CONTROLLER_CURRENT_BUTTONS_OFFSET_BYTES
    );
    assert!(
        std::mem::offset_of!(Controller, previous_buttons)
            == CONTROLLER_PREVIOUS_BUTTONS_OFFSET_BYTES
    );
    assert!(std::mem::offset_of!(Controller, left_stick_x) == CONTROLLER_LEFT_STICK_X_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, left_stick_y) == CONTROLLER_LEFT_STICK_Y_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, left_trigger) == CONTROLLER_LEFT_TRIGGER_OFFSET_BYTES);
    assert!(
        std::mem::offset_of!(Controller, right_stick_x) == CONTROLLER_RIGHT_STICK_X_OFFSET_BYTES
    );
    assert!(
        std::mem::offset_of!(Controller, right_stick_y) == CONTROLLER_RIGHT_STICK_Y_OFFSET_BYTES
    );
    assert!(
        std::mem::offset_of!(Controller, right_trigger) == CONTROLLER_RIGHT_TRIGGER_OFFSET_BYTES
    );
    assert!(std::mem::offset_of!(Controller, just_down) == CONTROLLER_JUST_DOWN_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, just_release) == CONTROLLER_JUST_RELEASE_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, autorepeat) == CONTROLLER_AUTOREPEAT_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, style) == CONTROLLER_STYLE_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, connected) == CONTROLLER_CONNECTED_OFFSET_BYTES);
    assert!(std::mem::offset_of!(Controller, npad) == CONTROLLER_NPAD_OFFSET_BYTES);
};

impl Controller {
    pub fn report(&self) -> Report {
        Report {
            current_buttons: self.current_buttons,
            previous_buttons: self.previous_buttons,
            just_down: self.just_down,
            just_release: self.just_release,
            left_stick_x: self.left_stick_x,
            left_stick_y: self.left_stick_y,
            right_stick_x: self.right_stick_x,
            right_stick_y: self.right_stick_y,
            left_trigger: self.left_trigger,
            right_trigger: self.right_trigger,
            connected: self.connected,
            npad: self.npad,
            autorepeat: self.autorepeat,
        }
    }
}
