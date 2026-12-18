//! Exercise the production menu cache across real fighter changes on the host.
#![allow(dead_code, unexpected_cfgs)]
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::shared::native_input::ControlLayout;
use kirby_assist_core::config::settings::AssistSettings;
use std::sync::{Mutex, OnceLock};
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
static SEQUENCES: OnceLock<Mutex<kirby_assist_core::sequence_config::SequenceLibrary>> =
    OnceLock::new();
static MASTER_IN_MATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct HostState {
    presentation: PresentationState,
}
struct PresentationState {
    menu_battle_active: bool,
    settings_menu: Option<live_menu::SettingsMenu>,
}
static STATE: Mutex<HostState> = Mutex::new(HostState {
    presentation: PresentationState {
        menu_battle_active: false,
        settings_menu: None,
    },
});
fn settings_for_fighter(_: Option<i32>, base: AssistSettings) -> AssistSettings {
    base
}
// Embedded menu suites run in live_menu and menu_save_io, not this cache harness.
macro_rules! owned_menu_tests {
    ($suite:ident; $($items:item)*) => {};
}

#[path = "../../../src/live/settings_menu.rs"]
mod live_menu;

struct Counted;
thread_local! {
 static COUNTING:std::cell::Cell<bool>=const {std::cell::Cell::new(false)};
 static ALLOCS:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};
 static LIVE:std::cell::Cell<isize>=const {std::cell::Cell::new(0)};
}
unsafe impl std::alloc::GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        let p = std::alloc::GlobalAlloc::alloc(&std::alloc::System, l);
        if !p.is_null() {
            let _ = COUNTING.try_with(|c| {
                if c.get() {
                    ALLOCS.with(|a| a.set(a.get() + 1));
                    LIVE.with(|a| a.set(a.get() + l.size() as isize));
                }
            });
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        let _ = COUNTING.try_with(|c| {
            if c.get() {
                LIVE.with(|a| a.set(a.get() - l.size() as isize));
            }
        });
        std::alloc::GlobalAlloc::dealloc(&std::alloc::System, p, l);
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
#[test]
fn tracing_mapped_grabs_and_confirmations_does_not_allocate() {
    use kirby_assist_core::shared::controller::action_owner::Owner;
    use kirby_assist_core::shared::observations::observation::SnapshotId;
    use kirby_assist_core::shared::reliability::{
        ActionPhase, ClockDomain, DecisionRecord, DecisionTrace, ExpectedAction,
    };
    let mut trace = DecisionTrace::<128>::new();
    trace.set_enabled(true);
    ALLOCS.set(0);
    COUNTING.set(true);
    for update in 0..1024 {
        let snapshot = SnapshotId { generation: 1, update, local: 7 };
        let record = DecisionRecord {
            snapshot, input_tick: update as i64, owner: Some(Owner::OutOfShield),
            target: Some(2), phase: ActionPhase::Mapped, clock: ClockDomain::DeliveryPoll,
            requested: 1, observed: 2, rejection: None, proposed: 0, blocked: 0,
            tech_reason: Default::default(), tech_cooldown: 0,
        };
        trace.push(record);
        trace.expect(record, ExpectedAction::Grab, true);
        trace.observe_startup(
            SnapshotId { update: update + 1, ..snapshot },
            6,
            kirby_assist_core::fighters::native_states::CATCH,
        );
    }
    COUNTING.set(false);
    assert_eq!(ALLOCS.get(), 0);
    assert_eq!(trace.dropped(), 2048 - 128);
    assert_eq!(trace.records().next_back().unwrap().phase, ActionPhase::Confirmed);
}

fn prepare_compact_library() {
    use kirby_assist_core::sequence_config::{Catalog, SequenceLibrary};
    SEQUENCES.get_or_init(|| {
        let mut source=[
            "[bowser.roll.roll]\nstart_delay=0\nreaction=auto_roll:30:12\nactions=up_b:4,drift:opponent:1:69\n[bowser.roll.spot]\nstart_delay=0\nreaction=auto_spot_dodge:25:10\nactions=up_b:4\n[bowser.roll.air]\nstart_delay=0\nreaction=auto_air_dodge:35:19\nactions=up_b:4\n[bowser.roll.dodge_grab]\nstart_delay=0\nreaction=auto_grab_dodged:25:10\nactions=up_b:4\n[yoshi.roll.custom_spot]\nstart_delay=0\nreaction=auto_spot_dodge:10:3\nactions=down_smash:1\n[mr_game_and_watch.settings]\nreflect_default=true\n",
            "\n[pyra.x.saved]\nstart_delay=0\ndefault=true\nactions=input:a:0:0:1\n[mythra.x.saved]\nstart_delay=0\ndefault=true\nactions=input:b:0:0:1\n",
        ].join("\n");
        for fighter in ["pyra", "mythra"] {
            for slot in ["neutral", "jump", "roll", "attack", "drop"] {
                source.push_str(&format!(
                    "\n[{fighter}.{slot}.custom]\nstart_delay=0\ndefault=true\nactions=wait:0\n"
                ));
            }
        }
        Mutex::new(SequenceLibrary::from_catalog(Catalog::parse(&source).unwrap()))
    });
    PROFILES.get_or_init(FighterProfiles::default);
}

#[test]
fn fighter_change_never_inherits_bowser_actions_and_grab_dodge_cannot_borrow_another_event() {
    let _save_guard = live_menu::save_test_guard();
    use kirby_assist_core::shared::native_input::MAPPER_A;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    prepare_compact_library();
    let mut menu = live_menu::SettingsMenu::default();
    let registered = (0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT)
        .filter(|kind| PROFILES.get().unwrap().profile(*kind).is_some());
    for kind in [
        kirby_assist_core::fighters::fighter_kinds::BOWSER,
        kirby_assist_core::fighters::fighter_kinds::WARIO,
        kirby_assist_core::fighters::fighter_kinds::YOSHI,
        kirby_assist_core::fighters::fighter_kinds::WARIO,
        kirby_assist_core::fighters::fighter_kinds::BOWSER,
        kirby_assist_core::fighters::fighter_kinds::YOSHI,
        kirby_assist_core::fighters::fighter_kinds::WARIO,
    ]
    .into_iter()
    .chain(registered)
    .chain([
        kirby_assist_core::fighters::fighter_kinds::BOWSER,
        kirby_assist_core::fighters::fighter_kinds::YOSHI,
        kirby_assist_core::fighters::fighter_kinds::WARIO,
    ]) {
        for other in [15, 22, 5] {
            if menu.for_fighter(other).is_some() {
                assert_eq!(
                    menu.for_fighter(other).unwrap().automatic_limits(),
                    menu.automatic_limits()
                );
            }
        }
        menu.input(live_menu::MenuInput {
            available: true,
            gameplay: true,
            bindings_blocked: false,
            safety_jump: false,
            fighter_kind: Some(kind),
            buttons: 0,
            physical: 0,
            layout: ControlLayout::Default,
            base: AssistSettings::default(),
            mash_default: true,
            grab_default: true,
            tech_default: true,
            damage_defaults: [false; 2],
            training: false,
        });
        assert!(menu.for_fighter(kind).is_some());
        for other in [15, 22, 5].into_iter().filter(|other| *other != kind) {
            assert!(
                menu.for_fighter(other).is_none(),
                "native identity handoff must hide previous rules"
            );
        }
        match kind {
            15 => {
                let r = menu.rule_config().unwrap();
                for event in 0..3 {
                    assert!(matches!(
                        r.simple_sequence(event).unwrap().actions()[0],
                        kirby_assist_core::sequence_config::Action::Input {
                            buttons: MAPPER_B,
                            ..
                        }
                    ));
                }
                assert!(menu.grab_dodge_sequence().is_some());
            }
            5 => {
                let r = menu.rule_config().unwrap();
                assert!(r.simple_sequence(0).is_none() && r.simple_sequence(2).is_none());
                assert!(matches!(
                    r.simple_sequence(1).unwrap().actions()[0],
                    kirby_assist_core::sequence_config::Action::Input {
                        buttons: MAPPER_A,
                        ..
                    }
                ));
                assert!(
                    menu.grab_dodge_sequence().is_none(),
                    "own spot-dodge recipe is not a grab-dodge follow-up"
                );
            }
            _ => {
                assert!(menu.rule_config().is_none());
                assert!(menu.grab_dodge_sequence().is_none());
                assert!(menu.automatic_rules().is_none());
            }
        }
        assert!(
            menu.automatic_sequences().backup.is_none(),
            "no implicit shield backup for kind {kind}"
        );
    }
}

#[test]
fn pyra_mythra_swaps_reload_only_the_active_forms_menu_and_saved_inputs() {
    use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
    use kirby_assist_core::shared::native_input::MAPPER_A;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    use kirby_assist_core::sequence_config::Action;
    let _save_guard = live_menu::save_test_guard();
    prepare_compact_library();
    let mut menu = live_menu::SettingsMenu::default();
    for kind in [
        kirby_assist_core::fighters::fighter_kinds::PYRA,
        kirby_assist_core::fighters::fighter_kinds::MYTHRA,
        kirby_assist_core::fighters::fighter_kinds::PYRA,
        kirby_assist_core::fighters::fighter_kinds::BOWSER,
        kirby_assist_core::fighters::fighter_kinds::MYTHRA,
        kirby_assist_core::fighters::fighter_kinds::PYRA,
        kirby_assist_core::fighters::fighter_kinds::MYTHRA,
    ] {
        let base = PROFILES
            .get()
            .unwrap()
            .profile(kind)
            .unwrap()
            .apply(AssistSettings::default());
        menu.input(live_menu::MenuInput {
            available: true,
            gameplay: true,
            bindings_blocked: false,
            safety_jump: false,
            fighter_kind: Some(kind),
            buttons: 0,
            physical: 0,
            layout: ControlLayout::Default,
            base,
            mash_default: true,
            grab_default: true,
            tech_default: true,
            damage_defaults: [false; 2],
            training: false,
        });
        assert!(menu.for_fighter(kind).is_some());
        for old in [
            kirby_assist_core::fighters::fighter_kinds::PYRA,
            kirby_assist_core::fighters::fighter_kinds::MYTHRA,
            kirby_assist_core::fighters::fighter_kinds::BOWSER,
        ]
        .into_iter()
        .filter(|old| *old != kind)
        {
            assert!(menu.for_fighter(old).is_none());
        }
        if matches!(
            kind,
            kirby_assist_core::fighters::fighter_kinds::PYRA | kirby_assist_core::fighters::fighter_kinds::MYTHRA
        ) {
            let current = menu.settings(Some(kind), &base);
            for slot in PresetSlot::ALL.into_iter().take(5) {
                let sequence =
                    current.sequence_overrides[slot as usize].expect("visible editable ledge slot");
                assert_eq!(sequence.actions(), &[Action::Wait(0)]);
            }
            let saved = current.sequence_overrides[PresetSlot::X as usize].unwrap();
            assert!(
                matches!(saved.actions()[0],Action::Input{buttons,..}if buttons==if kind==kirby_assist_core::fighters::fighter_kinds::PYRA{MAPPER_A}else{MAPPER_B})
            );
            assert!(menu.automatic_rules().is_none());
            assert!(menu.reflect_config(kind).is_none());
        }
    }
    menu.end_match();
    assert!(menu.for_fighter(90).is_none() && menu.for_fighter(91).is_none());
}

#[test]
fn production_reflector_configuration_tracks_only_the_current_fighter_and_live_scope() {
    let _save_guard = live_menu::save_test_guard();
    prepare_compact_library();
    let mut menu = live_menu::SettingsMenu::default();
    for (kind, gameplay) in [
        (28, true),
        (22, true),
        (28, true),
        (28, false),
        (15, true),
        (28, true),
    ] {
        menu.input(live_menu::MenuInput {
            available: true,
            gameplay,
            bindings_blocked: false,
            safety_jump: false,
            fighter_kind: Some(kind),
            buttons: 0,
            physical: 0,
            layout: ControlLayout::Default,
            base: AssistSettings::default(),
            mash_default: true,
            grab_default: true,
            tech_default: true,
            damage_defaults: [false; 2],
            training: false,
        });
        assert_eq!(
            menu.reflect_config(kind).is_some(),
            kind == kirby_assist_core::fighters::fighter_kinds::MR_GAME_AND_WATCH && gameplay
        );
        if kind != kirby_assist_core::fighters::fighter_kinds::MR_GAME_AND_WATCH {
            assert!(menu
                .reflect_config(kirby_assist_core::fighters::fighter_kinds::MR_GAME_AND_WATCH)
                .is_none());
        }
    }
    menu.end_match();
    assert!(menu.reflect_config(28).is_none());
}

#[test]
fn compact_runtime_idle_has_no_allocations_and_fighter_switches_do_not_retain_old_menus() {
    let _guard = live_menu::save_test_guard();
    prepare_compact_library();
    let mut menu = live_menu::SettingsMenu::default();
    let sample = |m: &mut live_menu::SettingsMenu, kind| {
        m.input(live_menu::MenuInput {
            available: true,
            gameplay: true,
            bindings_blocked: false,
            safety_jump: false,
            fighter_kind: Some(kind),
            buttons: 0,
            physical: 0,
            layout: ControlLayout::Default,
            base: AssistSettings::default(),
            mash_default: true,
            grab_default: true,
            tech_default: true,
            damage_defaults: [false; 2],
            training: false,
        });
    };
    for _ in 0..3 {
        sample(&mut menu, 15);
        sample(&mut menu, 22);
        sample(&mut menu, 5);
        sample(&mut menu, 15);
    }
    ALLOCS.with(|a| a.set(0));
    LIVE.with(|a| a.set(0));
    COUNTING.with(|c| c.set(true));
    for _ in 0..10000 {
        sample(&mut menu, 15);
    }
    COUNTING.with(|c| c.set(false));
    let allocs = ALLOCS.with(|a| a.get());
    assert_eq!(
        allocs, 0,
        "idle mapper/menu polling allocated {allocs} times"
    );
    LIVE.with(|a| a.set(0));
    COUNTING.with(|c| c.set(true));
    for _ in 0..100 {
        for kind in [22, 5, 22, 15] {
            sample(&mut menu, kind);
        }
    }
    COUNTING.with(|c| c.set(false));
    let retained = LIVE.with(|a| a.get());
    assert!(
        retained < 8192,
        "fighter changes retained {retained} extra bytes"
    );
    assert!(menu.for_fighter(15).is_some());
    assert!(menu.for_fighter(22).is_none());
    menu.end_match();
    assert!(menu.for_fighter(15).is_none());
    assert!(menu.automatic_rules().is_none());
    menu.input(live_menu::MenuInput {
        available: true,
        gameplay: false,
        bindings_blocked: true,
        safety_jump: false,
        fighter_kind: None,
        buttons: 0,
        physical: 0,
        layout: ControlLayout::Default,
        base: AssistSettings::default(),
        mash_default: true,
        grab_default: true,
        tech_default: true,
        damage_defaults: [false; 2],
        training: false,
    });
    assert!(menu.for_fighter(15).is_some(), "scene polling must retain the last fighter");
    assert!(menu.for_fighter(6).is_none());
}

#[test]
fn damage_preferences_use_saved_fighter_overrides_and_independent_startup_defaults() {
    use kirby_assist_core::fighters::fighter_tuning::Tuning;
    use kirby_assist_core::fighters::fighter_tuning::AUTO_DI_DEFAULT;
    use kirby_assist_core::fighters::fighter_tuning::AUTO_SDI_DEFAULT;
    let _save_guard = live_menu::save_test_guard();
    prepare_compact_library();
    let mut tuning = Tuning::default();
    tuning.0[AUTO_DI_DEFAULT] = Some(0.);
    tuning.0[AUTO_SDI_DEFAULT] = Some(1.);
    let previous = SEQUENCES
        .get()
        .unwrap()
        .lock()
        .unwrap()
        .tuning
        .insert(15, tuning);
    let mut menu = live_menu::SettingsMenu::default();
    for (kind, expected) in [(15, [false, true]), (5, [true, false]), (15, [false, true])] {
        menu.input(live_menu::MenuInput {
            available: true,
            gameplay: true,
            bindings_blocked: false,
            safety_jump: false,
            fighter_kind: Some(kind),
            buttons: 0,
            physical: 0,
            layout: ControlLayout::Default,
            base: AssistSettings::default(),
            mash_default: false,
            grab_default: false,
            tech_default: false,
            damage_defaults: [true, false],
            training: false,
        });
        assert_eq!(menu.damage_sticks(kind, [true, false]), expected);
    }
    let mut library = SEQUENCES.get().unwrap().lock().unwrap();
    if let Some(previous) = previous {
        library.tuning.insert(15, previous);
    } else {
        library.tuning.remove(&15);
    }
}
