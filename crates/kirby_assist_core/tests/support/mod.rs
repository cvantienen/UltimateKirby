// Stateless fixtures only: integration binaries retain their own native stubs and globals.
#![allow(dead_code)]

use kirby_assist_core::assistance::autopilot_guard::GuardClock;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_profiles::presets::{MenuPresets, PresetSlot};
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::assistance::out_of_shield::Context as ShieldContext;
use kirby_assist_core::assistance::reaction_rules::{Candidate, Resolved};
use kirby_assist_core::sequence_config::{Catalog, Sequence};
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::shared::observations::gameplay::{GameplayContext, MotionTiming, Opponent};

pub const FIXTURE_KIND: i32 = kirby_assist_core::fighters::fighter_kinds::MARIO;
pub const FIXTURE_NAME: &str = kirby_assist_core::fighters::fighter_profiles::profile_name(FIXTURE_KIND).unwrap();

pub fn fixture_settings() -> AssistSettings {
    fighter_settings(FIXTURE_KIND)
}

pub fn fighter_settings(kind: i32) -> AssistSettings {
    AssistSettings {
        fighter_kind: kind,
        fighter: kirby_assist_core::fighters::fighter_profiles::FighterGrabData::from_kind(kind),
        ..Default::default()
    }
}

pub fn fixture_presets(text: &str) -> MenuPresets {
    let mut p = FighterProfiles::default();
    p.add_sequence_choices(&Catalog::parse(text).unwrap())
        .unwrap();
    p.profile(FIXTURE_KIND).unwrap().menu_options
}

pub fn menu_profiles(first_label: &str) -> FighterProfiles {
    let catalog = Catalog::parse_toml(&format!(
        "[{FIXTURE_NAME}.neutral.first]\nname='{first_label}'\nstart_delay=0\nactions='grab:4'\n\
         [{FIXTURE_NAME}.neutral.second]\nname='Second recipe'\nstart_delay=0\nactions='up_special:4'\n"
    )).unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    profiles
}

pub fn held_context(frame: f32, status: i32) -> GameplayContext {
    GameplayContext {
        grab_scale: Some(1.),
        held: true,
        gameplay: true,
        status,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing: 1.,
        ..Default::default()
    }
}

pub fn grounded_context(status: i32, frame: f32) -> GameplayContext {
    GameplayContext {
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        ..held_context(frame, status)
    }
}

pub fn safe_ground_context(frame: f32) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing: 1.,
        safe_ground: [true; 2],
        ..Default::default()
    }
}

pub fn actionable_context(frame: f32, status: i32) -> GameplayContext {
    GameplayContext {
        can_act: true,
        safe_ground: [true; 2],
        ..held_context(frame, status)
    }
}

pub fn timed_opponent(frame: f32, position: [f32; 2]) -> Opponent {
    Opponent {
        id: 2,
        position,
        motion: Some(MotionTiming {
            kind: 2,
            frame,
            rate: 1.,
            remaining: None,
        }),
        ..Default::default()
    }
}

pub fn vulnerable_opponent(frame: f32, status: i32) -> Opponent {
    Opponent {
        status,
        vulnerable: true,
        vulnerable_in: Some(0.),
        actionable_in: Some(120.),
        ..timed_opponent(frame, [10., 0.])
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

pub const UP_B_WITH_DRIFT: &str = "up_special:4,drift:opponent:1:24";

pub fn dodge_followup() -> Sequence {
    auto_recipe("auto_spot_dodge", 35., 12., UP_B_WITH_DRIFT)
}

pub fn stationary_target(status: i32, position: [f32; 2], frame: f32) -> Target {
    Target {
        id: 2,
        status,
        motion: 2,
        frame,
        rate: 1.,
        position,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        velocity: [0.; 2],
        air_physics: None,
        vulnerable_in: Some(0.),
        actionable_in: Some(120.),
    }
}

pub fn single_target(target: Target) -> [Option<Target>; 8] {
    let mut out = [None; 8];
    out[0] = Some(target);
    out
}

pub fn stationary_targets_at(status: i32, x: f32) -> [Option<Target>; 8] {
    single_target(stationary_target(status, [x, 0.], 0.))
}

pub fn stationary_targets(status: i32) -> [Option<Target>; 8] {
    stationary_targets_at(status, 10.)
}

pub fn guard_clock(frame: f32) -> GuardClock {
    GuardClock {
        status: kirby_assist_core::fighters::native_states::GUARD,
        motion: 1,
        frame,
        rate: 1.,
        stopped: false,
    }
}

pub fn shield_context(kind: i32, status: i32, frame: f32) -> ShieldContext {
    ShieldContext {
        object: 1,
        kind,
        status,
        motion: 1,
        frame,
        rate: 1.,
        stopped: false,
        grounded: true,
        position: [0.; 2],
        facing: 1.,
        shield_ready: true,
        can_grab: true,
        can_jump: false,
        can_up_smash: true,
        can_up_special: true,
        threatened: false,
    }
}

pub fn shield_gameplay(c: ShieldContext) -> GameplayContext {
    GameplayContext {
        motion_kind: c.motion,
        motion_rate: c.rate,
        stopped: c.stopped,
        situation: if c.grounded {
            kirby_assist_core::fighters::native_states::situation::GROUND
        } else {
            kirby_assist_core::fighters::native_states::situation::AIR
        },
        position: c.position,
        facing: c.facing,
        ..actionable_context(c.frame, c.status)
    }
}

pub fn roll_getup(actions: &str) -> Sequence {
    let catalog = Catalog::parse_toml(&format!(
        "[{FIXTURE_NAME}.roll.test]\nstart_delay=0\nactions='{actions}'\n"
    )).unwrap();
    catalog.entries()[0].sequence
}

pub fn reaction_sequence(reaction: &str, actions: &str) -> Sequence {
    let catalog = Catalog::parse_toml(&format!(
        "[{FIXTURE_NAME}.auto_react.test]\nstart_delay=0\nreaction='{reaction}'\nactions='{actions}'\n"
    )).unwrap();
    catalog.entries()[0].sequence
}

pub fn auto_recipe(event: &str, x: f32, y: f32, actions: &str) -> Sequence {
    Sequence {
        timeout: 240,
        ..reaction_sequence(&format!("{event}:{x}:{y}"), actions)
    }
}

pub fn roster_catalog() -> Catalog {
    let mut source = String::from("[template.press]\nstart_delay=0\nactions='input:a:0:0:1'\n");
    for profile in FighterProfiles::default().all_profiles() {
        let name = profile.name;
        source.push_str(&format!(
            "[{name}.settings]\nshield_forecast=4\n\
             [{name}.neutral.custom]\nstart_delay=0\nactions='shield:4'\n"
        ));
        for event in ["auto_roll", "auto_spot_dodge", "auto_air_dodge", "auto_shield_grab"] {
            let button = if event == "auto_shield_grab" { "r" } else { "a" };
            source.push_str(&format!(
                "[{name}.auto_react.{event}]\nstart_delay=0\nreaction='{event}:20:12'\nactions='input:{button}:0:0:2'\n"
            ));
        }
    }
    Catalog::parse_toml(&source).unwrap()
}
