mod tests {
    use super::*;

    #[test]
    fn measured_body_contact_depends_on_dimensions_and_relative_motion() {
        let attack = hit([20., 8., 0.], [20., 8., 0.], [0.; 2]);
        let contact = |vx, width, time| {
            body_contact(attack, [0.; 3], [vx, 0.], [width, 16., 5.], time, [None; 2])
        };
        assert_eq!(contact(2., 5., 7.), Some(7.));
        assert_eq!(contact(2., 5., 6.), None);
        assert_eq!(contact(0., 5., 7.), None);
        assert_eq!(contact(-2., 5., 7.), None);
        assert_eq!(contact(0., 19., 0.), Some(0.));
        for invalid in [0., -1., f32::NAN, f32::INFINITY] {
            assert_eq!(contact(2., invalid, 7.), None);
        }
    }

    #[test]
    fn falling_contact_needs_valid_kinetics_time_and_depth() {
        let attack = hit([0., 8., 0.], [0., 8., 0.], [0.; 2]);
        let air = AirPhysics::new(1., 5.);
        let contact = |vx, z, time, physics| {
            body_contact(attack, [0., 20., z], [vx, 0.], [5., 16., 5.], time, [physics, None])
        };
        assert_eq!(contact(0., 0., 7., None), None);
        assert!((4.6..4.8).contains(&contact(0., 0., 7., air).unwrap()));
        assert_eq!(contact(0., 0., 4., air), None);
        assert_eq!(contact(0., 20., 7., air), None);
        assert_eq!(contact(3., 0., 7., air), None);
        let invalid = AirPhysics { gravity: f32::NAN, terminal_speed: 2. };
        assert_eq!(contact(0., 0., 7., Some(invalid)), None);
    }

    #[test]
    fn fast_fall_crossing_between_polls_uses_the_observed_speed() {
        let attack = Hitbox { radius: 0.1, ..hit([0.; 3], [0.; 3], [0.; 2]) };
        let time = body_contact(attack, [0., 3., 0.], [0., -8.], [5., 0.1, 5.], 1.,
            [AirPhysics::new(0.1, 2.), None]).unwrap();
        assert!((time - 2.9 / 8.).abs() < 0.001);
    }

    fn hit(start: [f32; 3], end: [f32; 3], velocity: [f32; 2]) -> Hitbox {
        Hitbox {
            start,
            end,
            radius: 1.,
            velocity,
        }
    }

    #[test]
    fn shield_sweep_rejects_corners_and_uses_relative_motion_and_depth() {
        let bubble = GuardBubble { center: [0., 4., 0.], radius: 4. };
        let shot = |point, speed| hit(point, point, [speed, 0.]);
        let contact = |attack| bubble.contact(attack, [1., 0.], 4., [None; 2]);
        assert_eq!(contact(shot([4., 8., 0.], 1.)), None);
        assert_eq!(contact(shot([4., 7., 0.], 1.)), Some(0.));
        assert_eq!(contact(shot([9., 4., 0.], -1.)), Some(2.));
        assert_eq!(contact(shot([9., 4., 6.], -1.)), None);
        assert_eq!(contact(hit([9., -4., 0.], [9., 10., 0.], [-1., 0.])), Some(2.));
    }

    #[test]
    fn diagonal_bounds_are_not_capsule_contact() {
        let diagonal = hit([-10., -5., 0.], [5., 10., 0.], [0.; 2]);
        assert_eq!(
            swept_capsule_aabb(diagonal, [-1.; 3], [1.; 3], [0.; 2], 10.),
            None
        );
        let crossing = hit([-10., -10., 0.], [10., 10., 0.], [0.; 2]);
        assert_eq!(
            swept_capsule_aabb(crossing, [-1.; 3], [1.; 3], [0.; 2], 0.),
            Some(0.)
        );
    }

    #[test]
    fn earliest_contact_uses_relative_motion_and_rounded_corners() {
        let sphere = hit([5., 2., 0.], [5., 2., 0.], [-1., 0.]);
        let t = swept_capsule_aabb(sphere, [-1.; 3], [1.; 3], [0.; 2], 8.).unwrap();
        assert!((t - 4.).abs() < 0.0001, "{t}");
        let sphere = hit([10., 0., 0.], [10., 0., 0.], [-2., 0.]);
        let t = swept_capsule_aabb(sphere, [-1.; 3], [1.; 3], [2., 0.], 3.).unwrap();
        assert!((t - 2.).abs() < 0.0001, "{t}");
        assert_eq!(
            swept_capsule_aabb(sphere, [-1.; 3], [1.; 3], [2., 0.], 1.),
            None
        );
    }

