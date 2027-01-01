use crate::support;

use kirby_assist_core::shared::observations::battle_objects::{FightersInGame, append_fighter, insert_nearest};
use kirby_assist_core::shared::observations::gameplay::{GameplayContext, Opponent};
use kirby_assist_core::assistance::ledge_trap::InputTimeline;
use kirby_assist_core::shared::native_input::MAPPER_B;
use kirby_assist_core::fighters::native_states;
use kirby_assist_core::shared::observations::observation::RosterSnapshot;
use kirby_assist_core::assistance::reaction_rules::{
    AutomaticObservationScope, automatic_target_available,
};
use kirby_assist_core::config::settings::AssistSettings;
fn ctx(status: i32, frame: f32) -> GameplayContext {
    GameplayContext {
        can_act: true,
        ..support::held_context(frame, status)
    }
}
fn tape() -> InputTimeline {
    InputTimeline::new(
        support::roll_getup(support::UP_B_WITH_DRIFT),
        Opponent {
            id: 2,
            ..Default::default()
        },
    )
}
#[test]
fn shield_break_sleep_bind_bury_freeze_and_special_captures_abort_without_resuming_old_inputs() {
    // The remaining raw values are intentionally unmapped native status IDs;
    // this regression exercises the conservative fallback for unknown states.
    let states = [
        native_states::status::REBOUND_STOP,
        native_states::status::SHIELD_BREAK_FLY,
        native_states::status::SHIELD_BREAK_FALL,
        native_states::status::SHIELD_BREAK_DOWN,
        native_states::status::FURAFURA_STAND,
        native_states::status::FURAFURA,
        native_states::status::FURAFURA_END,
        native_states::status::DAMAGE_SONG_START,
        native_states::status::DAMAGE_SONG_END,
        native_states::status::BIND,
        native_states::status::SLIP,
        native_states::status::SWIM_DIVE,
        0xb3,
        native_states::status::TREAD_DAMAGE,
        native_states::status::CLUNG_GANON,
        native_states::status::CATCHED_GANON,
        native_states::status::CATCHED_AIR_END_GANON,
        0xc4,
        0xc5,
        native_states::status::BURY,
        0xc9,
        0xcb,
        native_states::status::ICE_JUMP,
        0xcd,
        0xd6,
        native_states::status::SWALLOWED,
        0xed,
        0xf0,
        0xf3,
        0xf4,
        native_states::status::CAPTURE_DAMAGE_YOSHI,
        native_states::status::CATCHED_REFLET,
        0x108,
        0x10e,
        0x117,
        0x146,
        native_states::status::SAVING_DAMAGE,
        0x156,
        native_states::status::CATCHED_RIDLEY,
        native_states::status::SWING_GAOGAEN_CATCHED,
        0x183,
        0x18a,
        0x19c,
        native_states::status::DAMAGE_SLEEP_START,
        0x1a8,
        native_states::status::CATCHED_PICKEL_TROLLEY,
        0x1bf,
        0x1ca,
        native_states::status::CAPTURE_TRAIL_KEYHOLE,
        native_states::status::STANDBY,
        native_states::status::ENTRY,
        0x1da,
        native_states::status::FINAL,
    ];
    for status in states {
        for stopped in [false, true] {
            let mut t = tape();
            assert_eq!(
                t.sample(AssistSettings::default(), ctx(0, 0.), None, None, 0.)
                    .requested,
                MAPPER_B
            );
            let out = t.sample(
                AssistSettings::default(),
                GameplayContext {
                    stopped,
                    ..ctx(status, 1.)
                },
                None,
                None,
                0.,
            );
            assert_eq!(out.owned, 0, "status {status:#x}");
            assert_eq!(out.requested, 0, "status {status:#x}");
            assert_eq!(out.stick, None);
            assert!(t.finished());
            assert_eq!(
                t.sample(AssistSettings::default(), ctx(0, 2.), None, None, 0.)
                    .requested,
                0
            );
            let scope = AutomaticObservationScope::new(
                false,
                status,
                kirby_assist_core::fighters::native_states::status::WAIT,
                stopped,
                false,
                false,
                true,
            );
            assert!(!scope.acquire && !scope.follow, "status {status:#x}");
        }
    }
}
#[test]
fn stunned_opponents_remain_punishable_but_capture_and_scene_actors_are_not() {
    use kirby_assist_core::assistance::out_of_shield::automatic_grab_target_status_with_shield as grab;
    for status in [
        kirby_assist_core::fighters::native_states::status::SHIELD_BREAK_FLY,
        kirby_assist_core::fighters::native_states::status::SHIELD_BREAK_FALL,
        kirby_assist_core::fighters::native_states::status::SHIELD_BREAK_DOWN,
        kirby_assist_core::fighters::native_states::status::FURAFURA,
        kirby_assist_core::fighters::native_states::status::DAMAGE_SONG_START,
        kirby_assist_core::fighters::native_states::status::BIND,
        kirby_assist_core::fighters::native_states::status::BURY,
        0xcb,
        kirby_assist_core::fighters::native_states::status::SAVING_DAMAGE,
        0x1a4,
    ] {
        assert!(
            automatic_target_available(status),
            "hittable status {status:#x}"
        );
    }
    assert!(
        grab(0x60, true),
        "dizzy standing opponent remains grabbable"
    );
    for status in [
        kirby_assist_core::fighters::native_states::status::DOWN,
        kirby_assist_core::fighters::native_states::status::DOWN_WAIT,
        kirby_assist_core::fighters::native_states::status::SHIELD_BREAK_DOWN,
        kirby_assist_core::fighters::native_states::status::SLIP,
        kirby_assist_core::fighters::native_states::status::BURY,
        0xc9,
        0xcb,
        kirby_assist_core::fighters::native_states::status::ICE_JUMP,
    ] {
        assert!(!grab(status, true));
    }
    for status in [
        kirby_assist_core::fighters::native_states::status::CAPTURE_WAIT,
        kirby_assist_core::fighters::native_states::status::CLUNG_GANON,
        kirby_assist_core::fighters::native_states::status::CATCHED_GANON,
        0xc4,
        0xc6,
        kirby_assist_core::fighters::native_states::status::SWALLOWED,
        0xed,
        0xf4,
        kirby_assist_core::fighters::native_states::status::CATCHED_REFLET,
        0x10e,
        0x124,
        0x146,
        0x156,
        0x172,
        0x184,
        0x18b,
        0x19c,
        kirby_assist_core::fighters::native_states::status::CATCHED_PICKEL_TROLLEY,
        0x1ca,
        kirby_assist_core::fighters::native_states::status::STANDBY,
        0x1da,
        kirby_assist_core::fighters::native_states::status::FINAL,
    ] {
        assert!(!automatic_target_available(status), "status {status:#x}");
        assert!(!grab(status, true));
    }
    for status in [
        kirby_assist_core::fighters::native_states::status::DOWN_STAND,
        kirby_assist_core::fighters::native_states::status::DOWN_STAND_FB,
        kirby_assist_core::fighters::native_states::status::DOWN_STAND_ATTACK,
        kirby_assist_core::fighters::native_states::status::PASSIVE,
        kirby_assist_core::fighters::native_states::status::PASSIVE_FB,
        kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
    ] {
        assert!(
            !native_states::sequence_interrupted(status),
            "ordinary recovery {status:#x}"
        );
    }
}
// Private IDs overlap. Check each ID against every registered kind, including
// fighters for which that number has no declared role.
#[test]
fn private_status_roles_gate_recovery_interruptions_and_targeting_per_fighter() {
    use kirby_assist_core::assistance::reaction_rules::automatic_fighter_target_available;
    use kirby_assist_core::fighters::{fighter_profiles::FighterProfiles, native_states::status};
    use std::collections::{BTreeMap, BTreeSet};

    let id = |text: &str| i32::from_str_radix(text.trim_start_matches("0x"), 16).unwrap();
    let kinds: BTreeMap<_, _> = include_str!("../../../game_reader_api/schema/fighter_kinds.tsv")
        .lines().skip(1).map(|line| {
            let mut fields = line.split('\t');
            (fields.next().unwrap(), id(fields.next().unwrap()))
        }).collect();
    let mut roles = BTreeMap::new();
    let mut states = BTreeSet::new();
    for row in include_str!("../../../game_reader_api/schema/fighter_states.tsv").lines().skip(1) {
        let mut fields = row.split('\t').skip(1);
        let state = id(fields.next().unwrap());
        let role = fields.next().unwrap();
        if matches!(role, "shared" | "constant") { continue; }
        assert!(matches!(role, "inactive" | "forced" | "recovery"));
        states.insert(state);
        for owner in fields.next().unwrap().split(',') {
            assert!(roles.insert((kinds[owner], state), role).is_none(), "{row}");
        }
    }
    assert!(!states.is_empty());
    for profile in FighterProfiles::default().all_profiles() {
        let kind = profile.fighter_kind;
        assert!(native_states::up_special_status(kind, status::SPECIAL_HI));
        for invalid in [status::FINAL, 0x3ff, i32::MAX] {
            assert!(!native_states::up_special_status(kind, invalid));
        }
        for &state in &states {
            let role = roles.get(&(kind, state)).copied();
            assert_eq!(native_states::up_special_status(kind, state), role == Some("recovery"),
                "{} {state:#x}", profile.name);
            let interrupted = matches!(role, Some("forced" | "inactive"));
            assert_eq!(native_states::fighter_sequence_interrupted(kind, state), interrupted,
                "{} {state:#x}", profile.name);
            assert_eq!(automatic_fighter_target_available(kind, state), role != Some("inactive"),
                "{} {state:#x}", profile.name);
            if interrupted {
                let mut timeline = tape();
                let settings = support::fighter_settings(kind);
                let first = timeline.sample(settings, ctx(0, 0.), None, None, 0.);
                assert_ne!(first.owned, 0);
                let released = timeline.sample(settings, ctx(state, 1.), None, None, 0.);
                assert_eq!(released.owned, 0, "{} {state:#x}", profile.name);
                assert!(timeline.finished());
            }
        }
    }
}

