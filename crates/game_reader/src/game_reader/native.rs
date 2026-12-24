//! Minimal game ABI declarations checked against skyline-smash revision
//! d2ca90d9ecffdf9bf58efe6bcf4dd49f62ea1435 (MIT).
//! Additional clock and stage declarations follow smash-rs sv_information
//! and ai_extras/ai_stage. Module accessors are borrowed only within callbacks.
//! Game version compatibility still requires on-device verification.
//!
//! FFI means Foreign Function Interface: these declarations describe functions
//! already provided by the game. They do not contain their implementations.
//! `link_name` identifies the C++ export; Rust names below make callers readable.
//! `extern "C"` selects the calling convention, not a network connection.
//!
//! To add a game query, verify its symbol, parameter types, and return type in
//! compatible upstream bindings first. A declaration that compiles can still
//! describe the wrong native ABI. Keep new declarations narrow and read-only.
use std::ffi::c_void;

/// Run one native ground ray and account for it in enabled probes.
/// `ray_displacement` is the ray's travel from `ray_origin`, not a second
/// endpoint.
/// Calls the pinned native ray-collision routine using the supplied origin and displacement.
/// # Safety
/// `module_accessor` must point to a live game object for the duration of the
/// call. `ray_origin` and `ray_displacement` must point to initialized,
/// correctly laid-out `Vector2` values that remain valid until the game call
/// returns. The running game must match the pinned ABI documented above.
#[inline]
pub unsafe fn ray_check(
    module_accessor: *mut Object,
    ray_origin: *const Vector2,
    ray_displacement: *const Vector2,
    check_passable_ground: bool,
) -> u64 {
    native_ray_check(module_accessor, ray_origin, ray_displacement, check_passable_ground)
}
// We treat game-owned objects as opaque pointers. Rust must not allocate/free
// them or assume they remain valid across loading, respawn, or match changes.
/// Opaque stand-in for a game-owned object allocation.
pub type Object = c_void;

/// Rejects null or misaligned native object addresses; does not prove liveness.
#[inline]
pub fn object_pointer_aligned(object: *const Object) -> bool {
    !object.is_null() && object.cast::<usize>().is_aligned()
}
/// Byte offset of the battle-object ID in the pinned native layout.
pub const BATTLE_OBJECT_ID_OFFSET_BYTES: usize = 8;
/// Index of the most recently recorded previous status.
#[cfg(test)]
pub const LATEST_PREVIOUS_STATUS_HISTORY_INDEX: u32 = 0;
// Aggregate main, gravity, and damage knockback energy in sum-speed queries.
/// Native reserve selector that aggregates all kinetic energy sources.
pub const ALL_KINETIC_ENERGY_RESERVES: i32 = -1;

/// Read the object ID from the pinned BattleObject layout.
/// Loads the object identifier at the verified battle-object byte offset.
/// # Safety
/// `object` must be a live, non-null game object with the pinned ABI layout.
#[inline]
pub unsafe fn battle_object_id(object: *mut Object) -> u32 {
    object.cast::<u8>().add(BATTLE_OBJECT_ID_OFFSET_BYTES).cast::<u32>().read()
}

// Verified in the pinned lua_const.rs; HIT is 0x2 (0x1 is not a hit mask).
/// Native collision-mask bit identifying hit contact.
pub const COLLISION_KIND_MASK_HIT: i32 = 0x2;
// The game's Vector2 contains two adjacent floats. repr(C) fixes their layout
// so pointers passed to ray_check refer to the format the game expects.
#[repr(C)]
/// ABI-compatible pair of native floating-point coordinates.
pub struct Vector2 {
    /// Horizontal component in the native two-float vector.
    pub x: f32,
    /// Vertical component in the native two-float vector.
    pub y: f32,
}
// Native by-value Vector3f is three adjacent floats (12 bytes), checked against
// the pinned phx::Vector3f declaration. It is borrowed data, not a game object.
#[repr(C)]
/// ABI-compatible triple of native floating-point coordinates.
pub struct Vector3 {
    /// Horizontal component of the native three-float vector.
    pub x: f32,
    /// Vertical component of the native three-float vector.
    pub y: f32,
    /// Depth component of the native three-float vector.
    pub z: f32,
}
extern "C" {
    // Pinned GroundUtility binding and GROUND_DEAD_AREA_CHECK_RESULT enum.
    // Read-only point classification; no Lua state or module offsets required.
    #[link_name = "\u{1}_ZN3app13GroundUtility15check_dead_areaERKN3phx8Vector3fE"]
    /// Classifies a world-space point against native blast/dead areas.
    pub fn check_dead_area(point: *const Vector3) -> i32;
}
// Read-only AttackData prefix from the pinned skyline-smash cpp.rs. Never
// retain this pointer across native calls; copy only currently active slots.
#[repr(C)]
#[derive(Clone, Copy)]
/// Copyable prefix of native attack geometry and damage fields.
pub struct AttackGeometry {
    /// First endpoint's local X coordinate.
    pub x: f32,
    /// First endpoint's local Y coordinate.
    pub y: f32,
    /// First endpoint's local Z coordinate.
    pub z: f32,
    /// Padding word in the pinned native structure.
    pub padding: u32,
    /// Optional second endpoint's local X coordinate.
    pub x2: f32,
    /// Optional second endpoint's local Y coordinate.
    pub y2: f32,
    /// Optional second endpoint's local Z coordinate.
    pub z2: f32,
    /// Copy-owned shape, populated from the guarded tail, never native padding.
    pub shape: u32,
    /// Native attack power value.
    pub power: f32,
    /// Native hitbox radius/size.
    pub size: f32,
    /// Native launch-angle setting.
    pub angle: i32,
    /// Knockback growth parameter.
    pub kbg: i32,
    /// Fixed knockback parameter.
    pub fkb: i32,
    /// Base knockback parameter.
    pub bkb: i32,
    /// Native slip chance/value.
    pub slip: f32,
    /// Native hitlag multiplier.
    pub hitlag: f32,
    /// Native SDI multiplier.
    pub sdi: f32,
    /// Native joint hash used to transform local geometry to world space.
    pub node: u64,
    /// Target category mask (the legacy query calls this check_type).
    pub target_category: u16,
    /// Normalized after copy. Native 0x52 is situation, 0x53 is target_lr.
    pub situation: u16,
    pub target_part: u16,
    /// Copy-owned storage in the native alignment gap, never read as a field.
    pub target_lr: u16,
    pub attribute: u64,
    pub sound_level: u8,
    pub sound_attribute: u8,
    // Copy-owned tail. Never extend the native prefix copy past 0x61.
    pub reflectable: u8,
    pub absorbable: u8,
    pub shield: u8,
    pub no_scale: u8,
    pub catch_only: u8,
    pub properties_known: u8,
}

