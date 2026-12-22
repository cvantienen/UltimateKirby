use super::*;
use crate::policies::ledge_trap::tests::context;
use crate::policies::ledge_trap::tests::enemy;
use crate::policies::ledge_trap::CLIFF_CLIMB;
use crate::policies::ledge_trap::CLIFF_WAIT;
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::shared::native_input::MAPPER_A;
use crate::sequence_config::Catalog;
#[test]
fn editor_previews_repeat_without_consuming_the_real_visit() {
    let c = Catalog::parse("[kirby.neutral.test]\nstart_delay=0\nactions=a:1").unwrap();
    let mut s = AssistSettings {
        enabled: true,
        ..Default::default()
    };
    s.sequence_overrides[0] = Some(c.entries()[0].sequence);
    let mut v = LedgeVisits::default();
    let e = Opponent {
        cliff_position: Some([-10.0, 0.0]),
        ..enemy(CLIFF_WAIT, false)
    };
    v.observe(e);
    for tick in [0, 1] {
        let mut t = LedgeTrap::default();
        t.request_preview(PresetSlot::Neutral);
        let ctx = GameplayContext {
            motion_kind: 123,
            motion_frame: tick as f32,
            ..context()
        };
        assert_eq!(
            t.sample_with_visits(&mut v, s, tick, ctx, Some(e))
                .requested,
            MAPPER_A
        );
    }
    let mut t = LedgeTrap::default();
    let e = Opponent {
        previous_status: CLIFF_WAIT,
        ..enemy(CLIFF_CLIMB, true)
    };
    assert_eq!(
        t.sample_with_visits(
            &mut v,
            s,
            2,
            GameplayContext {
                motion_kind: 123,
                motion_frame: 2.0,
                ..context()
            },
            Some(e)
        )
        .requested,
        MAPPER_A
    );
}