#[test]
fn sixteen_actor_roster_is_deduplicated_and_policy_candidates_stay_bounded_and_nearby() {
    let mut roster: FightersInGame = [None; 16];
    for id in 0..16 {
        append_fighter(&mut roster, id);
        append_fighter(&mut roster, id);
    }
    for id in [0x10000001, 0x40000001, u32::MAX] {
        append_fighter(&mut roster, id);
    }
    assert_eq!(roster, std::array::from_fn(|i| Some(i as u32)));
    let mut targets = [None; 8];
    for id in (0..16u32).rev() {
        insert_nearest(&mut targets, id, |id| id as f32);
    }
    let mut ids = targets.into_iter().flatten().collect::<Vec<_>>();
    ids.sort_unstable();
    assert_eq!(ids, (0..8).collect::<Vec<_>>());
    insert_nearest(&mut targets, 100, |_| f32::NAN);
    assert!(targets.into_iter().flatten().all(|id| id < 8));
    let snapshot = RosterSnapshot::<16>::default();
    let mut reads = 0;
    for _ in 0..100 {
        assert_eq!(
            snapshot.read(|| {
                reads += 1;
                Some(roster)
            }),
            Some(roster)
        );
    }
    assert_eq!(reads, 1);
    roster[1] = Some(77);
    assert_eq!(
        RosterSnapshot::<16>::default().read(|| Some(roster)),
        Some(roster)
    );
}

