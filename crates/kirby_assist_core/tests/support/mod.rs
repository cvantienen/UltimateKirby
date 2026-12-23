// Stateless fixtures only: integration binaries retain their own native stubs and globals.
#![allow(dead_code)]

use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_profiles::presets::{MenuPresets, PresetSlot};
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::policies::reaction_rules::{Candidate, Resolved};
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::{Catalog, Sequence};
use kirby_assist_core::shared::observations::gameplay::{GameplayContext, MotionTiming, Opponent};

pub fn bowser_settings() -> AssistSettings {
    AssistSettings {
        fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
        ..Default::default()
    }
}

pub fn bowser_presets(text: &str) -> MenuPresets {
    let mut p = FighterProfiles::default();
    p.add_sequence_choices(&Catalog::parse(text).unwrap())
        .unwrap();
    p.profile(15).unwrap().menu_options
}

pub fn actionable_context(frame: f32, status: i32) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        can_act: true,
        status,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing: 1.,
        safe_ground: [true; 2],
        ..Default::default()
    }
}

pub fn vulnerable_opponent(frame: f32, status: i32) -> Opponent {
    Opponent {
        id: 2,
        status,
        position: [10., 0.],
        vulnerable: true,
        vulnerable_in: Some(0.),
        actionable_in: Some(120.),
        motion: Some(MotionTiming {
            kind: 2,
            frame,
            rate: 1.,
            remaining: None,
        }),
        ..Default::default()
    }
}

pub fn auto_react_rules(sequence: Sequence) -> Resolved {
    let mut rules = Resolved::default();
    rules
        .add(Candidate {
            slot: PresetSlot::AutoReact as usize,
            index: 0,
            sequence,
        })
        .unwrap();
    rules
}

pub fn dodge_followup() -> Sequence {
    Catalog::parse("[bowser.auto_react.auto_spot_dodge]\nstart_delay=0\ntimeout=180\nreaction=auto_spot_dodge:35:12\nactions=up_special:4,drift:opponent:1:69\n")
        .unwrap().entries()[0].sequence
}

pub fn stationary_targets(status: i32) -> [Option<Target>; 8] {
    let mut out = [None; 8];
    out[0] = Some(Target {
        id: 2,
        status,
        motion: 2,
        frame: 0.,
        rate: 1.,
        position: [10., 0.],
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        velocity: [0.; 2],
        air_physics: None,
        vulnerable_in: Some(0.),
        actionable_in: Some(120.),
    });
    out
}