impl AttackGeometry {
    fn valid_target_fields(&self) -> bool {
        self.target_category & !0x3f == 0 && self.situation & !7 == 0 && self.target_lr <= 1
    }

    pub(crate) fn valid_masks(&self) -> bool {
        self.valid_target_fields() && self.target_part & !0x1f == 0
    }

    // Observed on 13.0.5 Kirby attacks. Preserve the entire raw u16. The
    // extra bits have no verified targeting semantics. Only the recorder may
    // attempt the independently guarded copy of the remaining properties.
    pub(crate) fn recording_mask_variant(&self) -> bool {
        self.valid_target_fields() && self.target_part == 0xff1f
    }

    /// A missing tail or unsupported mask must never authorize a defensive input.
    pub(crate) fn targets_fighter(&self) -> Option<bool> {
        if self.properties_known != 1 || !self.valid_masks()
            || self.shield > 1 || self.no_scale > 1 || self.catch_only > 1
        {
            return None;
        }
        // COLLISION_CATEGORY_MASK_FIGHTER. Catch-only hits require an existing victim.
        Some(self.target_category & 1 != 0 && self.target_part != 0 && self.catch_only == 0)
    }
}

#[cfg(test)]
pub fn attack_capabilities(data: &AttackGeometry) -> Option<(bool, bool)> {
    let targets = data.targets_fighter()?;
    (data.reflectable <= 1 && data.absorbable <= 1)
        .then_some((targets && data.reflectable != 0, targets && data.absorbable != 0))
}

/// Copy only the geometry prefix. Extended properties have a separate version guard.
/// # Safety
/// `data` must point to at least 0x62 readable bytes of an aligned, live native
/// attack record. No native call may occur between obtaining it and this copy.
pub unsafe fn copy_attack_geometry_prefix(data: *const AttackGeometry) -> AttackGeometry {
    let mut copied: AttackGeometry = std::mem::zeroed();
    // smash-rs src/app/modules/attack.rs and src/app/consts/collision.rs.
    // Skip native padding at 0x56. Keep the consumer-facing mask widened to u16.
    let src = data.cast::<u8>();
    let dst = (&mut copied as *mut AttackGeometry).cast::<u8>();
    std::ptr::copy_nonoverlapping(src, dst, 0x56);
    std::ptr::copy_nonoverlapping(src.add(0x58), dst.add(0x58), 10);
    copied.shape = u32::MAX;
    copied.target_lr = u16::from(src.add(0x53).read());
    copied.situation = u16::from(src.add(0x52).read());
    copied
}

