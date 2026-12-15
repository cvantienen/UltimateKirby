use kirby_assist_core::manual_controls::{auto_walk_input, auto_walk_stick};

#[test]
fn unified_walk_caps_horizontal_movement_without_amplifying_small_inputs() {
    for direction in [-1., 1.] {
        for percent in [0., 35., 100.] {
            assert_eq!(auto_walk_stick([direction, 0.5], percent), [direction * percent / 100., 0.5]);
        }
        assert_eq!(auto_walk_stick([direction * 0.12, -1.], 35.), [direction * 0.12, -1.]);
    }
}

#[test]
fn walk_cap_yields_to_attack_special_grab_and_cstick() {
    use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_B, MAPPER_R};
    for buttons in [MAPPER_A, MAPPER_B, MAPPER_R] {
        assert_eq!(auto_walk_input([1., 0.], [0.; 2], buttons, MAPPER_R, 35.), None);
    }
    assert_eq!(auto_walk_input([1., 0.], [1., 0.], 0, MAPPER_R, 35.), None);
}