#[test]
fn both_climbers_status_changes_survive_a_full_sixteen_actor_observation() {
    use kirby_assist_core::shared::observations::observation::{Fact, Field, ObservationSnapshotSized};
    let facts = ObservationSnapshotSized::<16>::default();
    for id in 0..16 {
        facts.read(id, Field::Status, || Fact::Int(0x1c));
    }
    let known = facts.known_statuses();
    for id in 0..16 {
        assert!(known.contains(&Some((id, 0x1c))));
    }
    assert_eq!(known.into_iter().flatten().count(), 16);
}

#[test]
fn shared_climber_entry_never_invents_attacker_direction_from_iteration_order() {
    use kirby_assist_core::shared::observations::battle_objects::EntryDirection;
    for sides in [[1., -1.], [-1., 1.]] {
        let mut direction = EntryDirection::default();
        for side in sides {
            direction.observe(side);
        }
        assert_eq!(direction.direction(), None);
        direction.observe(1.);
        assert_eq!(
            direction.direction(),
            None,
            "a third observation cannot erase ambiguity"
        );
    }
    let mut direction = EntryDirection::default();
    direction.observe(-1.);
    direction.observe(-1.);
    assert_eq!(direction.direction(), Some(-1.));
}

#[test]
fn consumed_rolls_for_all_sixteen_actors_survive_candidate_pool_changes() {
    use kirby_assist_core::shared::observations::gameplay::{MotionTiming, ObservedOpponent as Target};
    use kirby_assist_core::assistance::reaction_rules::Engine;
    let sequence = support::reaction_sequence("auto_roll:40:12", "input:a:0:0:1");
    let rules = support::auto_react_rules(sequence);
    let mut engine = Engine::default();
    let settings = AssistSettings {
        fighter_kind: crate::support::FIXTURE_KIND,
        ..Default::default()
    };
    for id in 1..=16 {
        let t = Target {
            id,
            ..support::stationary_target(
                kirby_assist_core::fighters::native_states::ESCAPE_F,
                [10., 0.],
                1.,
            )
        };
        let e = Opponent {
            id,
            status: kirby_assist_core::fighters::native_states::ESCAPE_F,
            position: [10., 0.],
            motion: Some(MotionTiming {
                kind: 2,
                frame: 1.,
                rate: 1.,
                remaining: None,
            }),
            ..Default::default()
        };
        let mut targets = [None; 8];
        targets[0] = Some(t);
        assert_ne!(
            engine
                .sample_simple(
                    true,
                    &rules,
                    settings,
                    ctx(0, id as f32 * 4.),
                    targets,
                    Some(e)
                )
                .requested,
            0
        );
        for frame in 1..=3 {
            engine.sample_simple(
                true,
                &rules,
                settings,
                ctx(0, id as f32 * 4. + frame as f32),
                [None; 8],
                Some(e),
            );
        }
    }
    for id in 1..=16 {
        let mut targets = [None; 8];
        targets[0] = Some(Target {
            id,
            vulnerable_in: None,
            actionable_in: None,
            ..support::stationary_target(
                kirby_assist_core::fighters::native_states::ESCAPE_F,
                [10., 0.],
                100.,
            )
        });
        let out = engine.sample_simple(
            true,
            &rules,
            settings,
            ctx(0, 100. + id as f32),
            targets,
            None,
        );
        assert_eq!(
            out.requested, 0,
            "consumed actor {id} must not be rearmed by pool overflow"
        );
    }
}