    #[test]
    fn fast_crossing_and_single_instant_tangency_are_not_skipped() {
        let sphere = hit([-1000., 0., 0.], [-1000., 0., 0.], [10000., 0.]);
        let t = swept_capsule_aabb(sphere, [-1.; 3], [1.; 3], [0.; 2], 1.).unwrap();
        assert!((t - 0.0998).abs() < 0.000001, "{t}");
        let tangent = hit([-5., 1., 0.], [-5., 1., 0.], [2., 0.]);
        let t = swept_capsule_aabb(tangent, [0.; 3], [0.; 3], [0.; 2], 5.).unwrap();
        assert!((t - 2.5).abs() < 0.0001, "{t}");
    }

    #[test]
    fn moving_diagonal_uses_segment_interior_and_depth() {
        let diagonal = hit([-10., 5., 0.], [5., 20., 0.], [0., -1.]);
        let t = swept_capsule_aabb(diagonal, [-1.; 3], [1.; 3], [0.; 2], 20.).unwrap();
        let expected = 13. - 2.0_f32.sqrt();
        assert!((t - expected).abs() < 0.0001, "{t}");
        assert_eq!(
            swept_capsule_aabb(diagonal, [-1.; 3], [1.; 3], [0.; 2], 10.),
            None
        );
        let off_plane = Hitbox {
            start: [-10., 5., 3.],
            end: [5., 20., 3.],
            ..diagonal
        };
        assert_eq!(
            swept_capsule_aabb(off_plane, [-1.; 3], [1.; 3], [0.; 2], 20.),
            None
        );
    }

    #[test]
    fn contact_time_precision_covers_gameplay_horizons_and_tangencies() {
        for time in [0.01_f32, 1., 7.12345, 39.9, 119.9] {
            for speed in [0.01_f32, 1., 10000.] {
                let x = 2. + speed * time;
                let expected = (x - 2.) / speed;
                let sphere = hit([x, 0., 0.], [x, 0., 0.], [-speed, 0.]);
                let contact = swept_capsule_aabb(sphere, [-1.; 3], [1.; 3], [0.; 2], 120.).unwrap();
                assert!(
                    (contact - expected).abs() <= 0.00003,
                    "time={time} speed={speed}: {contact} vs {expected}"
                );
            }
        }
        // A tiny radius makes missing an isolated tangent easier than
        // missing an ordinary crossing; its center reaches the point at t=40.
        let tangent = Hitbox {
            radius: 0.001,
            ..hit([-40., 0.001, 0.], [-40., 0.001, 0.], [1., 0.])
        };
        let contact = swept_capsule_aabb(tangent, [0.; 3], [0.; 3], [0.; 2], 120.).unwrap();
        assert!((contact - 40.).abs() <= 0.00003, "{contact}");
    }

    #[test]
    fn estimated_body_dimensions_change_admission_and_contact_time() {
        let overhead = hit([0., 12., 0.], [0., 12., 0.], [0.; 2]);
        let small = ([-2., 0., -2.], [2., 6., 2.]);
        let large = ([-6., 0., -6.], [6., 18., 6.]);
        assert_eq!(
            swept_capsule_aabb(overhead, small.0, small.1, [0.; 2], 10.),
            None
        );
        assert_eq!(
            swept_capsule_aabb(overhead, large.0, large.1, [0.; 2], 10.),
            Some(0.)
        );
        let incoming = hit([20., 3., 0.], [20., 3., 0.], [-2., 0.]);
        let small_contact = swept_capsule_aabb(incoming, small.0, small.1, [0.; 2], 10.).unwrap();
        let large_contact = swept_capsule_aabb(incoming, large.0, large.1, [0.; 2], 10.).unwrap();
        assert!((small_contact - 8.5).abs() < 0.00003);
        assert!((large_contact - 6.5).abs() < 0.00003);
    }

    #[test]
    fn malformed_geometry_is_unavailable() {
        let valid = hit([0.; 3], [0.; 3], [0.; 2]);
        for horizon in [f32::NAN, f32::INFINITY, -1.] {
            assert_eq!(
                swept_capsule_aabb(valid, [-1.; 3], [1.; 3], [0.; 2], horizon),
                None
            );
        }
        for radius in [0., -1., f32::NAN, f32::INFINITY] {
            assert_eq!(
                swept_capsule_aabb(Hitbox { radius, ..valid }, [-1.; 3], [1.; 3], [0.; 2], 1.),
                None
            );
        }
        assert_eq!(
            swept_capsule_aabb(valid, [2.; 3], [1.; 3], [0.; 2], 1.),
            None
        );
        assert_eq!(
            swept_capsule_aabb(valid, [-1.; 3], [1.; 3], [f32::NAN, 0.], 1.),
            None
        );
        assert_eq!(
            swept_capsule_aabb(
                Hitbox {
                    end: [f32::INFINITY; 3],
                    ..valid
                },
                [-1.; 3],
                [1.; 3],
                [0.; 2],
                1.
            ),
            None
        );
    }
}