/// Expected native byte offset of the hitbox size field.
const ATTACK_GEOMETRY_SIZE_FIELD_OFFSET_BYTES: usize = 0x24;
/// Expected native byte offset of the joint hash field.
const ATTACK_GEOMETRY_NODE_FIELD_OFFSET_BYTES: usize = 0x48;
/// Expected native byte offset of the situation mask field.
const ATTACK_GEOMETRY_SITUATION_FIELD_OFFSET_BYTES: usize = 0x52;
/// Expected size of the native two-float vector.
const VECTOR2_SIZE_BYTES: usize = 8;
/// Expected size of the native three-float vector.
const VECTOR3_SIZE_BYTES: usize = 12;
/// Expected byte size of the copied native attack-geometry prefix.
const ATTACK_GEOMETRY_SIZE_BYTES: usize = 0x68;
// Compile-time assertions validate Rust's declared layout against the pinned ABI.
const _: () = {
    assert!(std::mem::offset_of!(AttackGeometry, size) == ATTACK_GEOMETRY_SIZE_FIELD_OFFSET_BYTES);
    assert!(std::mem::offset_of!(AttackGeometry, node) == ATTACK_GEOMETRY_NODE_FIELD_OFFSET_BYTES);
    assert!(
        std::mem::offset_of!(AttackGeometry, situation)
            == ATTACK_GEOMETRY_SITUATION_FIELD_OFFSET_BYTES
    );
    assert!(std::mem::offset_of!(AttackGeometry, target_category) == 0x50);
    assert!(std::mem::offset_of!(AttackGeometry, target_part) == 0x54);
    assert!(std::mem::offset_of!(AttackGeometry, target_lr) == 0x56);
    assert!(std::mem::offset_of!(AttackGeometry, attribute) == 0x58);
    assert!(std::mem::offset_of!(AttackGeometry, sound_level) == 0x60);
    assert!(std::mem::offset_of!(AttackGeometry, sound_attribute) == 0x61);
};
extern "C" {
    #[link_name = "\u{1}_ZN3app10sv_animcmd6ATTACKEP9lua_State"]
    /// Invokes the game's native ATTACK script command.
    pub fn attack_command(lua_state: u64);
    #[link_name = "\u{1}_ZN3app9sv_system29battle_object_module_accessorEP9lua_State"]
    /// Resolves the battle-object accessor associated with a Lua state.
    pub fn lua_object(lua_state: u64) -> *mut Object;
    #[link_name = "\u{1}_ZN3app8lua_bind30AttackModule__attack_data_implEPNS_26BattleObjectModuleAccessorEib"]
    /// Returns a pointer to one native attack-geometry record.
    pub fn attack_geometry(
        module_accessor: *mut Object,
        attack_slot: i32,
        use_secondary_slot: bool,
    ) -> *const AttackGeometry;
    #[link_name = "\u{1}_ZN3app8lua_bind51ModelModule__joint_global_position_with_offset_implEPNS_26BattleObjectModuleAccessorEN3phx6Hash40ERKNS3_8Vector3fERS5_b"]
    /// Transforms a local joint-relative offset into world coordinates.
    pub fn joint_position(
        module_accessor: *mut Object,
        joint_hash: u64,
        local_offset: *const Vector3,
        world_position: *mut Vector3,
        apply_transform: bool,
    );
    #[link_name = "\u{1}_ZN3app8lua_bind25PostureModule__pos_z_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the object's native depth coordinate.
    pub fn pos_z(module_accessor: *mut Object) -> f32;
}
const _: () = {
    assert!(std::mem::size_of::<Vector2>() == VECTOR2_SIZE_BYTES);
    assert!(std::mem::size_of::<Vector3>() == VECTOR3_SIZE_BYTES);
    assert!(std::mem::size_of::<AttackGeometry>() == ATTACK_GEOMETRY_SIZE_BYTES);
};
// Calling these functions is unsafe: the caller must establish that the game
// object is live and that the executable matches the assumed native interface.
// Reading guide for a declaration below:
// * `pub fn` makes its Rust name callable from live.rs.
// * `*mut Object` is a raw address of a game allocation, not an owned Rust value.
// * The return type describes native data; status IDs are integers, not buttons.
// Declarations do not execute queries: a call such as game::status_kind(object)
// in live.rs does. Changing a type here changes how that call crosses the ABI.
extern "C" {
    // Pinned skyline-smash cpp.rs:6468; lua_const.rs:22167-22177 masks.
    #[link_name = "\u{1}_ZN3app8lua_bind27GroundModule__is_touch_implEPNS_26BattleObjectModuleAccessorEj"]
    pub fn ground_touch(module_accessor: *mut Object, touch_mask: u32) -> bool;
    // Pinned skyline-smash cpp.rs:6378..6465; current world-space contact facts.
    #[link_name = "\u{1}_ZN3app8lua_bind32GroundModule__get_touch_pos_implEPNS_26BattleObjectModuleAccessorEj"]
    pub fn ground_touch_position(object: *mut Object, mask: u32) -> Vector2;
    #[link_name = "\u{1}_ZN3app8lua_bind35GroundModule__get_touch_normal_implEPNS_26BattleObjectModuleAccessorEj"]
    pub fn ground_touch_normal(object: *mut Object, mask: u32) -> Vector2;
    #[link_name = "\u{1}_ZN3app8lua_bind42GroundModule__get_touch_material_type_implEPNS_26BattleObjectModuleAccessorEj"]
    pub fn ground_touch_material(object: *mut Object, mask: u32) -> u64;
    // Pinned skyline-smash cpp.rs:18397; returns a signed HIT_STATUS value.
    #[link_name = "\u{1}_ZN3app8lua_bind25HitModule__get_whole_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn whole_hit_status(module_accessor: *mut Object, index: i32) -> i32;
    // Pinned skyline-smash cpp.rs:17037,20835,20743; scalar read-only ABIs.
    #[link_name = "\u{1}_ZN3app8lua_bind36KineticModule__get_kinetic_type_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn kinetic_type(object: *mut Object) -> i32;
    // Pinned d2ca90d cpp.rs:7814,9948,13447,7126,13507. Raw counts
    // are not geometry, active group identifiers, or valid index bounds.
    #[link_name = "\u{1}_ZN3app8lua_bind28AttackModule__part_size_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_part_size(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind32ShieldModule__get_group_num_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn shield_group_count(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind35ReflectorModule__get_group_num_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn reflector_group_count(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind34AbsorberModule__get_group_num_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn absorber_group_count(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind34SearchModule__active_part_num_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn search_active_part_count(object: *mut Object) -> u64;
    // Current contact mask versus contact latch for the current native status.
    #[link_name = "\u{1}_ZN3app8lua_bind30AttackModule__get_inflict_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_contact_mask(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind37AttackModule__get_inflict_status_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_status_contact_mask(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app14sv_information9slow_rateEv"]
    pub fn slow_rate() -> f32;
    // Pinned skyline-smash cpp.rs:1272,16058; no native pointers retained.
    #[link_name = "\u{1}_ZN3app5stage12get_stage_idEv"]
    pub fn stage_id() -> i32;
    #[cfg(not(test))]
    #[link_name = "\u{1}_ZN3app14sv_information15get_delta_frameEv"]
    pub fn frame_delta() -> f32;
    #[cfg(not(test))]
    #[link_name = "\u{1}_ZN3app14sv_information27get_remaining_time_as_frameEv"]
    pub fn remaining_match_frames() -> u32;
    #[cfg(not(test))]
    #[link_name = "\u{1}_ZN3app8ai_stage10is_gimmickEv"]
    pub fn stage_gimmick() -> bool;
    #[cfg(not(test))]
    #[link_name = "\u{1}_ZN3app8ai_stage8scroll_xEv"]
    pub fn stage_scroll_x() -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind36FighterInformation__stock_count_implEPNS_18FighterInformationE"]
    pub fn stock_count(information: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind34FighterInformation__hit_point_implEPNS_18FighterInformationE"]
    pub fn hit_point(information: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind38FighterInformation__hit_point_max_implEPNS_18FighterInformationEb"]
    pub fn hit_point_max(information: *mut Object, alternate: bool) -> f32;
    #[link_name = "\u{1}_ZN3app15sv_fighter_util19get_world_move_seedEv"]
    pub fn world_move_seed() -> u64;
    // Pinned skyline-smash cpp.rs:15574..15588; top-ranked fighter entry IDs.
    #[link_name = "\u{1}_ZN3app8lua_bind44FighterManager__get_top_rank_player_num_implEPNS_14FighterManagerE"]
    pub fn top_rank_count(manager: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind40FighterManager__get_top_rank_player_implEPNS_14FighterManagerEi"]
    pub fn top_rank_player(manager: *mut Object, ordinal: i32) -> u64;
    // Pinned skyline-smash cpp.rs, app::smashball::is_training_mode.
    #[link_name = "\u{1}_ZN3app9smashball16is_training_modeEv"]
    /// Queries whether the current scene is Training Mode.
    pub fn is_training_mode() -> bool;
    // Capture-link queries, checked against the pinned cpp.rs bindings.
    // LINK_NO_CAPTURE = 0. Resolve IDs anew; never retain the returned accessor.
    #[link_name = "\u{1}_ZN3app8lua_bind24LinkModule__is_link_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Tests whether the object has a native link of the requested kind.
    pub fn is_link(module_accessor: *mut Object, link_kind: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35LinkModule__get_node_object_id_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads the linked object's ID from a native capture link.
    pub fn link_node_object_id(module_accessor: *mut Object, link_kind: i32) -> u64;
    // Identity, state, and timers.
    #[link_name = "\u{1}_ZN3app8lua_bind36ControlModule__get_clatter_time_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads the native clatter timer for a specified clatter kind.
    pub fn clatter_time(module_accessor: *mut Object, clatter_kind: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__check_button_on_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads a game-consumed button using the pinned ControlModule button ID.
    pub fn check_button_on(module_accessor: *mut Object, button: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind31ControlModule__get_stick_x_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the game-consumed main stick, not a physical controller packet.
    pub fn get_stick_x(module_accessor: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind31ControlModule__get_stick_y_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the game-consumed main stick, not a physical controller packet.
    pub fn get_stick_y(module_accessor: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind30StatusModule__status_kind_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the object's current native status ID.
    pub fn status_kind(module_accessor: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind33StatusModule__situation_kind_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the object's current native situation ID.
    pub fn situation_kind(module_accessor: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind30StatusModule__is_changing_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn status_changing(module_accessor: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35StatusModule__status_kind_next_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn next_status_kind(module_accessor: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind38StatusModule__prev_situation_kind_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn previous_situation_kind(module_accessor: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind25MotionModule__is_end_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn motion_ended(module_accessor: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind24StopModule__is_stop_implEPNS_26BattleObjectModuleAccessorE"]
    /// Queries whether native stop is active for this object.
    pub fn is_stop(module_accessor: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind24WorkModule__is_flag_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads a native work-module flag by ID.
    pub fn is_flag(module_accessor: *mut Object, flag: i32) -> bool;
    // Same pinned bindings: damage hitstop distinguishes the victim from an
    // attacker's hitlag and from shield/global freeze. Remaining time dedups SDI.
    #[link_name = "\u{1}_ZN3app8lua_bind26StopModule__is_damage_implEPNS_26BattleObjectModuleAccessorE"]
    /// Checks whether this object is in damage stop.
    pub fn is_damage_stop(module_accessor: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind25DamageModule__damage_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads current damage percentage from the specified damage slot.
    pub fn damage_percent(module_accessor: *mut Object, damage_slot: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind40StopModule__get_hit_stop_real_frame_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads remaining native hitstop frames for the object.
    pub fn hitstop_remaining(module_accessor: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app16sv_battle_object4kindEj"]
    /// Resolves a fighter-kind ID from a battle-object ID.
    pub fn fighter_kind(battle_object_id: u32) -> i32;
    // Read-only ledge observations, verified in the same pinned cpp.rs bindings.
    #[link_name = "\u{1}_ZN3app8lua_bind22PostureModule__lr_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the object's native facing-direction scalar.
    pub fn facing(module_accessor: *mut Object) -> f32;
    // Read-only size/floor checks for the narrow Kirby duck allowlist, verified
    // against the same pinned cpp.rs. Down input must not drop through a platform.
    #[link_name = "\u{1}_ZN3app8lua_bind25PostureModule__scale_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the object's native model scale.
    pub fn scale(module_accessor: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind37GroundModule__is_passable_ground_implEPNS_26BattleObjectModuleAccessorE"]
    /// Queries whether the object is on passable ground.
    pub fn passable_ground(module_accessor: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind24TeamModule__team_no_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the object's native team identifier.
    pub fn team(module_accessor: *mut Object) -> u64;
    // Read-only binding verified in skyline-smash d2ca90d/src/cpp.rs.
    #[link_name = "\u{1}_ZN3app8lua_bind30TeamModule__team_owner_id_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn team_owner_id(module_accessor: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind32HitModule__get_total_status_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads one native hit-status value by index.
    pub fn hit_status(module_accessor: *mut Object, hit_status_index: i32) -> u64;
    // Status and motion are different: "ledge roll" is a status, while motion
    // identifies the character's animation and its current fractional frame.
    // Policy uses both so repeated input polls do not imply animation progress.
    // Read animation timing for ledge prediction and invincibility expiry.
    #[link_name = "\u{1}_ZN3app8lua_bind30MotionModule__motion_kind_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the current native motion hash.
    pub fn motion_kind(module_accessor: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind24MotionModule__frame_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the current fractional frame within the native motion.
    pub fn motion_frame(module_accessor: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind23MotionModule__rate_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the native motion playback rate.
    pub fn motion_rate(module_accessor: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind28MotionModule__end_frame_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the native end-frame value for the current motion.
    pub fn motion_end_frame(module_accessor: *mut Object) -> f32;
    // Read-only scalar ABIs verified against skyline-smash d2ca90d9, cpp.rs.
    // Infliction asks whether Kirby registered a hit; is_attack asks whether
    // an opponent currently has an active attack slot. Starting an animation
    // alone proves neither a successful hit nor a safely ended get-up attack.
    // Fresh collision on this update; unlike is_infliction_status, this cannot
    // carry an earlier fair hit forward into a later hitbox interval.
    #[link_name = "\u{1}_ZN3app8lua_bind32AttackModule__is_infliction_implEPNS_26BattleObjectModuleAccessorEj"]
    /// Queries whether the specified collision type occurred now.
    pub fn attack_infliction_now(module_accessor: *mut Object, collision_mask: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind28AttackModule__is_attack_implEPNS_26BattleObjectModuleAccessorEib"]
    /// Checks whether the indexed native attack slot is active.
    pub fn attack_active(module_accessor: *mut Object, attack_slot: i32, alternate: bool) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35StatusModule__prev_status_kind_implEPNS_26BattleObjectModuleAccessorEj"]
    /// Reads a prior status from the indexed native history entry.
    pub fn previous_status(module_accessor: *mut Object, history_index: u32) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind24WorkModule__get_int_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads a signed integer from the object's native work module.
    pub fn work_int(module_accessor: *mut Object, work_id: i32) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind26WorkModule__get_float_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads a floating-point value from the object's native work module.
    pub fn work_float(module_accessor: *mut Object, work_id: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind42WorkModule__is_enable_transition_term_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Queries whether a native transition term is enabled.
    pub fn transition_enabled(module_accessor: *mut Object, transition_term: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35CancelModule__is_enable_cancel_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the native cancel-enabled flag for an object.
    pub fn cancel_enabled(module_accessor: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind36GroundModule__hang_cliff_pos_3f_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the native cliff position in world coordinates.
    pub fn cliff_position(module_accessor: *mut Object) -> Vector3;
    #[link_name = "\u{1}_ZN3app8lua_bind50FighterMotionModuleImpl__get_hit_normal_frame_implEPNS_26BattleObjectModuleAccessorEN3phx6Hash40Eb"]
    /// Reads native normal-hit timing for a specified motion.
    pub fn normal_hit_frame(module_accessor: *mut Object, motion_hash: u64, alternate: bool) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind46FighterMotionModuleImpl__get_cancel_frame_implEPNS_26BattleObjectModuleAccessorEN3phx6Hash40Eb"]
    /// Reads the native cancel-frame value for a specified motion.
    pub fn cancel_frame(module_accessor: *mut Object, motion_hash: u64, alternate: bool) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind32WorkModule__get_param_float_implEPNS_26BattleObjectModuleAccessorEmm"]
    /// Reads a native floating-point parameter by table and key.
    pub fn param_float(module_accessor: *mut Object, parameter_table_hash: u64, parameter_hash: u64) -> f32;
    // WorkModule keys and transition-term IDs are version-specific constants
    // supplied by callers. They are not config values or offsets to invent.
    // Motion/position queries feed prediction; the mod never writes velocity.
    #[link_name = "\u{1}_ZN3app8lua_bind35KineticModule__get_sum_speed_x_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads horizontal speed for the selected kinetic reserve.
    pub fn speed_x(module_accessor: *mut Object, reserve_type: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35KineticModule__get_sum_speed_y_implEPNS_26BattleObjectModuleAccessorEi"]
    /// Reads vertical speed for the selected kinetic reserve.
    pub fn speed_y(module_accessor: *mut Object, reserve_type: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind25PostureModule__pos_x_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the object's native X position.
    pub fn pos_x(module_accessor: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind25PostureModule__pos_y_implEPNS_26BattleObjectModuleAccessorE"]
    /// Reads the object's native Y position.
    pub fn pos_y(module_accessor: *mut Object) -> f32;
    // ray_check receives an origin and a displacement (the ray's travel),
    // rather than two endpoints. Both Vector2 values must stay alive for the call.
    #[link_name = "\u{1}_ZN3app8lua_bind28GroundModule__ray_check_implEPNS_26BattleObjectModuleAccessorERKN3phx8Vector2fES6_b"]
    /// Performs the native ground-ray query underlying [`ray_check`].
    fn native_ray_check(
        module_accessor: *mut Object,
        ray_origin: *const Vector2,
        ray_displacement: *const Vector2,
        check_passable_ground: bool,
    ) -> u64;
    // Re-resolve an accessor from a checked active object ID each update.
    // The resulting pointer is borrowed from the game, not owned by this plugin.
    #[link_name = "\u{1}_ZN3app16sv_battle_object15module_accessorEj"]
    /// Resolves a current module accessor from a battle-object ID.
    pub fn module_accessor(object_id: u32) -> *mut Object;
    #[link_name = "\u{1}_ZN3app16sv_battle_object9is_activeEj"]
    /// Returns whether the specified battle object ID corresponds to an active object.
    /// Checks whether the battle-object ID currently names an active object.
    pub fn is_active(battle_object_id: u32) -> bool;
    // Enumerate current fighters directly. Ledge opponents may not poll the
    // hooked command category while hanging, so callbacks alone are insufficient.
    #[link_name = "\u{1}_ZN3app8lua_bind32FighterManager__entry_count_implEPNS_14FighterManagerE"]
    /// Reads the fighter-entry count from the native manager.
    pub fn entry_count(manager: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind38FighterManager__total_fighter_num_implEPNS_14FighterManagerE"]
    pub fn total_fighter_num(manager: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind33FighterManager__get_entry_id_implEPNS_14FighterManagerEi"]
    /// Resolves a fighter ordinal to its native player-entry ID.
    pub fn entry_id(manager: *mut Object, fighter_ordinal: i32) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind38FighterManager__get_fighter_entry_implEPNS_14FighterManagerENS_14FighterEntryIDE"]
    /// Reads the native fighter-entry pointer value for an entry ID.
    pub fn fighter_entry(manager: *mut Object, entry_id: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind37FighterEntry__current_fighter_id_implEPNS_12FighterEntryE"]
    /// Reads the current fighter object ID from a native entry.
    pub fn current_fighter_id(fighter_entry: *mut Object) -> u64;
    // Manager queries exclude CPU-controlled actors and result-screen activity.
    #[link_name = "\u{1}_ZN3app8lua_bind44FighterManager__get_fighter_information_implEPNS_14FighterManagerENS_14FighterEntryIDE"]
    /// Resolves native fighter-information data for a player entry.
    pub fn fighter_information(manager: *mut Object, entry_id: i32) -> *mut Object;
    // Same pinned public bindings used by the AutoSmash observation schema.
    #[link_name = "\u{1}_ZN3app8lua_bind41FighterInformation__is_operation_cpu_implEPNS_18FighterInformationE"]
    /// Reads the CPU-control flag from native fighter information.
    pub fn is_cpu(fighter_information: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35FighterManager__is_result_mode_implEPNS_14FighterManagerE"]
    /// Queries whether the battle manager is in the results scene.
    pub fn is_result(manager: *mut Object) -> bool;
    // Pinned cpp.rs: FighterManager::is_ready_go, read-only battle phase.
    #[link_name = "\u{1}_ZN3app8lua_bind32FighterManager__is_ready_go_implEPNS_14FighterManagerE"]
    /// Queries the manager's native Ready-Go state.
    pub fn is_ready_go(manager: *mut Object) -> bool;
}

extern "C" {
    #[link_name = "\u{1}_ZN3app7fighter20get_fighter_entry_idEj"]
    /// Resolves a battle-object ID to its owning native entry ID.
    pub(crate) fn game_entry_id(object_id: u32) -> i32;
}


extern "C" {
    #[link_name = "\u{1}_ZN3app8lua_bind40ControlModule__get_command_flag_cat_implEPNS_26BattleObjectModuleAccessorEi"]
    pub(crate) fn game_command_flags(object: *mut Object, category: i32) -> i32;
}

// Read-only declarations matched to skyline-smash d2ca90d cpp.rs.
#[repr(C)]
pub struct Vector4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

extern "C" {
    #[link_name = "\u{1}_ZN3app8lua_bind30ControlModule__get_button_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn input_buttons(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__get_button_prev_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn input_previous_buttons(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind31ControlModule__get_trigger_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn input_triggers(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind31ControlModule__get_release_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn input_releases(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind32ControlModule__get_pad_flag_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn input_pad_flags(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind36ControlModule__get_stick_prev_x_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn previous_stick_x(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind36ControlModule__get_stick_prev_y_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn previous_stick_y(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__get_sub_stick_x_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn sub_stick_x(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__get_sub_stick_y_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn sub_stick_y(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind40ControlModule__get_sub_stick_prev_x_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn previous_sub_stick_x(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind40ControlModule__get_sub_stick_prev_y_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn previous_sub_stick_y(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind31ControlModule__get_flick_x_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn flick_x(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind31ControlModule__get_flick_y_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn flick_y(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind46ControlModule__get_command_life_count_max_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn command_life_max(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind39ControlModule__get_attack_air_kind_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn aerial_attack_kind(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind40ControlModule__is_enable_flick_jump_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn flick_jump_enabled(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind46DamageModule__is_no_reaction_mode_perfect_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn perfect_no_reaction(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind33DamageModule__is_damage_lock_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn damage_locked(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind30DamageModule__is_paralyze_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn paralyzed(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind34DamageModule__is_critical_hit_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn received_critical_hit(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind37AttackModule__is_critical_attack_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn critical_attack(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind34AttackModule__is_attack_occur_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_occurred(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind28AttackModule__power_mul_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_power_multiplier(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind31AttackModule__reaction_mul_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_reaction_multiplier(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind37AttackModule__indirect_object_id_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn indirect_object_id(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind29MotionModule__prev_frame_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn previous_motion_frame(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind28MotionModule__is_looped_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn motion_looped(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app11FighterUtil10is_hp_modeERNS_26BattleObjectModuleAccessorE"]
    pub fn stamina_mode(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind40GroundModule__get_touch_moment_flag_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn touch_moment_flags(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind38GroundModule__get_cliff_id_uint32_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn cliff_id(object: *mut Object) -> u32;
    #[link_name = "\u{1}_ZN3app8lua_bind36GroundModule__get_down_friction_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn floor_friction(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind37GroundModule__is_floor_vanishing_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn floor_vanishing(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind36KineticModule__is_enable_energy_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn energy_enabled(object: *mut Object, index: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind37KineticModule__is_suspend_energy_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn energy_suspended(object: *mut Object, index: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind38ItemModule__get_attach_item_count_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attached_item_count(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind28ArticleModule__is_exist_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn article_exists(object: *mut Object, index: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind34ArticleModule__get_active_num_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn article_active_count(object: *mut Object, index: i32) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind31ArticleModule__get_article_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn article_first(object: *mut Object, index: i32) -> *mut Object;
    #[link_name = "\u{1}_ZN3app8lua_bind34Article__get_battle_object_id_implEPNS_7ArticleE"]
    pub fn article_object_id(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind38FighterInformation__fighter_color_implEPNS_18FighterInformationE"]
    pub fn fighter_color(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind45FighterInformation__is_last_dead_suicide_implEPNS_18FighterInformationE"]
    pub fn last_death_suicide(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind38FighterInformation__is_on_rebirth_implEPNS_18FighterInformationE"]
    pub fn on_rebirth(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind37FighterInformation__is_reflector_implEPNS_18FighterInformationE"]
    pub fn equipped_reflector(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind38FighterInformation__is_backshield_implEPNS_18FighterInformationE"]
    pub fn equipped_backshield(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind32FighterInformation__gravity_implEPNS_18FighterInformationE"]
    pub fn fighter_gravity(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind29FighterManager__is_final_implEPNS_14FighterManagerE"]
    pub fn final_active(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind45FighterManager__get_final_actor_entry_id_implEPNS_14FighterManagerE"]
    pub fn final_actor_entry(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind48FighterManager__is_discretion_final_enabled_implEPNS_14FighterManagerE"]
    pub fn discretion_final_enabled(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app16sv_battle_object15log_attack_kindEj"]
    pub fn logged_attack_kind(id: u32) -> u64;
    #[link_name = "\u{1}_ZN3app17sv_camera_manager10dead_rangeEP9lua_State"]
    pub fn camera_dead_range(lua_state: u64) -> Vector4;
    #[link_name = "\u{1}_ZN3app8lua_bind32ShieldModule__get_part_size_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_parts(object: *mut Object, index: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind28ShieldModule__is_shield_implEPNS_26BattleObjectModuleAccessorEii"]
    pub fn shield_active(object: *mut Object, index: i32, slot: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35ReflectorModule__get_part_size_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn reflector_parts(object: *mut Object, index: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind31ReflectorModule__is_shield_implEPNS_26BattleObjectModuleAccessorEii"]
    pub fn reflector_active(object: *mut Object, index: i32, slot: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind34AbsorberModule__get_part_size_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn absorber_parts(object: *mut Object, index: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind30AbsorberModule__is_shield_implEPNS_26BattleObjectModuleAccessorEii"]
    pub fn absorber_active(object: *mut Object, index: i32, slot: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind33AttackModule__is_invalid_xlu_implEPNS_26BattleObjectModuleAccessorEib"]
    pub fn attack_invalid_xlu(object: *mut Object, index: i32, slot: bool) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind40AttackModule__is_invalid_invincible_implEPNS_26BattleObjectModuleAccessorEib"]
    pub fn attack_invalid_invincible(object: *mut Object, index: i32, slot: bool) -> bool;
}

// Recorder-only module getters from skyline-smash d2ca90d cpp.rs.
extern "C" {
    #[link_name = "\u{1}_ZN3app8lua_bind23StopModule__is_hit_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn hit_stop_active(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind32StopModule__is_special_stop_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn special_stop(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind24StopModule__is_item_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn item_stop(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind25StopModule__is_other_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn other_stop(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind24SlowModule__is_slow_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn fighter_slow(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind21SlowModule__rate_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn fighter_slow_rate(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind24SlowModule__is_skip_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn fighter_slow_skip(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind29SlowModule__is_prev_skip_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn fighter_previous_slow_skip(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind39StatusModule__is_situation_changed_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn situation_changed(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind30MotionModule__is_changing_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn motion_changing(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind27MotionModule__is_blend_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn motion_blend(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind31MotionModule__is_loop_flag_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn motion_loop_flag(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind26MotionModule__is_flip_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn motion_flip(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind23ComboModule__count_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn combo_count(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind39ComboModule__is_enable_combo_input_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn combo_input_enabled(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind26CatchModule__is_catch_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn catch_active(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind29AttackModule__is_hit_abs_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn absolute_hit(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35AttackModule__power_mul_status_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn status_power_multiplier(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35AttackModule__power_add_status_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn status_power_addition(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind42AttackModule__get_damage_reaction_mul_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn damage_reaction_multiplier(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind45AttackModule__get_attack_power_mul_scale_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_scale_multiplier(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind33GroundModule__get_touch_flag_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn touch_flags(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind30GroundModule__get_correct_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn ground_correction(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind36GroundModule__is_passable_check_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn passable_check(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind28GroundModule__is_attach_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn ground_attached(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind34GroundModule__is_attach_cliff_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn cliff_attached(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind40ControlModule__get_stick_x_no_clamp_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn unclamped_stick_x(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind40ControlModule__get_stick_y_no_clamp_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn unclamped_stick_y(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind42ControlModule__get_attack_air_stick_x_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn aerial_stick_x(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind42ControlModule__get_attack_air_stick_y_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn aerial_stick_y(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__get_flick_x_dir_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn flick_direction_x(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__get_flick_y_dir_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn flick_direction_y(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__get_flick_sub_x_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn sub_flick_x(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__get_flick_sub_y_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn sub_flick_y(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind39ControlModule__is_jump_mini_button_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn mini_jump_button(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind36ControlModule__is_input_clatter_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn clatter_input(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35ControlModule__is_clatter_stop_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn clatter_stop(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind27DamageModule__reaction_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn damage_reaction(object: *mut Object, slot: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind31PostureModule__prev_pos_2d_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn previous_position(object: *mut Object) -> Vector2;
    #[link_name = "\u{1}_ZN3app8lua_bind29ItemModule__is_have_item_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn holding_item(object: *mut Object, slot: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind33ItemModule__get_have_item_id_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn held_item_id(object: *mut Object, slot: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind35ItemModule__get_have_item_kind_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn held_item_kind(object: *mut Object, slot: i32) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind36ItemModule__get_have_item_trait_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn held_item_trait(object: *mut Object, slot: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind35ItemModule__get_have_item_size_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn held_item_size(object: *mut Object, slot: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind40ItemModule__get_have_item_hold_kind_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn held_item_hold_kind(object: *mut Object, slot: i32) -> u64;
    // smash-rs src/app/sv_information.rs, no Lua state required.
    #[cfg(not(test))]
    #[link_name = "\u{1}_ZN3app14sv_information21is_enabled_time_limitEv"]
    pub fn time_limit_enabled() -> bool;
    #[cfg(not(test))]
    #[link_name = "\u{1}_ZN3app14sv_information13is_flat_stageEv"]
    pub fn flat_stage() -> bool;
    #[cfg(not(test))]
    #[link_name = "\u{1}_ZN3app14sv_information22is_stage_can_dead_backEv"]
    pub fn stage_can_dead_back() -> bool;
    #[cfg(not(test))]
    #[link_name = "\u{1}_ZN3app14sv_information23is_stage_can_dead_frontEv"]
    pub fn stage_can_dead_front() -> bool;
}

// Read-only collision and projectile getters from skyline-smash d2ca90d.
extern "C" {
    #[link_name = "\u{1}_ZN3app8lua_bind30ReflectModule__is_reflect_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn reflected(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind25ReflectModule__count_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn reflection_count(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind32ReflectModule__is_count_max_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn reflection_max(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind29ReflectModule__object_id_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn reflection_object_id(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind27ReflectModule__team_no_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn reflection_team(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind28TeamModule__hit_team_no_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn hit_team(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind31TeamModule__team_second_no_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn secondary_team(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind35TeamModule__hit_team_second_no_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn secondary_hit_team(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind35KineticModule__get_sum_speed3f_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn sum_speed_vector(object: *mut Object, reserve: i32) -> Vector3;
    #[link_name = "\u{1}_ZN3app8lua_bind29SearchModule__is_inflict_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn search_inflict(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind38SearchModule__invalid_attack_mask_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn search_invalid_attack_mask(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind28SearchModule__situation_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn search_situation(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind33GroundModule__get_shape_kind_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn ground_shape_kind(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind36GroundModule__get_circle_radius_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn ground_circle_radius(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind31GroundModule__get_offset_x_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn ground_offset_x(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind31GroundModule__get_offset_y_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn ground_offset_y(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind30GroundModule__get_rhombus_implEPNS_26BattleObjectModuleAccessorEb"]
    pub fn ground_rhombus(object: *mut Object, alternate: bool) -> *const Vector4;
    #[link_name = "\u{1}_ZN3app8lua_bind26ShieldModule__is_turn_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_is_turn(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind27ShieldModule__is_front_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_is_front(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind25ShieldModule__is_hop_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_is_hop(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind28ShieldModule__is_no_hop_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_is_no_hop(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind31ShieldModule__is_no_m_ball_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_is_no_m_ball(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35ShieldModule__get_attack_limit_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_get_attack_limit(object: *mut Object, group: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind33ShieldModule__get_attack_mul_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_get_attack_mul(object: *mut Object, group: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind31ShieldModule__get_life_mul_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_get_life_mul(object: *mut Object, group: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind32ShieldModule__get_speed_mul_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn shield_get_speed_mul(object: *mut Object, group: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind29ReflectorModule__is_turn_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn reflector_is_turn(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind30ReflectorModule__is_front_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn reflector_is_front(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind28ReflectorModule__is_hop_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn reflector_is_hop(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind31ReflectorModule__is_no_hop_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn reflector_is_no_hop(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind34ReflectorModule__is_no_m_ball_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn reflector_is_no_m_ball(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind38ReflectorModule__get_attack_limit_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn reflector_get_attack_limit(object: *mut Object, group: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind28AbsorberModule__is_turn_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn absorber_is_turn(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind29AbsorberModule__is_front_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn absorber_is_front(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind27AbsorberModule__is_hop_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn absorber_is_hop(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind30AbsorberModule__is_no_hop_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn absorber_is_no_hop(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind33AbsorberModule__is_no_m_ball_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn absorber_is_no_m_ball(object: *mut Object, group: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind37AbsorberModule__get_attack_limit_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn absorber_get_attack_limit(object: *mut Object, group: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind23AttackModule__size_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn attack_slot_size(object: *mut Object, slot: i32) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind24AttackModule__group_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn attack_slot_group(object: *mut Object, slot: i32) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind34AttackModule__reaction_effect_implEPNS_26BattleObjectModuleAccessorEib"]
    pub fn attack_reaction_effect(object: *mut Object, slot: i32, alternate: bool) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind31AttackModule__reaction_fix_implEPNS_26BattleObjectModuleAccessorEib"]
    pub fn attack_reaction_fix(object: *mut Object, slot: i32, alternate: bool) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind31AttackModule__reaction_add_implEPNS_26BattleObjectModuleAccessorEib"]
    pub fn attack_reaction_add(object: *mut Object, slot: i32, alternate: bool) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind35AttackModule__shield_stiff_mul_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_shield_stiff_mul(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind32AttackModule__power_mul_2nd_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_power_mul_2nd(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind32AttackModule__power_mul_3rd_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_power_mul_3rd(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind32AttackModule__power_mul_4th_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_power_mul_4th(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind32AttackModule__power_mul_5th_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_power_mul_5th(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35AttackModule__reaction_mul_2nd_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_reaction_mul_2nd(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35AttackModule__reaction_mul_3rd_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_reaction_mul_3rd(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind35AttackModule__reaction_mul_4th_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_reaction_mul_4th(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind31AttackModule__get_power_up_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_get_power_up(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind36AttackModule__get_power_up_attr_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_get_power_up_attr(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind47AttackModule__get_attack_power_mul_pattern_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_get_attack_power_mul_pattern(object: *mut Object) -> f32;
    #[link_name = "\u{1}_ZN3app8lua_bind39AttackModule__is_power_up_reaction_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_is_power_up_reaction(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind36AttackModule__is_constraint_pos_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_is_constraint_pos(object: *mut Object) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind35AttackModule__indirect_team_no_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn attack_indirect_team_no(object: *mut Object) -> u64;
}

// Read-only collision and projectile getters from skyline-smash d2ca90d.
extern "C" {
    #[link_name = "\u{1}_ZN3app8lua_bind30ShieldModule__get_team_no_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn shield_team(object: *mut Object) -> i32;
    #[link_name = "\u{1}_ZN3app8lua_bind33ReflectorModule__get_team_no_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn reflector_team(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind32AbsorberModule__get_team_no_implEPNS_26BattleObjectModuleAccessorE"]
    pub fn absorber_team(object: *mut Object) -> u64;
    #[link_name = "\u{1}_ZN3app8lua_bind28SearchModule__is_search_implEPNS_26BattleObjectModuleAccessorEi"]
    pub fn search_active(object: *mut Object, part: i32) -> bool;
    #[link_name = "\u{1}_ZN3app8lua_bind39AttackModule__is_infliction_status_implEPNS_26BattleObjectModuleAccessorEj"]
    pub fn contact_latched(object: *mut Object, mask: i32) -> bool;
}

#[cfg(test)]
mod geometry_copy_tests {
    use super::*;

    #[test]
    fn raw_mask_variant_does_not_imply_fighter_target() {
        let mut copied: AttackGeometry = unsafe { std::mem::zeroed() };
        copied.target_category = 0x3f;
        copied.situation = 3;
        copied.target_part = 0xff1f;
        copied.properties_known = 1;
        copied.reflectable = 1;
        assert!(copied.recording_mask_variant());
        assert!(!copied.valid_masks());
        assert_eq!(attack_capabilities(&copied), None);
        copied.shape = u32::MAX;
    copied.target_lr = 2;
        assert!(!copied.recording_mask_variant());
        copied.shape = u32::MAX;
    copied.target_lr = 0;
        copied.target_part = 0xffff;
        assert!(!copied.recording_mask_variant());
        copied.target_part = 0x1f;
        assert_eq!(attack_capabilities(&copied), Some((true, false)));
    }

    #[test]
    fn copies_only_the_pinned_fields_without_inventing_capabilities() {
        #[repr(C, align(8))]
        struct Prefix([u8; 0x62]);
        let mut prefix = Prefix([0xa5; 0x62]);
        prefix.0[0..4].copy_from_slice(&1.25_f32.to_ne_bytes());
        prefix.0[0x24..0x28].copy_from_slice(&3.5_f32.to_ne_bytes());
        prefix.0[0x48..0x50].copy_from_slice(&0x123456789a_u64.to_ne_bytes());
        prefix.0[0x50..0x56].copy_from_slice(&[0x3f, 0, 3, 1, 0x1d, 0]);
        let copied = unsafe { copy_attack_geometry_prefix((&prefix as *const Prefix).cast()) };
        assert_eq!(copied.x, 1.25);
        assert_eq!(copied.size, 3.5);
        assert_eq!(copied.node, 0x123456789a);
        assert_eq!(copied.target_category, 0x3f);
        assert_eq!(copied.situation, 3);
        assert_eq!(copied.target_lr, 1);
        assert_eq!(copied.target_part, 0x1d);
        assert_eq!(copied.attribute, 0xa5a5a5a5a5a5a5a5);
        assert_eq!(copied.sound_attribute, 0xa5);
        assert_eq!(attack_capabilities(&copied), None);
    }
}
