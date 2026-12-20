"""Run the production capture gates with deterministic host-side native substitutes."""
from pathlib import Path
import subprocess
import tempfile
import unittest
import shutil
from contextlib import contextmanager

ROOT = Path(__file__).resolve().parents[3]


@contextmanager
def project_harness_directory(name):
    directory = ROOT / ('.native-' + name + '-harness')
    directory.mkdir()
    try:
        yield directory
    finally:
        shutil.rmtree(directory)


def section(path, start, end):
    text = (ROOT / path).read_text()
    return text[text.index(start):text.index(end, text.index(start))]


class NativeCaptureSafetyTests(unittest.TestCase):
    def test_failed_roster_acquisition_is_not_an_empty_complete_match(self):
        body = section('src/game_reader/reader.rs',
                       '        let Some((ids, missing)) = observations::roster_with_missing_entries()',
                       '        let local =')
        harness = r'''
struct Reader;
static CLEARED:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
impl Reader{fn clear(){CLEARED.store(true,std::sync::atomic::Ordering::Relaxed);}
unsafe fn acquire()->Option<usize>{
BODY
Some(ids.len()+missing as usize)
}}
mod observations{pub unsafe fn roster_with_missing_entries()->Option<([Option<u32>;16],u64)>{None}}
#[test]fn rejects_unknown(){unsafe{assert_eq!(Reader::acquire(),None);}
assert!(CLEARED.load(std::sync::atomic::Ordering::Relaxed));}
'''.replace('BODY', body)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-roster-failure-') as directory:
            source = Path(directory) / 'roster.rs'
            binary = Path(directory) / 'roster-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_shared_spatial_context_preserves_raw_facts_without_geometry_queries(self):
        body = section('src/game_reader/acquisition/mod.rs',
                       "impl CaptureContext<'_> {", '/// Captures one accepted fighter observation')
        harness = r'''
use std::cell::Cell;
#[derive(Clone, Copy, Default)]
struct GameplayContext { position: [f32; 2], velocity: [f32; 2], facing: f32,
 status: i32, situation: i32, stopped: bool, input_delay: f32, safe_ground: [bool; 2],
 can_act: bool, shield_threat: bool }
struct Own;
impl Own { fn gameplay_context(&self) -> GameplayContext {
 GameplayContext { status: 30, situation: 1, stopped: true, input_delay: 3.,
 ..Default::default() }
} }
struct Reads { spatial_reads: Cell<usize> }
impl Reads {
 fn read(&self, value: f32) -> f32 { self.spatial_reads.set(self.spatial_reads.get() + 1); value }
 fn pos_x(&self, _: ()) -> f32 { self.read(f32::NAN) }
 fn pos_y(&self, _: ()) -> f32 { self.read(7.) }
 fn position(&self, object: ()) -> [f32;2] { [self.pos_x(object),self.pos_y(object)] }
 fn speed_x(&self, _: ()) -> f32 { self.read(-2.) }
 fn speed_y(&self, _: ()) -> f32 { self.read(0.) }
 fn facing(&self, _: ()) -> f32 { self.read(-1.) }
}
struct CaptureContext<'a> { spatial: Cell<Option<GameplayContext>>, reads: &'a Reads, object: (), own: Own }
BODY
#[test] fn spatial_facts_do_not_grant_readiness_or_replace_unknown_values() {
 let reads = Reads { spatial_reads: Cell::new(0) };
 let pass = CaptureContext { spatial: Cell::new(None), reads: &reads, object: (), own: Own };
 assert_eq!(reads.spatial_reads.get(), 0, "constructing a pass must stay lazy");
 let spatial = unsafe { pass.spatial_context() };
 assert_eq!(reads.spatial_reads.get(), 5);
 assert!(spatial.position[0].is_nan());
 assert_eq!(spatial.position[1], 7.);
 assert_eq!(spatial.velocity, [-2., 0.]);
 assert_eq!(spatial.facing, -1.);
 assert_eq!((spatial.status, spatial.situation, spatial.stopped), (30, 1, true));
 assert_eq!(spatial.input_delay, 3.);
 let rule = GameplayContext { can_act: true, ..spatial };
 assert!(rule.can_act);
 assert!(!spatial.can_act && !spatial.shield_threat);
 assert_eq!(spatial.safe_ground, [false; 2]);
 let later = unsafe { pass.spatial_context() };
 assert!(!later.can_act && !later.shield_threat);
 assert!(later.position[0].is_nan());
 assert_eq!(reads.spatial_reads.get(), 5, "feature contexts share one copied spatial sample");
}
'''.replace('BODY', body)
        with project_harness_directory('shared-spatial') as directory:
            source = directory / 'spatial.rs'
            binary = directory / 'spatial-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_zero_shieldstun_readiness_does_not_wait_for_status_transition(self):
        reader = 'src/game_reader/acquisition/collection.rs'
        policy = 'crates/kirby_assist_core/src/policies/defense/out_of_shield.rs'
        harness = r'''
mod fighters { pub mod native_states {
 pub const GUARD_ON:i32=28; pub const GUARD:i32=29; pub const GUARD_DAMAGE:i32=30;
 pub mod situation {pub const GROUND:i32=0;}
 pub mod transition_terms {pub const CONT_CATCH:i32=3;}
}}
mod out_of_shield { POLICY }
use fighters::native_states::situation;
use out_of_shield::{shield_action_status, ShieldReadiness};
fn ground_jump_ready(_:())->bool{true}
mod game {pub fn transition_enabled(_:(),_:i32)->bool{crate::CATCH.with(std::cell::Cell::get)}}
thread_local!{static CATCH:std::cell::Cell<bool>=const{std::cell::Cell::new(true)};}
struct Scope{acquire:bool}
struct Flags{scope:Scope,capture_link:bool}
#[derive(Clone,Copy)]struct Assessment{status:i32,situation:i32}
struct Derived{assessment:Assessment}
struct Tech{derived:Derived}
struct Pose{stopped:bool,shield_stun_frames:Option<i32>}
struct Own{native:Pose}
struct Policy{self_shielded:bool,oos_enabled:bool,oos_target:Option<i32>,ordinary_backup:bool}
struct CaptureContext{tech_obs:Tech,flags:Flags,own:Own,policy:Policy,object:()}
impl CaptureContext { CLASSIFY }
#[derive(Clone,Copy)]struct Target{vulnerable_in:Option<f32>}
struct Context{can_act:bool}
type RuleObservation=(Context,[Option<Target>;8],Option<Target>);
COLLECT
fn readiness(shield_stun_frames:Option<i32>,stopped:bool,target:bool)->ShieldReadiness {
 let capture=CaptureContext{
   flags:Flags{scope:Scope{acquire:false},capture_link:false},
   own:Own{native:Pose{stopped,shield_stun_frames}},
   tech_obs:Tech{derived:Derived{assessment:Assessment{status:30,situation:0}}},
   policy:Policy{self_shielded:true,oos_enabled:true,oos_target:target.then_some(2),ordinary_backup:false},
   object:(),
 };
 unsafe {collect_oos_readiness(&capture,None)}
}
#[test]fn zero_stun_is_immediate_but_unknown_positive_and_stop_are_blocked(){
 assert!(readiness(Some(0),false,true).can_grab);
 for frames in [None,Some(1),Some(10)] {assert!(!readiness(frames,false,true).ready());}
 assert!(!readiness(Some(0),true,true).ready());
 CATCH.with(|v|v.set(false));
 assert!(!readiness(Some(0),false,true).ready());
 assert!(readiness(Some(0),false,false).no_target);
}
'''.replace('POLICY', section(policy, 'pub fn ground_grab_state(', 'fn can_be_vulnerable')
                     + section(policy, 'pub fn automatic_grab_ready_with_shield(', '/// Shield grabs may punish'))
        harness = harness.replace('CLASSIFY', section(reader, 'fn shield_action_status(&self)', '\n}'))
        harness = harness.replace('COLLECT', section(reader, 'unsafe fn collect_oos_readiness(', '\n}') + '\n}')
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-shield-ready-') as directory:
            source = Path(directory) / 'shield.rs'
            binary = Path(directory) / 'shield-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_battle_fallback_reserves_builtin_mode_buttons(self):
        body = section('src/live/mapper/standalone_menu.rs',
                       '        kirby_assist_core::shared::native_input::menu_button_reservation(',
                       '    };\n    controller::consume_menu_input')
        reservation = section('crates/kirby_assist_core/src/shared/input/native_input.rs',
                              'pub fn menu_button_reservation(', '/// Bind the configured')
        harness = r'''
mod kirby_assist_core { pub mod shared { pub mod native_input { RESERVATION }}}
struct Menu { builtin_consumed: u32 }
fn consume(battle_active: bool, menu_consumed: u32) -> u32 {
 let menu = Menu { builtin_consumed: 64 }; BODY
}
#[test] fn fallback_keeps_mode_key_reserved_in_battle_only() {
 assert_eq!(consume(true, 0), 64);
 assert_eq!(consume(true, 1), 65);
 assert_eq!(consume(false, 65), 1);
}
'''.replace('BODY', body).replace('RESERVATION', reservation)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-mode-fallback-') as directory:
            source = Path(directory) / 'fallback.rs'
            binary = Path(directory) / 'fallback-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_hp_and_world_seed_capture_validate_identity_and_scene(self):
        hp = section('src/game_reader/reads/identity.rs',
                     'pub(crate) unsafe fn fighter_hit_points',
                     'pub(crate) unsafe fn fighter_is_cpu')
        context = section('src/game_reader/queries/battle_details.rs',
                          'unsafe fn capture_battle_context',
                          'unsafe fn capture_movement_details')
        harness = r'''
use std::cell::{Cell,RefCell};
thread_local! {
 static VALID:Cell<bool>=const{Cell::new(true)};
 static CURRENT:Cell<f32>=const{Cell::new(125.)};
 static MAXIMUM:Cell<f32>=const{Cell::new(150.)};
 static QUERIES:RefCell<Vec<(Query,u64)>>=const{RefCell::new(Vec::new())};
 static MISSING:Cell<u32>=const{Cell::new(0)};
}
mod native {
 pub type Object=();
 pub fn slow_rate()->f32{1.} pub fn is_training_mode()->bool{true}
 pub fn world_move_seed()->u64{u64::MAX}
}
mod game {
 pub type Object=();
 pub fn hit_point(_: *mut Object)->f32{crate::CURRENT.with(std::cell::Cell::get)}
 pub fn hit_point_max(_: *mut Object,alternate:bool)->f32{assert!(!alternate);crate::MAXIMUM.with(std::cell::Cell::get)}
}
unsafe fn read_fighter_information<T>(_:u32,read:impl FnOnce(*mut game::Object)->T)->Option<T>{
 let value=read(std::ptr::null_mut());crate::VALID.with(std::cell::Cell::get).then_some(value)
}
struct MatchSample{update:u64}
mod battle_capture{pub fn current(_: &crate::MatchSample)->bool{crate::VALID.with(std::cell::Cell::get)}}
mod observations{pub fn recording_entry_count()->Option<i32>{Some(4)} pub fn recording_total_fighter_count()->Option<i32>{Some(2)}}
mod recording{pub const NO_LOCAL_FIGHTER:u32=u32::MAX;}
#[derive(Clone,Copy,Debug,PartialEq)]enum Query{SlowRate,TrainingMode,WorldMoveSeed,ManagerEntryCount,ManagerTotalFighterCount}
struct Key{id:u32,query:Query,args:[u64;5]}
fn observe_query(key:Key,value:u64,update:u64){assert_eq!(key.id,u32::MAX);assert_eq!(key.args,[0;5]);assert_eq!(update,7);QUERIES.with(|q|q.borrow_mut().push((key.query,value)));}
fn unavailable_observation(){MISSING.with(|v|v.set(v.get()+1));}
HP
CONTEXT
#[test]fn hp_validation_and_identity_revocation(){unsafe{
 assert_eq!(fighter_hit_points(1),Some((125.,150.)));
 CURRENT.with(|v|v.set(0.));assert_eq!(fighter_hit_points(1),Some((0.,150.)));
 for bad in [f32::NAN,f32::INFINITY,-1.] {CURRENT.with(|v|v.set(bad));assert_eq!(fighter_hit_points(1),None);}
 CURRENT.with(|v|v.set(125.));MAXIMUM.with(|v|v.set(0.));assert_eq!(fighter_hit_points(1),None);
 MAXIMUM.with(|v|v.set(150.));VALID.with(|v|v.set(false));assert_eq!(fighter_hit_points(1),None);
}}
#[test]fn seed_is_raw_and_revoked_scene_publishes_nothing(){unsafe{
 capture_battle_context(&MatchSample{update:7});
 assert!(QUERIES.with(|q|q.borrow().contains(&(Query::WorldMoveSeed,u64::MAX))));
 assert!(QUERIES.with(|q|q.borrow().contains(&(Query::ManagerEntryCount,4))));
 assert!(QUERIES.with(|q|q.borrow().contains(&(Query::ManagerTotalFighterCount,2))));
 QUERIES.with(|q|q.borrow_mut().clear());VALID.with(|v|v.set(false));capture_battle_context(&MatchSample{update:7});
 assert!(QUERIES.with(|q|q.borrow().is_empty()));assert_eq!(MISSING.with(Cell::get),1);
}}
'''.replace('HP', hp).replace('CONTEXT', context)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-match-facts-') as directory:
            source = Path(directory) / 'match.rs'
            binary = Path(directory) / 'match-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_optional_native_readiness_preserves_unknown_and_gates_next_status(self):
        body = section('src/game_reader/queries.rs',
                       '#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\npub struct NativeReadiness',
                       '/// Native kinetic mode')
        harness = r'''
#[derive(Clone,Copy)] enum Query { StatusChanging, NextStatusKind, PreviousSituationKind, MotionEnded }
struct OptionalProbeLease;
impl OptionalProbeLease {fn acquire()->Self{Self}}
mod native {
 pub type Object = ();
 pub unsafe fn status_changing(_: *mut Object)->bool{crate::CHANGING.with(std::cell::Cell::get)}
 pub unsafe fn next_status_kind(_: *mut Object)->i32{crate::NEXT_READS.with(|v|v.set(v.get()+1));crate::NEXT.with(std::cell::Cell::get)}
 pub unsafe fn previous_situation_kind(_: *mut Object)->i32{crate::PREVIOUS.with(std::cell::Cell::get)}
 pub unsafe fn motion_ended(_: *mut Object)->bool{false}
}
thread_local! {
 static CHANGING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
 static NEXT:std::cell::Cell<i32>=const{std::cell::Cell::new(42)};
 static PREVIOUS:std::cell::Cell<i32>=const{std::cell::Cell::new(2)};
 static NEXT_READS:std::cell::Cell<u32>=const{std::cell::Cell::new(0)};
 static ADMITTED:std::cell::Cell<bool>=const{std::cell::Cell::new(true)};
}
unsafe fn scalar(_: *mut native::Object,_:Query,_:[u64;5],missing:u64,read:impl FnOnce()->u64)->u64 {
 if ADMITTED.with(std::cell::Cell::get){read()}else{missing}
}
BODY
#[test]fn next_status_requires_native_transition(){unsafe{
 let mut object=();let p=&mut object;
 let facts=readiness(p);assert_eq!(facts.status_changing,Some(false));assert_eq!(facts.next_status,None);
 assert_eq!(NEXT_READS.with(std::cell::Cell::get),0);assert_eq!(facts.previous_situation,Some(2));assert_eq!(facts.motion_ended,Some(false));
 CHANGING.with(|v|v.set(true));assert_eq!(readiness(p).next_status,Some(42));
 NEXT.with(|v|v.set(-1));PREVIOUS.with(|v|v.set(3));
 let facts=readiness(p);assert_eq!(facts.next_status,None);assert_eq!(facts.previous_situation,None);
}}
#[test]fn unavailable_lease_is_not_false_readiness(){unsafe{
 ADMITTED.with(|v|v.set(false));let mut object=();
 assert_eq!(readiness(&mut object),NativeReadiness::default());assert_eq!(NEXT_READS.with(std::cell::Cell::get),0);
}}
'''.replace('BODY', body)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-readiness-') as directory:
            source = Path(directory) / 'readiness.rs'
            binary = Path(directory) / 'readiness-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_neutral_ledge_completion_and_spacing_reaction_admission(self):
        body = section('src/live/decisions/reaction_sampling.rs',
                       'pub(super) fn admit_automatic(', '\n///')
        harness = r'''
#[derive(Default)] struct Policy { automatic_suspended: bool, counter_held: bool }
#[derive(Default)] struct DecisionSnapshot { policy: Policy }
#[derive(Default)] struct LedgeTrap { complete: bool }
impl LedgeTrap {
 fn manual_after_response(&self) -> bool { self.complete }
 fn committed_input_pending(&self) -> bool { !self.complete }
}
#[derive(Default)] struct Output { owned: u32, requested: u32, stick: Option<[f32; 2]> }
#[derive(Default)] struct Ledge { trap: Option<LedgeTrap>, output: Output }
impl Ledge {
 fn policy(&self) -> Option<&LedgeTrap> { self.trap.as_ref() }
 fn output(&self) -> &Output { &self.output }
}
#[derive(Default)] struct Combat { ledge_active: bool, ledge: Ledge }
#[derive(Default)] struct Ownership { suspended: bool, ledge: bool }
impl Ownership {
 fn set_automatic_suspended(&mut self, v: bool) { self.suspended = v }
 fn set_ledge_priority(&mut self, v: bool) { self.ledge = v }
}
#[derive(Default)] struct Delivery { action_owner: Ownership }
struct Menu;
impl Menu { fn reserves_automatic_modes(&self) -> bool { true } }
#[derive(Default)] struct Presentation { settings_menu: Option<Menu> }
#[derive(Default)] struct State { combat: Combat, delivery: Delivery, presentation: Presentation }
BODY
#[test] fn neutral_completion_allows_reactions_but_final_input_keeps_priority() {
 let mut p = DecisionSnapshot::default();
 let mut state = State::default();
 state.presentation.settings_menu = Some(Menu);
 state.combat.ledge_active = true;
 state.combat.ledge.trap = Some(LedgeTrap { complete: true });
 p.policy.automatic_suspended = true;
 admit_automatic(&mut state, &p);
 assert!(!state.delivery.action_owner.suspended);
 state.combat.ledge.output.owned = 1;
 admit_automatic(&mut state, &p);
 assert!(state.delivery.action_owner.suspended && state.delivery.action_owner.ledge);
 state.combat.ledge_active = false;
 state.combat.ledge.output.owned = 0;
 admit_automatic(&mut state, &p);
 assert!(state.delivery.action_owner.suspended && !state.delivery.action_owner.ledge);
 state.presentation.settings_menu = None;
 p.policy.automatic_suspended = false;
 admit_automatic(&mut state, &p);
 assert!(!state.delivery.action_owner.suspended);
}
'''.replace('BODY', body.replace('pub(super) fn', 'fn'))
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-admission-') as directory:
            source=Path(directory)/'admission.rs';binary=Path(directory)/'admission-tests'
            source.write_text(harness)
            subprocess.run(['rustc','--edition=2021','--test',str(source),'-o',str(binary)],check=True)
            subprocess.run([str(binary)],check=True)
        publication = section('src/live/decisions/publication.rs', '    release_completed_owners(state, p);', '    sample_spacing(state, p, c, tick);')
        self.assertLess(publication.index('sample_ledge('), publication.index('admit_automatic('))
        self.assertLess(publication.index('admit_automatic('), publication.index('sample_reactions('))

    def test_unavailable_observation_cannot_cancel_newer_publication(self):
        block = section('src/game_reader/acquisition/mod.rs', '    let collected = collect_observations(&capture);', '    let incoming = collected.ledge.guard_assessment;')
        harness = r'''
use std::sync::Mutex;
struct State { sequence:u64, cancelled:bool }
impl State { fn cancel(&mut self){self.cancelled=true;} }
struct Publication;
impl Publication {fn accepts_at(&self,state:&State,seq:u64)->bool{state.sequence==seq}}
static STATE:Mutex<State>=Mutex::new(State{sequence:2,cancelled:false});
mod game{pub fn complete()->bool{false}}
fn collect_observations(_: &())->(){}
fn observe(observation_sequence:u64){let capture=();let publication=Publication; BLOCK }
#[test] fn stale_failure_preserves_newer_work(){observe(1);assert!(!STATE.lock().unwrap().cancelled);observe(2);assert!(STATE.lock().unwrap().cancelled);}
'''.replace('BLOCK', block)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-observation-fence-') as directory:
            source=Path(directory)/'fence.rs'; binary=Path(directory)/'fence-tests'
            source.write_text(harness)
            subprocess.run(['rustc','--edition=2021','--test',str(source),'-o',str(binary)],check=True)
            subprocess.run([str(binary)],check=True)

    def test_attack_hook_resolves_lua_object_once_and_skips_disabled_sources(self):
        body = section('src/game_reader/adapters/attack_sources.rs', '    let record =', '    if !game::object_pointer_aligned(object)')
        body = body.replace('super::observations', 'observations').replace('super::feature_activity_allowed', 'feature_activity_allowed')
        harness = r'''
use std::sync::atomic::{AtomicBool,Ordering};
static ASSIST_TRACKING_ALLOWED:AtomicBool=AtomicBool::new(true);
static TRACKING:AtomicBool=AtomicBool::new(false);
thread_local!{static RECORD:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
static READS:std::cell::Cell<u32>=const{std::cell::Cell::new(0)};
static SAVED:std::cell::Cell<u32>=const{std::cell::Cell::new(0)};}
mod game{pub mod queries{pub fn recording_enabled()->bool{crate::RECORD.with(std::cell::Cell::get)}}
pub fn lua_object(_:u64)->u32{crate::READS.with(|r|r.set(r.get()+1));1}
pub fn remember_battle_object(_:u32){crate::SAVED.with(|r|r.set(r.get()+1));}}
mod observations{pub fn recording_active()->Option<bool>{Some(true)}}
fn feature_activity_allowed()->bool{true}
fn observe(){let lua_state=0;BODY let _=object;}
#[test]fn independent_consumers_share_one_resolution(){for record in [false,true]{for track in [false,true]{
RECORD.with(|r|r.set(record));TRACKING.store(track,Ordering::Relaxed);
READS.with(|r|r.set(0));SAVED.with(|r|r.set(0));observe();
READS.with(|r|assert_eq!(r.get(),u32::from(record||track)));
SAVED.with(|r|assert_eq!(r.get(),u32::from(record)));}}}
'''.replace('BODY',body)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-attack-gate-') as directory:
            source=Path(directory)/'gate.rs';binary=Path(directory)/'gate-tests'
            source.write_text(harness)
            subprocess.run(['rustc','--edition=2021','--test',str(source),'-o',str(binary)],check=True)
            subprocess.run([str(binary)],check=True)

    def test_incomplete_capture_preserves_physical_mapping_before_overlay(self):
        block = section('src/live/mapper.rs', '    if !game::complete() {', '    if let Ok(mut state) = STATE.try_lock() {')
        harness = r'''
#[derive(Default)]struct Prep{overlaid:bool}
thread_local!{static COMPLETE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
mod game{pub fn complete()->bool{super::COMPLETE.with(std::cell::Cell::get)}}
fn prepare()->Option<Prep>{let mut prep=Prep::default();BLOCK prep.overlaid=true;Some(prep)}
#[test]fn invalid_capture_never_writes_an_overlay(){
 COMPLETE.with(|n|n.set(false));assert!(!prepare().unwrap().overlaid);
 COMPLETE.with(|n|n.set(true));assert!(prepare().unwrap().overlaid);
}
'''.replace('BLOCK',block)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-physical-passthrough-') as directory:
            source=Path(directory)/'physical.rs';binary=Path(directory)/'physical-tests'
            source.write_text(harness)
            subprocess.run(['rustc','--edition=2021','--test',str(source),'-o',str(binary)],check=True)
            subprocess.run([str(binary)],check=True)

    def test_recording_reads_every_active_attack_slot_and_stops_on_invalid_lease(self):
        traversal = section('src/game_reader/queries/battle_details.rs',
                            'unsafe fn capture_attack_details(', 'unsafe fn capture_attack_slot(')
        harness = r'''
extern crate self as kirby_assist_core;
mod fighters {pub mod native_states {pub mod status {
 pub const ATTACK:i32=1;pub const ATTACK_AIR:i32=10;
}}}
use std::cell::{Cell,RefCell};
thread_local!{static SLOTS:RefCell<Vec<i32>>=const{RefCell::new(Vec::new())};
 static VALID:Cell<bool>=const{Cell::new(true)};}
mod native {pub type Object=std::ffi::c_void;}
#[derive(Clone,Copy)]struct Battle{active_attacks:u16}
struct Additional{battle:Option<Battle>}
struct FighterSample{additional:Additional,status:i32,motion:u64}
struct MatchSample;
const ATTACK_CAPACITY:i32=8;
unsafe fn capture_admitted(_: &MatchSample,_:Option<i32>,_:Option<&FighterSample>,_:Option<*mut native::Object>)->bool{VALID.get()}
fn unavailable_observation(){}
unsafe fn attack_contact_mask(_: *mut native::Object){}
unsafe fn attack_status_contact_mask(_: *mut native::Object){}
unsafe fn attack_infliction_now(_: *mut native::Object,_:i32){}
unsafe fn cancel_frame(_: *mut native::Object,_:u64,_:bool){}
unsafe fn capture_attack_slot(_: &MatchSample,_:*mut native::Object,_:&FighterSample,slot:i32,_:Option<u16>){
 SLOTS.with(|slots|slots.borrow_mut().push(slot));
}
TRAVERSAL
#[test]fn captures_all_active_slots_on_each_observation(){unsafe{
 for mask in [0,1,0b10010101,255]{
  let fighter=FighterSample{additional:Additional{battle:Some(Battle{active_attacks:mask})},status:1,motion:1};
  SLOTS.with(|slots|slots.borrow_mut().clear());
  capture_attack_details(&MatchSample,std::ptr::null_mut(),&fighter);
  assert_eq!(SLOTS.with(|slots|slots.borrow().clone()),(0..8).filter(|slot|mask&(1<<slot)!=0).collect::<Vec<_>>());
 }
}}
#[test]fn invalid_lease_does_not_read_slots(){unsafe{
 VALID.set(false);SLOTS.with(|slots|slots.borrow_mut().clear());
 let fighter=FighterSample{additional:Additional{battle:Some(Battle{active_attacks:255})},status:1,motion:0};
 capture_attack_details(&MatchSample,std::ptr::null_mut(),&fighter);
 assert!(SLOTS.with(|slots|slots.borrow().is_empty()));
}}
'''.replace('TRAVERSAL', traversal)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-slot-capture-') as directory:
            source = Path(directory) / 'slots.rs'
            binary = Path(directory) / 'slots-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_capture_budget_bounds_reads_and_preserves_nested_windows(self):
        budget = section('src/game_reader/queries.rs', '#[derive(Clone, Copy, Default)]\nstruct CaptureBudget', '#[derive(Clone, Copy)]\nstruct CopiedAttackEntry')
        lease = section('src/game_reader/queries.rs', 'pub(crate) struct OptionalProbeLease', '/// Prevents auxiliary native acquisition')
        limits = section('src/game_reader/queries.rs', 'pub(crate) const AUXILIARY_READ_LIMIT', 'const CAPACITY:')
        harness = r'''
use std::cell::Cell;
LIMITS_BLOCK
#[derive(Clone,Copy,PartialEq)] enum Query { RayCheck, Other }
BUDGET_BLOCK
thread_local! {static CAPTURE_BUDGET:Cell<Option<CaptureBudget>>=const{Cell::new(None)};
static OPTIONAL_PROBE:Cell<bool>=const{Cell::new(false)};
static RECORDING_CAPTURE:Cell<bool>=const{Cell::new(false)};}
LEASE_BLOCK
#[test] fn recorder_reads_do_not_consume_assistance_budgets() {
 let _capture=CaptureLease::acquire();
 RECORDING_CAPTURE.set(true);
 for _ in 0..2048 {
  assert!(acquire_read(Some(Query::RayCheck)));
  assert!(acquire_geometry(false));assert!(acquire_geometry(true));
 }
 assert_eq!(capture_metrics().reads,0);
 RECORDING_CAPTURE.set(false);
 for _ in 0..ATTACK_GEOMETRY_LIMIT {assert!(acquire_geometry(false));}
 assert!(!acquire_geometry(false));
}
#[test] fn optional_windows_preserve_capacity_and_report_incomplete_searches() {
 let _capture=CaptureLease::acquire();
 { let search=OptionalProbeLease::acquire();
   for _ in 0..(RAY_PROBE_LIMIT - REQUIRED_RAY_RESERVE) {assert!(acquire_read(Some(Query::RayCheck)));}
   assert!(!acquire_read(Some(Query::RayCheck)));assert!(!search.complete()); }
 for _ in 0..REQUIRED_RAY_RESERVE {assert!(acquire_read(Some(Query::RayCheck)));}
 assert!(!acquire_read(Some(Query::RayCheck)));
 { let search=OptionalProbeLease::acquire();
   for _ in RAY_PROBE_LIMIT..(AUXILIARY_READ_LIMIT - REQUIRED_READ_RESERVE) {
    assert!(acquire_read(Some(Query::Other)));
   }
   assert!(!acquire_read(Some(Query::Other)));assert!(!search.complete()); }
 for _ in 0..REQUIRED_READ_RESERVE {assert!(acquire_read(Some(Query::Other)));}
 assert!(!acquire_read(Some(Query::Other)));
 assert!(!OPTIONAL_PROBE.with(Cell::get));
}
#[test] fn bounded_scalar_and_ray_windows() {
 let _lease=CaptureLease::acquire();
 for _ in 0..RAY_PROBE_LIMIT {assert!(acquire_read(Some(Query::RayCheck)));}
 assert!(!acquire_read(Some(Query::RayCheck)));
 for _ in RAY_PROBE_LIMIT..AUXILIARY_READ_LIMIT {assert!(acquire_read(Some(Query::Other)));}
 assert!(!acquire_read(Some(Query::Other)));
 assert!(!acquire_geometry(false));
}
#[test] fn nested_windows_restore_parent_budget_and_unwind() {
 let _outer=CaptureLease::acquire();
 for _ in 0..ATTACK_GEOMETRY_LIMIT {assert!(acquire_geometry(false));}
 assert!(!acquire_geometry(false));
 {let _inner=CaptureLease::acquire();assert!(acquire_geometry(false));}
 assert!(!acquire_geometry(false));
 let _=std::panic::catch_unwind(||{let _inner=CaptureLease::acquire();panic!("unwind");});
 assert!(!acquire_geometry(false));
 for _ in 0..JOINT_PROBE_LIMIT {assert!(acquire_geometry(true));}
 assert!(!acquire_geometry(true));
}
'''.replace('LIMITS_BLOCK',limits).replace('BUDGET_BLOCK',budget).replace('LEASE_BLOCK',lease)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-capture-budget-') as directory:
            source=Path(directory)/'budget.rs'; binary=Path(directory)/'budget-tests'
            source.write_text(harness)
            subprocess.run(['rustc','--edition=2021','--test',str(source),'-o',str(binary)],check=True)
            subprocess.run([str(binary)],check=True)

    def test_snapshot_evaluation_seals_native_queries_and_restores_nested_phase(self):
        lease = section('src/game_reader/queries.rs', 'pub(crate) struct SnapshotOnlyLease', 'pub(super) fn clear()')
        permit = section('src/game_reader/queries.rs', 'fn permit()', 'unsafe fn scalar(')
        harness = r'''
use std::cell::Cell;
use std::time::Instant;
thread_local! { static SNAPSHOT_ONLY: Cell<bool> = const { Cell::new(false) };
 static READS: Cell<usize> = const { Cell::new(0) }; }
mod reader { pub fn query_stamp()->Option<(u64,u64,super::Instant,u32)> {
 super::READS.with(|n| n.set(n.get()+1)); Some((1,1,super::Instant::now(),1)) } }
LEASE
PERMIT
#[test] fn snapshot_phase_rejects_acquisition_before_native_validation() {
 assert!(permit().is_some()); READS.with(|n| n.set(0));
 { let _outer=SnapshotOnlyLease::acquire(); assert!(permit().is_none());
   { let _inner=SnapshotOnlyLease::acquire(); assert!(permit().is_none()); }
   assert!(permit().is_none()); }
 READS.with(|n| assert_eq!(n.get(),0)); assert!(permit().is_some());
 let _=std::panic::catch_unwind(|| {let _lease=SnapshotOnlyLease::acquire();panic!("unwind");});
 assert!(permit().is_some());
}
'''.replace('LEASE', lease).replace('PERMIT', permit)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-snapshot-seal-') as directory:
            source=Path(directory)/'seal.rs'; binary=Path(directory)/'seal-tests'
            source.write_text(harness)
            subprocess.run(['rustc','--edition=2021','--test',str(source),'-o',str(binary)],check=True)
            subprocess.run([str(binary)],check=True)

    def test_late_menu_registration_recovers_optional_host_context(self):
        body = section('src/live/settings_menu/menu.rs', 'unsafe fn refresh_context()', 'pub(super) fn set_battle_active')
        harness = r'''
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};
static CONTEXT: AtomicPtr<u64> = AtomicPtr::new(std::ptr::null_mut());
static CONTEXT_GETTER: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static mut HOST: u64 = 1;
static READY: AtomicUsize = AtomicUsize::new(0);
unsafe extern "C" fn getter() -> *mut u64 {
 CALLS.fetch_add(1, Ordering::Relaxed);
 if READY.load(Ordering::Relaxed) == 0 { std::ptr::null_mut() } else { &raw mut HOST }
}
BODY
#[test] fn optional_context_fallback_is_guarded_and_retried() { unsafe {
 assert!(refresh_context().is_null()); assert_eq!(CALLS.load(Ordering::Relaxed),0);
 CONTEXT_GETTER.store(getter as *const () as usize,Ordering::Release);
 assert!(refresh_context().is_null());
 READY.store(1,Ordering::Relaxed); assert_eq!(refresh_context(),&raw mut HOST);
 let calls=CALLS.load(Ordering::Relaxed);assert_eq!(refresh_context(),&raw mut HOST);
 assert_eq!(CALLS.load(Ordering::Relaxed),calls);
 CONTEXT_GETTER.store(0,Ordering::Release);assert_eq!(refresh_context(),&raw mut HOST);
}}
'''.replace('BODY', body)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-menu-context-') as directory:
            source = Path(directory) / 'context.rs'
            binary = Path(directory) / 'context-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_shared_startup_registers_only_after_configuration_and_resolution(self):
        startup = section('src/live.rs', 'pub fn install() {', 'fn diagnose_passive_hook_on_nro(')
        harness = r'''
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
static MASTER_IN_MATCH: AtomicBool = AtomicBool::new(false);
static PHASE: AtomicUsize = AtomicUsize::new(0);
static FAILURE: AtomicUsize = AtomicUsize::new(0);
static MAPPING_OFFSET: AtomicUsize = AtomicUsize::new(0);
struct Controls { enabled: bool }
struct Config { controls: Controls, battle_log_enabled: bool }
static CONFIG: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
fn startup_systems(_: &Config) -> (bool,bool,bool,bool,bool) {
 let menu_only = FAILURE.load(Ordering::Relaxed) == 3;
 (!menu_only, true, false, false, false)
}
fn initialize_configuration() -> Result<(), String> {
 assert_eq!(PHASE.swap(1, Ordering::Relaxed), 0);
 if FAILURE.load(Ordering::Relaxed) == 1 { return Err("config".into()); }
 CONFIG.set(Config { controls: Controls { enabled: true }, battle_log_enabled: false }).ok();
 Ok(())
}
unsafe fn resolve_battle_startup() -> Result<(), &'static str> {
 assert_eq!(PHASE.swap(2, Ordering::Relaxed), 1);
 if FAILURE.load(Ordering::Relaxed) == 2 { return Err("resolution"); }
 MAPPING_OFFSET.store(4, Ordering::Release); Ok(())
}
fn diagnose_passive_hook_on_nro(_: ()) {}
mod skyline { pub mod nro { pub fn add_hook(_: fn(())) -> Result<(), String> {
 use super::super::{PHASE, FAILURE, Ordering};
 let prior = if FAILURE.load(Ordering::Relaxed) == 3 { 1 } else { 2 };
 assert_eq!(PHASE.swap(3, Ordering::Relaxed), prior); Ok(())
} } }
STARTUP
fn main() {
 let failure = std::env::args().nth(1).unwrap().parse().unwrap();
 FAILURE.store(failure, Ordering::Relaxed); install();
 assert_eq!(PHASE.load(Ordering::Relaxed), if failure == 1 { 1 } else { 3 });
}
'''.replace('STARTUP', startup)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-shared-startup-') as directory:
            source = Path(directory) / 'startup.rs'
            binary = Path(directory) / 'startup-tests'
            source.write_text(harness)
            for diagnostic in [False, True]:
                command = ['rustc', '--edition=2021']
                if diagnostic:
                    command += ['--cfg', 'feature="diagnostic"']
                subprocess.run(command + [str(source), '-o', str(binary)], check=True)
                for failure in range(4):
                    subprocess.run([str(binary), str(failure)], check=True, capture_output=True)

    def test_diagnostic_flags_install_independently_after_common(self):
        self.check_startup_systems(True)

    def test_standard_uses_shared_startup_with_all_systems_enabled(self):
        self.check_startup_systems(False)

    def check_startup_systems(self, diagnostic):
        gate = section('src/live.rs', 'fn passive_execution()', '// Overlay physical')
        callback = section('src/live.rs', 'fn diagnose_passive_hook_on_nro(', '// Standard uses the same runtime gate')
        callback = callback.replace('skyline::install_hook!(observe_commands);', 'HOOKS.fetch_add(1, Ordering::Relaxed);')
        systems = section('src/live.rs', 'fn startup_systems(', 'fn install_selected_systems(')
        installers = 'fn install_selected_systems(' + (ROOT / 'src/live.rs').read_text().split('fn install_selected_systems(', 1)[1]
        attack = section('src/live.rs', 'unsafe fn install_attack_tracking(assist: bool)', 'use game::game_command_flags;')
        harness = r"""
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
static DIAGNOSTIC_LIVE_EXECUTION: AtomicBool = AtomicBool::new(false);
static HOOKS: AtomicUsize = AtomicUsize::new(0);
static MAPPERS: AtomicUsize = AtomicUsize::new(0);
unsafe fn install_mapper_if_ready(){MAPPERS.fetch_add(1,Ordering::Relaxed);}
static MAPPING_OFFSET: AtomicUsize = AtomicUsize::new(0);
static MENU: AtomicUsize = AtomicUsize::new(0);
static MASTER: AtomicUsize = AtomicUsize::new(0);
static RECORD: AtomicUsize = AtomicUsize::new(0);
static ATTACK: AtomicUsize = AtomicUsize::new(0);
struct Controls { enabled: bool }
struct Config { controls: Controls, diagnostic_assistance_enabled:bool, diagnostic_menu_enabled:bool, diagnostic_master_switch_enabled:bool, diagnostic_recording_enabled:bool, diagnostic_attack_tracking_enabled:bool, battle_log_enabled:bool, battle_log_max_mib:u32, battle_log_detail_stride:u32, diagnostic_collision_stride:u32, battle_log_stream_enabled:bool }
static CONFIG:std::sync::OnceLock<Config>=std::sync::OnceLock::new();
mod skyline {pub mod nro {pub struct NroInfo<'a>{pub name:&'a str}}}
mod settings_menu {pub fn install(){super::MENU.fetch_add(1,super::Ordering::Relaxed);}}
mod master_switch {pub fn install(){super::MASTER.fetch_add(1,super::Ordering::Relaxed);}}
mod attack_sources {pub unsafe fn install(_:bool){super::ATTACK.fetch_add(1,super::Ordering::Relaxed);}}
mod game {pub fn configure_collisions(stride:u32){assert_eq!(stride,1);} pub fn init_collision_readers(){} pub mod hurtboxes {pub fn init(){}} pub mod scene {pub fn init(){}} pub fn init_counter(){} pub fn configure_recording(stride:u32,stream:bool){assert_eq!(stride,60);assert!(!stream);} pub fn install_recorder(enabled:bool,max:u32){assert!(enabled);assert_eq!(max,7);super::RECORD.fetch_add(1,super::Ordering::Relaxed);}}
GATE
SYSTEMS
INSTALLERS
ATTACK_INSTALLER
CALLBACK
fn main(){
 let bits:usize=std::env::args().nth(1).unwrap().parse().unwrap();
 let flag=|n:usize|bits&(1usize<<n)!=0;
 let enabled=|n:usize|!cfg!(feature="diagnostic") || flag(n);
 let battle_ready = enabled(0) || enabled(3);
 MAPPING_OFFSET.store(usize::from(battle_ready) * 4, Ordering::Release);
 CONFIG.set(Config{controls: Controls { enabled: true }, diagnostic_assistance_enabled:flag(0),diagnostic_menu_enabled:flag(1),diagnostic_master_switch_enabled:flag(2),diagnostic_recording_enabled:flag(3),diagnostic_attack_tracking_enabled:flag(4),battle_log_enabled:true,battle_log_max_mib:7,battle_log_detail_stride:60,diagnostic_collision_stride:1,battle_log_stream_enabled:false}).ok();
 assert!(passive_execution());
 diagnose_passive_hook_on_nro(&skyline::nro::NroInfo{name:"item"});assert_eq!(HOOKS.load(Ordering::Relaxed),0);
 diagnose_passive_hook_on_nro(&skyline::nro::NroInfo{name:"common"});assert_eq!(passive_execution(),!enabled(0));
 diagnose_passive_hook_on_nro(&skyline::nro::NroInfo{name:"common"});assert_eq!(HOOKS.load(Ordering::Relaxed),usize::from(battle_ready));
 assert_eq!(MAPPERS.load(Ordering::Relaxed),usize::from(battle_ready));
 assert_eq!(ATTACK.load(Ordering::Relaxed),usize::from(!battle_ready && enabled(4)));
 for (i,counter) in [(1,&MENU),(2,&MASTER),(3,&RECORD)]{assert_eq!(counter.load(Ordering::Relaxed),usize::from(enabled(i)));}
}
""".replace('GATE', gate).replace('SYSTEMS', systems).replace('INSTALLERS', installers).replace('ATTACK_INSTALLER', attack).replace('CALLBACK', callback)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-diagnostic-flags-') as directory:
            source = Path(directory) / 'flags.rs'
            binary = Path(directory) / 'flags'
            source.write_text(harness)
            command = ['rustc', '--edition=2021']
            if diagnostic:
                command += ['--cfg', 'feature="diagnostic"']
            subprocess.run(command + [str(source), '-o', str(binary)], check=True)
            for bits in range(32):
                subprocess.run([str(binary), str(bits)], check=True, capture_output=True)

    def test_spacing_guard_retains_threat_while_spacing_is_held(self):
        threat = section('src/game_reader/acquisition/collection.rs',
                         'shield_threat: !airborne', ',\n').split(': ', 1)[1]
        selection = section('src/game_reader/acquisition/decisions.rs',
                            '    let guard_eligible = defense_eligible', '    state.survival.autopilot_guarding =')
        harness = '''
struct Threat(bool);
impl Threat { fn imminent(&self, _: f32) -> bool { self.0 } }
struct Settings { sequence_input_delay: f32 }
struct Own { configured: Settings }
struct Capture { own: Own }
struct Owner(bool);
impl Owner { fn set_guard_threat(&mut self, value: bool) { self.0 = value } }
struct Delivery { action_owner: Owner }
struct State { delivery: Delivery }
fn guard(situation: Option<i32>, guard_threat: bool, guard_ready: bool) -> bool {
 let capture = Capture { own: Own { configured: Settings { sequence_input_delay: 0. } } };
 if let Some(situation) = situation {
  let airborne = situation == 1;
  let ground_threat = Threat(guard_threat);
  assert_eq!(THREAT, situation == 0 && guard_threat);
 }
 let mut state = State { delivery: Delivery { action_owner: Owner(false) } };
 let defense_eligible = true;
 SELECTION
 state.delivery.action_owner.0
}
#[test] fn held_spacing_does_not_erase_guard_threat() {
 for situation in [None, Some(0), Some(1)] {
  assert!(guard(situation, true, true));
  assert!(!guard(situation, false, true));
  assert!(!guard(situation, true, false));
 }
}
'''.replace('THREAT', threat).replace('SELECTION', selection)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-spacing-guard-') as directory:
            source = Path(directory) / 'guard.rs'
            binary = Path(directory) / 'guard-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_spacing_keeps_threat_scan_without_enabling_guard_readiness(self):
        armed = section('src/game_reader/acquisition/collection.rs',
                        '        let guard_armed =', '        if guard_armed {')
        ready = section('src/game_reader/acquisition/collection.rs',
                        '            guard_ready =', '            guard_assessment =')
        for original, local in [('needs.', ''), ('capture.tech_obs.derived.clatter', 'clatter'),
                                ('pose.stopped', 'stopped'), ('capture.fighter_kind', 'fighter_kind'),
                                ('capture.reads', 'reads'), ('capture.object', 'object')]:
            armed = armed.replace(original, local)
            ready = ready.replace(original, local)
        harness = r'''
mod kirby_assist_core { pub mod fighters { pub mod native_states {
 pub const GUARD_ON: i32 = 1; pub const GUARD: i32 = 2; pub const GUARD_DAMAGE: i32 = 3;
 pub mod situation { pub const GROUND: i32 = 0; }
 pub mod transition_terms { pub const CONT_GUARD_ON: i32 = 0; }
 pub fn fighter_sequence_interrupted(_: i32, _: i32) -> bool { false }
} } pub mod shared { pub mod controller { pub mod action_owner {
 pub fn native_grab_active(_: i32) -> bool { false }
} } } }
use kirby_assist_core::fighters::native_states::{self,situation,transition_terms};
fn shielding(_:i32)->bool{false}
mod game { pub fn transition_enabled(_: (), _: i32) -> bool { true } }
struct Reads; impl Reads { fn capture_link(&self, _: ()) -> bool { false } }
struct Assessment { situation: i32, status: i32 }
fn collect(observe_spacing: bool, observe_guard: bool) -> (bool, bool) {
 let (file_ledge_timeline, clatter, stopped) = (false, false, false);
 let fighter_kind = 0; let assessment = Assessment { situation: 0, status: 0 };
 let object = (); let reads = Reads; let mut guard_ready;
 ARMED
 READY
 (guard_armed, guard_ready)
}
#[test] fn spacing_and_shield_demands_are_independent() {
 assert_eq!(collect(false, false), (false, false));
 assert_eq!(collect(true, false), (true, false));
 assert_eq!(collect(false, true), (true, true));
 assert_eq!(collect(true, true), (true, true));
}
'''.replace('ARMED', armed).replace('READY', ready)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-spacing-demand-') as directory:
            source = Path(directory) / 'demand.rs'
            binary = Path(directory) / 'demand-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_inactive_defense_skips_counter_pose_and_di_geometry_reads(self):
        collection = (ROOT / 'src/game_reader/acquisition/collection.rs').read_text()
        start = collection.index('counter_attacker_poses: if ')
        end = collection.index('        spacing_observation,', start)
        poses = collection[start:end].replace('counter_attacker_poses: ', 'let poses = ', 1)
        poses = poses.rstrip().removesuffix(',') + ';'
        damage = section('src/game_reader/acquisition/collection.rs',
                         '    let sdi_enabled =', '    DamageFacts {')
        counter = collection[collection.index('unsafe fn collect_counter('):].split('\n}', 1)[0] + '\n}'
        harness = r'''
use std::cell::Cell;
thread_local! { static POSES: Cell<usize> = const { Cell::new(0) };
 static GEOMETRY: Cell<usize> = const { Cell::new(0) }; }
struct Policy { counter_allowed: bool, counter_config: Option<()>, damage_geometry: Option<()> }
struct Derived { clatter: bool, damage_stop: bool }
struct Facts { derived: Derived }
struct Config { auto_sdi: bool }
struct CaptureContext {
 policy: Policy, reads: (), object: (), object_id: u32, fighter_kind: i32,
 tech_obs: Facts, own: Facts, config: Config,
}
type CounterObservation = ();
mod counter {
 pub type AttackerPoses = [Option<()>;16];
 pub fn observe_tracked(_: (), _: (), _: u32, _:i32, config:Option<()>, allowed:bool,
                        poses:&mut AttackerPoses) -> Option<()> {
  config.filter(|_|allowed)?;
  super::POSES.with(|n| n.set(n.get() + 1));
  poses[0]=Some(());
  Some(())
 }
}
COUNTER_BLOCK
struct Sdi { remaining: u64, damage_percent: f32 }
mod damage { pub fn observe(_: (), _: (), _:super::Sdi, _: Option<()>, di: bool)
 -> (Option<()>, Option<()>, Option<()>) {
 super::GEOMETRY.with(|n| n.set(n.get() + 1)); (Some(()), Some(()), di.then_some(())) } }
fn collect(held: bool, configured: bool, clatter: bool, di: bool, sdi: bool, percent: f32) {
 let capture = CaptureContext {
  policy:Policy{counter_allowed:held,counter_config:configured.then_some(()),damage_geometry:None},
  reads:(), object:(), object_id:1, fighter_kind:1, config:Config{auto_sdi:sdi},
  tech_obs:Facts{derived:Derived{clatter,damage_stop:false}},
  own:Facts{derived:Derived{clatter:false,damage_stop:true}},
 };
 let mut poses = [None; 16];
 let counter_observation = unsafe { collect_counter(&capture, &mut poses) };
 POSES_BLOCK
 assert_eq!(poses[0].is_some(),held && configured && !clatter);
 let di_context = di.then_some(());
 let launch_window = Some(2);
 let sdi_context = Sdi { remaining: 4, damage_percent: percent };
 DAMAGE_BLOCK
 assert_eq!(damage_geometry.is_some(), di || sdi_enabled);
 assert_eq!(damage_safety.is_some(), di || sdi_enabled);
 assert_eq!(damage_trajectory.is_some(), di);
}
#[test] fn inactive_modes_skip_scans_but_active_modes_keep_them() {
 for bits in 0..32 {
  let (held,configured,clatter,di,sdi)=(bits&1!=0,bits&2!=0,bits&4!=0,bits&8!=0,bits&16!=0);
  for percent in [0., 60., 60.01, f32::NAN] {
   POSES.with(|n| n.set(0)); GEOMETRY.with(|n| n.set(0));
   collect(held,configured,clatter,di,sdi,percent);
   POSES.with(|n| assert_eq!(n.get(), usize::from(held && configured && !clatter)));
   GEOMETRY.with(|n| assert_eq!(n.get(), usize::from(di || (sdi && (0.0..=60.0).contains(&percent)))));
  }
 }
}
'''.replace('COUNTER_BLOCK',counter).replace('POSES_BLOCK', poses).replace('DAMAGE_BLOCK', damage)
        with project_harness_directory('defense-demand') as directory:
            source = Path(directory) / 'demand.rs'
            binary = Path(directory) / 'demand-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_sdi_mapper_uses_safety_without_di_trajectory(self):
        body = section('src/live/mapper/manual_tools.rs',
                       'pub(super) fn sample_damage_sticks(',
                       '/// Samples the Turbo t-bag')
        harness = r'''
#[derive(Clone,Copy)]struct Settings{enabled:bool}
struct Config{auto_di:Settings,auto_sdi:bool}
#[derive(Clone,Copy)]struct Context;
#[derive(Clone,Copy)]struct Trajectory{position:[f32;2],blast:()}
impl Trajectory{fn valid(&self)->bool{true}}
mod kirby_assist_core{pub mod config{pub const AUTO_DAMAGE_STICK_ENABLED:bool=true;}
 pub mod shared{pub mod survival{pub mod auto_di{pub(crate) use crate::Settings;}}}}
#[derive(Default)]struct Di;
impl Di{fn sample_exclusive_with_trajectory(&mut self,_:Settings,_:Context,_:Option<Trajectory>)->Option<[f32;2]>{None}}
#[derive(Default)]struct SdiState;
impl SdiState{fn sample_exclusive_with_previous(&mut self,_:bool,_:Context,safety:Option<([f32;2],())>,_: [f32;2])->Option<[f32;2]>{safety.map(|_|[1.,0.])}}
struct Menu;impl Menu{fn damage_sticks(&self,_:i32,defaults:[bool;2])->[bool;2]{defaults}}
struct Presentation{settings_menu:Option<Menu>}
struct Route{fighter_kind:Option<i32>}
#[derive(Default)]struct Tech{press:bool,owns_guard:bool}
#[derive(Default)]struct Survival{sdi_context:Option<Context>,di_context:Option<Context>,damage_trajectory:Option<Trajectory>,damage_safety:Option<([f32;2],())>,di:Option<Di>,sdi:Option<SdiState>,tech_output:Tech}
struct Delivery{last_mapped_stick:Option<[f32;2]>}
struct State{presentation:Presentation,session_route:Route,survival:Survival,delivery:Delivery}
struct DamageStickSample{di_stick:Option<[f32;2]>,sdi_stick:Option<[f32;2]>,damage_stick:Option<[f32;2]>}
BODY
#[test]fn sdi_without_di_and_disabled_or_losing_modes(){
 let mut state=State{presentation:Presentation{settings_menu:None},session_route:Route{fighter_kind:None},survival:Survival{sdi_context:Some(Context),damage_safety:Some(([0.;2],())),..Default::default()},delivery:Delivery{last_mapped_stick:None}};
 let mut config=Config{auto_di:Settings{enabled:false},auto_sdi:true};
 assert_eq!(sample_damage_sticks(&mut state,&config,true,true,None,[0.;2]).damage_stick,Some([1.,0.]));
 for (manual,fresh,mash,tech) in [(false,true,None,false),(true,false,None,false),(true,true,Some([0.;2]),false),(true,true,None,true)]{
 state.survival.tech_output.press=tech;
 assert!(sample_damage_sticks(&mut state,&config,manual,fresh,mash,[0.;2]).sdi_stick.is_none());}
 state.survival.tech_output.press=false;config.auto_sdi=false;
 assert!(sample_damage_sticks(&mut state,&config,true,true,None,[0.;2]).damage_stick.is_none());
 config.auto_sdi=true;state.survival.damage_safety=None;
 assert!(sample_damage_sticks(&mut state,&config,true,true,None,[0.;2]).damage_stick.is_none());
}
'''.replace('BODY', body.replace('pub(super) fn', 'fn'))
        with project_harness_directory('sdi-mapper') as directory:
            source = directory / 'mapper.rs'
            binary = directory / 'mapper-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_attack_scans_and_physical_capture_admission(self):
        for path in ['reader.rs', 'objects.rs']:
            source = (ROOT / 'src/game_reader' / path).read_text()
            self.assertIn('0..super::sampling::ATTACK_CAPACITY', source)
        hitboxes = (ROOT / 'src/game_reader/adapters/hitboxes.rs').read_text()
        self.assertIn('while self.slot < 8', hitboxes)
        self.assertIn('game::copied_attack_geometry(', hitboxes)
        capture = section('src/game_reader/controller_capture.rs', 'pub(crate) unsafe fn begin(', 'pub(crate) fn mapped_state(')
        mapper = section('src/live.rs', 'unsafe fn map_controls(', 'fn assist_report(')
        self.assertLess(mapper.index('recording_pulse(true'), mapper.index('controller_capture::begin('))
        self.assertLess(capture.index('recording_packet_fence()'), capture.index('local_controller('))
        self.assertLess(capture.index('connected('), capture.index('trace(controller)'))
        reflection = section('src/game_reader/adapters/defense.rs',
                             'let speed = information.velocity;', 'let candidate = policy::predict_with_air(')
        self.assertIn('game::attack_capabilities(&data)', reflection)
        self.assertIn('scan_incomplete = true;', reflection)
        self.assertNotIn('data.reflectable', reflection)
        self.assertNotIn('data.absorbable', reflection)

    def test_observation_hooks_do_not_block_or_rescan_shared_roster(self):
        import re
        paths = ['mod.rs', 'admission.rs', 'snapshot.rs',
                 'collection.rs',
                 '../reads/opponents.rs']
        for path in paths:
            text = (ROOT / 'src/game_reader/acquisition' / path).read_text()
            self.assertIsNone(re.search(r'STATE\s*\.lock\(\)', text), path)
        admission = section('src/game_reader/acquisition/admission.rs',
                            '    let needs_roster =', '/// Begins a full observation')
        self.assertNotIn('fighter_ids()', admission)
        self.assertIn('game::with_current(|sample, now| sample.combat_roster(now)).flatten()', admission)
        self.assertIn('if publication.is_current(&state)', admission)
        query = (ROOT / 'src/game_reader/queries.rs').read_text()
        self.assertIn('#[cfg(test)]\npub(crate) unsafe fn capture_battle_facts(', query)
        details = (ROOT / 'src/game_reader/queries/battle_details.rs').read_text()
        self.assertIn('capture_admitted(sample, None, Some(fighter)', details)
        self.assertIn('effective_button_on(', details)
        geometry = (ROOT / 'src/game_reader/queries/geometry.rs').read_text()
        self.assertIn('pub(super) fn record_unavailable_indexed_collision_details', geometry)
        self.assertIn('super::record_unavailable_indexed_collision_details(fighter.id, sample.update)', details)

    def test_battle_floats_share_baseline_and_only_objects_use_native_fallback(self):
        readers = section('src/game_reader/reader.rs', 'macro_rules! battle_float',
                          'pub unsafe fn hitstop_remaining')
        harness = r'''
use std::{cell::Cell,time::Instant};
thread_local!{static ID:Cell<Option<u32>>=const{Cell::new(Some(1))};
 static HAS_BATTLE:Cell<bool>=const{Cell::new(true)};static READS:Cell<u32>=const{Cell::new(0)};}
mod native{pub type Object=std::ffi::c_void;}
#[derive(Clone,Copy)]struct Battle{position_z:f32,scale:f32,motion_end:f32}
struct Additional{battle:Option<Battle>}struct Fighter{additional:Additional}struct Sample;
impl Sample{fn fighter(&self,_:u32,_:Instant)->Option<Fighter>{Some(Fighter{additional:Additional{battle:
 HAS_BATTLE.get().then_some(Battle{position_z:2.,scale:1.5,motion_end:40.})}})}}
mod queries{use super::*;pub unsafe fn admitted_object(_: *mut native::Object)->Option<u32>{ID.get()}
 pub unsafe fn pos_z(_: *mut native::Object)->f32{READS.set(READS.get()+1);9.}
 pub unsafe fn scale(o:*mut native::Object)->f32{pos_z(o)}
 pub unsafe fn motion_end_frame(o:*mut native::Object)->f32{pos_z(o)}}
mod cached{use super::*;fn current_fighter(id:u32)->Option<Fighter>{Sample.fighter(id,Instant::now())}fn unavailable(){}fn count(_: &str,_:bool){}
 READERS }
#[test]fn baseline_values_do_not_call_native_getters(){
 ID.set(Some(1));HAS_BATTLE.set(true);READS.set(0);unsafe{
 assert_eq!(cached::pos_z(std::ptr::null_mut()),2.);assert_eq!(cached::scale(std::ptr::null_mut()),1.5);
 assert_eq!(cached::motion_end_frame(std::ptr::null_mut()),40.);}assert_eq!(READS.get(),0);}
#[test]fn missing_fighter_facts_are_not_resampled(){
 ID.set(Some(1));HAS_BATTLE.set(false);READS.set(0);unsafe{assert!(cached::scale(std::ptr::null_mut()).is_nan());}
 assert_eq!(READS.get(),0);}
#[test]fn admitted_weapon_retains_native_fallback(){
 ID.set(Some(0x10000001));READS.set(0);unsafe{assert_eq!(cached::pos_z(std::ptr::null_mut()),9.);}assert_eq!(READS.get(),1);}
'''.replace('READERS', readers)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-shared-reader-') as directory:
            source = Path(directory) / 'shared.rs'
            binary = Path(directory) / 'shared-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_mapper_polls_capture_fresh_baselines_and_enrich_current_sample_once(self):
        mapper = section('src/game_reader/reader.rs',
                         'pub(crate) unsafe fn sample_mapper(', '/// Re-establishes')
        self.assertLess(mapper.index('reader.read(Some(index))'), mapper.index('borrow_mut().publish('))
        self.assertLess(mapper.index('observations::valid_local_route'), mapper.index('borrow_mut().publish('))
        enrich = section('src/game_reader/recorder.rs', 'pub(crate) fn enrich(', 'pub fn ended(')
        self.assertGreater(enrich.index('buffer.details_attached'), enrich.index('packets.drain('))
        self.assertIn('enrich_state(&mut state', enrich)
        self.assertLess(enrich.index('buffer.generation() != Some(sample.generation)'),
                        enrich.index('packets.drain('))
        self.assertIn('buffer.note_geometry_loss(sample.generation, geometry_coverage)', enrich)

    def test_ko_samples_skip_native_stock_reads_and_mapper_skips_extra_capture(self):
        mapper = (ROOT / 'src/game_reader/controller_capture.rs').read_text().split('impl Drop for RecordingLease', 1)[1]
        self.assertNotIn('capture_battle_facts(', mapper)
        self.assertIn('super::local_packet(', mapper)
        recording = section('src/game_reader/battle_capture.rs', 'pub(crate) unsafe fn pulse(', 'pub(super) unsafe fn current(')
        self.assertLess(recording.index('capture_recording_details('), recording.index('queries::finish(sample)'))
        fields = section('src/game_reader/reader.rs', 'pub(crate) unsafe fn recording_fields(', '/// Equal motion frames')
        self.assertLess(fields.index('!fighter.has_combat_state()'), fields.index('fighter_stock_count('))

    def test_collision_pacing_is_independent_of_scalar_capture(self):
        config = section('src/game_reader/mod.rs', 'static DETAIL_STRIDE:', 'pub(crate) use battle_capture::')
        # Exercise the production getter in this standalone host harness.
        config = config.replace('#[cfg(not(test))]\npub(crate) fn collision_stride', 'pub(crate) fn collision_stride')
        schedule = section('src/game_reader/recording.rs', 'pub(crate) fn detail_due(', '\n}') + '\n}'
        harness = 'mod recorder {pub fn configure_stream(_:bool){}}\n' + config + schedule + r'''
#[test]fn independent(){
 configure_recording(60,false);configure_collisions(1);
 assert!(detail_due(2,collision_stride()));assert!(!detail_due(2,detail_stride()));
 configure_collisions(0);assert_eq!(collision_stride(),1);
}
'''
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-pacing-test-') as directory:
            source = Path(directory) / 'pacing.rs'
            binary = Path(directory) / 'pacing-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_active_item_enumeration_rejects_partial_and_duplicate_results(self):
        source = (ROOT / 'src/game_reader/items.rs').read_text()
        api = source[source.index('const CAPACITY:'):source.index('unsafe fn symbol(')]
        body = source[source.index('#[derive(Clone, Copy, Debug, PartialEq, Eq)]'):]
        harness = r'''
use std::sync::OnceLock;
mod native {pub struct Object;pub fn object_pointer_aligned(p:*mut Object)->bool{!p.is_null()&&(p as usize)%8==0}
 pub unsafe fn battle_object_id(p:*mut Object)->u32{if crate::DUP.load(std::sync::atomic::Ordering::Relaxed){0x40000000}else{0x40000000+(p as u32-0x20000)/8}}
 pub unsafe fn is_active(_:u32)->bool{!crate::DESPAWN.load(std::sync::atomic::Ordering::Relaxed)}
 pub unsafe fn module_accessor(id:u32)->*mut Object{(0x20000+(id-0x40000000)as usize*8)as *mut Object}}
mod memory {pub fn readable(_:usize,_:usize)->bool{true}pub unsafe fn copy(_:usize,out:&mut[u8])->bool{out.copy_from_slice(&0x10000usize.to_le_bytes());true}}
static COUNT:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(2);
static DUP:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
static DESPAWN:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
static TRIGGER:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
static ACCESS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
unsafe extern "C" fn count(_: *const native::Object)->usize{COUNT.load(std::sync::atomic::Ordering::Relaxed)}
unsafe extern "C" fn item(_: *const native::Object,index:u64)->*const native::Object{(0x20000+index as usize*8)as *const native::Object}
unsafe extern "C" fn accessor(item:*const native::Object)->u64{
 if TRIGGER.load(std::sync::atomic::Ordering::Relaxed)&&ACCESS.fetch_add(1,std::sync::atomic::Ordering::Relaxed)==1{
 DESPAWN.store(true,std::sync::atomic::Ordering::Relaxed);}item as u64}
''' + api + body + r'''
#[test]fn enumeration(){
 API.set(Api{slot:0x10000,count,item,accessor}).ok();
 unsafe {let ids=collect().unwrap();assert_eq!(ids[..2],[Some(0x40000000),Some(0x40000001)]);
 DUP.store(true,std::sync::atomic::Ordering::Relaxed);assert_eq!(collect().err(),Some(ReadError::InvalidIdentity));
 COUNT.store(33,std::sync::atomic::Ordering::Relaxed);assert_eq!(collect().err(),Some(ReadError::Capacity));
 COUNT.store(2,std::sync::atomic::Ordering::Relaxed);DUP.store(false,std::sync::atomic::Ordering::Relaxed);
 TRIGGER.store(true,std::sync::atomic::Ordering::Relaxed);assert_eq!(collect().err(),Some(ReadError::Changed));}
}
'''
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-items-test-') as directory:
            path = Path(directory) / 'items.rs'
            binary = Path(directory) / 'items-tests'
            path.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(path), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_query_memory_declares_kernel_cleared_registers(self):
        code = (ROOT / 'src/game_reader/memory.rs').read_text()
        asm = code[code.index('core::arch::asm!("svc 0x6"'):]
        asm = asm[:asm.index('options(nostack)')]
        self.assertIn('inlateout("x2")', asm)
        for register in range(3, 19):
            self.assertIn(f'lateout("x{register}") _', asm)

    def capsule_reader(self, filename, end):
        # Exercise the real memory helpers and collection logic without the policy crate.
        root = ROOT / 'src/game_reader'
        code = (root / filename).read_text().split(end, 1)[0].replace('//!', '//')
        return f'#[path = "{(root / "memory.rs").as_posix()}"] mod memory;\n' + code.replace('super::memory::', 'memory::')

    def test_grab_reader_preserves_inactive_slots_and_checks_active_geometry(self):
        code = self.capsule_reader('grabs.rs', 'impl Snapshot {')
        harness = code + r'''
fn fixture(active:bool)->Vec<u8>{
 let mut m=vec![0;0x80000];
 for (a,v) in [(0x10158,0x20000usize),(0x20018,0x30000),(0x20070,0x40000),(0x40030,0x50000)]{
  m[a..a+8].copy_from_slice(&v.to_le_bytes());}
 m[0x20010..0x20018].copy_from_slice(&1u64.to_le_bytes());
 m[0x30040..0x30044].copy_from_slice(&u32::from(active).to_le_bytes());
 m[0x30030..0x30032].copy_from_slice(&123u16.to_le_bytes());m[0x30034]=3;
 for (o,v) in [(0x10,1f32),(0x14,2.),(0x18,3.),(0xa0,2.5),(0xb0,4.),(0xb4,5.),(0xb8,6.)]{
 m[0x50000+o..0x50004+o].copy_from_slice(&v.to_le_bytes());}m
}
fn read(m:&[u8],a:usize,o:&mut[u8])->bool{if let Some(s)=m.get(a..a+o.len()){o.copy_from_slice(s);true}else{false}}
#[test]fn active_and_inactive(){
 for active in [false,true]{let m=fixture(active);let s=collect(0,0x10000,&mut|a,o|read(&m,a,o)).unwrap();
 let g=s.slots[0].unwrap();assert_eq!(g.active,active);assert_eq!(g.target_status,123);assert_eq!(g.situation_mask,3);
 assert_eq!(g.geometry,active.then_some(([1.,2.,3.],[5.,7.,9.],2.5)));}
}
#[test]fn empty_snapshot_rechecks_suppression(){
 let mut m=fixture(false);m[0x20010..0x20018].copy_from_slice(&0u64.to_le_bytes());
 let mut seen=false;
 assert_eq!(collect(0,0x10000,&mut|a,o|{let ok=read(&m,a,o);if a==0x2036f {
 if seen{o[0]=1;}seen=true;}ok}).err(),Some(ReadError::Changed));
}
#[test]fn suppressed_and_changed_slots_fail_conservatively(){
 let mut m=fixture(true);m[0x2036f]=1;
 let s=collect(0,0x10000,&mut|a,o|read(&m,a,o)).unwrap();
 assert!(s.slots[0].unwrap().suppressed);assert_eq!(s.slots[0].unwrap().geometry,None);
 let m=fixture(true);let mut seen=false;
 assert_eq!(collect(0,0x10000,&mut|a,o|{let ok=read(&m,a,o);if a==0x30000 {
 if seen{o[0x40]=0;}seen=true;}ok}).err(),Some(ReadError::Changed));
}
#[test]fn rejects_bad_geometry_and_overflow(){
 let mut m=fixture(true);m[0x500a0..0x500a4].copy_from_slice(&f32::NAN.to_le_bytes());
 assert_eq!(collect(0,0x10000,&mut|a,o|read(&m,a,o)).err(),Some(ReadError::InvalidGeometry));
 let mut m=fixture(false);m[0x20010..0x20018].copy_from_slice(&17u64.to_le_bytes());
 assert_eq!(collect(0,0x10000,&mut|a,o|read(&m,a,o)).err(),Some(ReadError::InvalidLayout));
}
'''
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-grab-test-') as directory:
            source = Path(directory) / 'grabs.rs'
            binary = Path(directory) / 'grab-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_memory_mapping_rejects_overflow_and_cross_mapping_copies(self):
        code = (ROOT / 'src/game_reader/memory.rs').read_text().replace('//!', '//').replace('pub(super)', 'pub(crate)')
        harness = code + r'''
#[test]fn bounds(){
 let m=Mapping{base:0x10000,size:16,permissions:1};
 assert!(m.contains(0x10000,16));assert!(!m.contains(0xffff,1));
 assert!(!m.contains(0x10008,9));assert!(!m.contains(usize::MAX,2));
 assert!(!Mapping{base:u64::MAX,size:1,permissions:1}.contains(usize::MAX,0));
 assert_eq!(module_base(TRAINING_PREDICATE_OFFSET+0x10000),Some(0x10000));
 assert_eq!(module_base(0),None);
 assert_eq!(module_base(TRAINING_PREDICATE_OFFSET),None);
 assert_eq!(module_base(TRAINING_PREDICATE_OFFSET+1),None);
}
'''
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-memory-test-') as directory:
            source = Path(directory) / 'memory.rs'
            binary = Path(directory) / 'memory-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_guarded_hurtbox_reader_checks_capsules_bounds_and_readability(self):
        source_code = self.capsule_reader('hurtboxes.rs', 'use kirby_assist_core::')
        harness = source_code + r'''
fn fixture()->Vec<u8>{
 let mut m=vec![0;0x60000];
 m[0x100b0..0x100b8].copy_from_slice(&0x20000usize.to_le_bytes());
 m[0x20060..0x20068].copy_from_slice(&0x30000usize.to_le_bytes());
 m[0x20070..0x20078].copy_from_slice(&0x40000usize.to_le_bytes());
 m[0x20078..0x2007c].copy_from_slice(&1i32.to_le_bytes());
 m[0x30006..0x30008].copy_from_slice(&1i16.to_le_bytes());
 m[0x30020..0x30024].copy_from_slice(&2i32.to_le_bytes());
 for (o,v) in [(8,1f32),(12,2.),(16,3.),(20,4.),(24,5.),(28,6.),(32,2.5)]{
 m[0x40000+o..0x40004+o].copy_from_slice(&v.to_le_bytes());}
 m[0x40028..0x40030].copy_from_slice(&123u64.to_le_bytes());m
}
fn read(m:&[u8],a:usize,o:&mut[u8])->bool{if let Some(s)=m.get(a..a+o.len()){o.copy_from_slice(s);true}else{false}}
#[test]fn reads_complete_local_capsule_and_combined_status(){
 let m=fixture();let s=collect(7,0x10000,&mut|a,o|read(&m,a,o)).unwrap();
 assert_eq!(s.object,7);assert_eq!(s.count,1);let h=s.parts[0].unwrap();
 assert_eq!(h.start,[1.,2.,3.]);assert_eq!(h.end,[4.,5.,6.]);assert_eq!(h.radius,2.5);
 assert_eq!(h.bone,123);assert_eq!(h.effective_status,2);
}
#[test]fn preserves_every_vulnerability_combination_and_disabled_parts(){
 for part in 0i32..=3 { for whole in -1i32..=3 { for global in 0i32..=3 {
  let mut m=fixture();
  m[0x40000..0x40004].copy_from_slice(&part.to_le_bytes());
  m[0x3001c..0x30020].copy_from_slice(&whole.to_le_bytes());
  m[0x30020..0x30024].copy_from_slice(&global.to_le_bytes());
  let s=collect(7,0x10000,&mut|a,o|read(&m,a,o)).unwrap();
  assert_eq!(s.count,1);let h=s.parts[0].unwrap();
  assert_eq!(h.raw_status,part);assert_eq!(h.effective_status,part.max(whole.max(0)).max(global));
 }}}
}
#[test]fn detects_vulnerability_transition_during_snapshot(){
 let m=fixture();let mut reads=0;
 assert_eq!(collect(7,0x10000,&mut|a,o|{
  let ok=read(&m,a,o);if a==0x30000 {reads+=1;if reads==2{o[0x20]=3;}}ok
 }).err(),Some(ReadError::Changed));
}
#[test]fn rejects_unmapped_counts_nonfinite_and_changed_records(){
 let mut m=fixture();assert_eq!(collect(7,0x10000,&mut|_,_|false).err(),Some(ReadError::Unreadable));
 m[0x30006..0x30008].copy_from_slice(&65i16.to_le_bytes());
 assert_eq!(collect(7,0x10000,&mut|a,o|read(&m,a,o)).err(),Some(ReadError::InvalidLayout));
 let mut m=fixture();m[0x40020..0x40024].copy_from_slice(&f32::NAN.to_le_bytes());
 assert_eq!(collect(7,0x10000,&mut|a,o|read(&m,a,o)).err(),Some(ReadError::InvalidGeometry));
 let m=fixture();let mut seen=false;
 assert_eq!(collect(7,0x10000,&mut|a,o|{let ok=read(&m,a,o);if a==0x40000 {if seen{o[0]=1;}seen=true;}ok}).err(),Some(ReadError::Changed));
}
#[test]fn instruction_guard_requires_every_expected_word(){
 let base=0x10000;let mut m=vec![0;base+GUARDS.iter().map(|g|g.0).max().unwrap()+4];
 for (offset,word) in GUARDS{m[base+offset..base+offset+4].copy_from_slice(&word.to_le_bytes());}
 assert!(verify(base,&mut|a,o|read(&m,a,o)));m[base+GUARDS[3].0]=0;
 assert!(!verify(base,&mut|a,o|read(&m,a,o)));
}
'''
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-hurtbox-test-') as directory:
            source = Path(directory) / 'hurtbox.rs'
            binary = Path(directory) / 'hurtbox-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary), '--test-threads=1'], check=True)

    def test_roster_distinguishes_inactive_allocations_from_failed_entries(self):
        body = section('src/game_reader/reads/roster.rs',
                       'pub(crate) unsafe fn roster_with_missing_entries()', '/// appends fighters')
        harness = r'''
use std::cell::Cell;
thread_local!{static BROKEN:Cell<bool>=const{Cell::new(false)};}
type FightersInGame=[Option<u32>;16];const FIGHTER_CAPACITY:usize=16;const BITSHIFT_CATEGORY:u32=28;
mod kirby_assist_core {pub mod shared {pub mod observations {pub mod battle_objects {pub const OBJECT_CATEGORY_FIGHTER:u32=0;}}}}
mod game{
 pub type Object=u64;pub fn entry_count(_: *mut Object)->i32{4}
 pub fn entry_id(_: *mut Object,n:i32)->i32{n}
 pub fn fighter_entry(_: *mut Object,id:i32)->u64{if id==3&&crate::BROKEN.with(std::cell::Cell::get){0}else{8*(id as u64+1)}}
 pub fn object_pointer_aligned(p:*mut Object)->bool{!p.is_null()&&(p as usize)%8==0}
 pub fn current_fighter_id(p:*mut Object)->u64{match p as usize{8=>0,16=>65536,24=>0x50000000,_=>131072}}
 pub fn is_active(id:u32)->bool{id==0||id==65536}
 pub fn module_accessor(id:u32)->*mut Object{(8+id as usize)as *mut Object}
 pub fn battle_object_id(p:*mut Object)->u32{(p as usize-8)as u32}
}
unsafe fn active_fighter_manager()->Option<*mut game::Object>{Some(8 as *mut game::Object)}
fn game_entry_id(id:u32)->i32{(id/65536)as i32}
fn append_fighter(ids:&mut FightersInGame,id:u32){*ids.iter_mut().find(|x|x.is_none()).unwrap()=Some(id);}
unsafe fn append_partner(_: &mut FightersInGame,_:u32,_:*mut game::Object,_:i32){}
BODY
#[test]fn inactive_allocated_entries_are_known_but_null_entries_remain_missing(){unsafe{
 let (ids,missing)=roster_with_missing_entries().unwrap();assert_eq!(missing,0);
 assert_eq!(ids.iter().flatten().copied().collect::<Vec<_>>(),vec![0,65536]);
 BROKEN.with(|x|x.set(true));let (_,missing)=roster_with_missing_entries().unwrap();assert_eq!(missing,1);
}}
'''.replace('BODY', body)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-roster-test-') as directory:
            source = Path(directory) / 'roster.rs'
            binary = Path(directory) / 'roster-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary), '--test-threads=1'], check=True)

    def test_native_mode_reader_is_unavailable_until_guarded_and_preserves_raw_words(self):
        scene = (ROOT / 'src/game_reader/scene.rs').read_text()
        harness = scene.replace('//!', '//') + r'''
#[test]fn unavailable_then_reads_native_fields(){
 assert_eq!(current(),None);
 let mut bytes=vec![0u8;INITIALIZED+8];let base=bytes.as_mut_ptr() as usize;
 bytes[INITIALIZED]=1;bytes[MELEE]=0x20;
 bytes[MODE..MODE+4].copy_from_slice(&0x04040000u32.to_le_bytes());
 BASE.store(base,Ordering::Release);
 assert_eq!(current(),Some(ModeObservation{initialized:true,melee:0x20,mode:0x04040000}));
 bytes[MODE..MODE+4].copy_from_slice(&18u32.to_le_bytes());
 assert_eq!(current().unwrap().mode,18);
 BASE.store(0,Ordering::Release);assert_eq!(current(),None);
}
'''
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-mode-test-') as directory:
            source = Path(directory) / 'mode.rs'
            binary = Path(directory) / 'mode-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary), '--test-threads=1'], check=True)

    def test_streaming_rotation_preserves_updates_and_respects_fixed_queue(self):
        rotate = section('src/game_reader/recorder.rs', '    fn rotate_chunk(', '    fn record_tick(')
        harness = r'''
use std::{time::Instant,sync::atomic::{AtomicBool,Ordering}};
static STREAM:AtomicBool=AtomicBool::new(true);
#[derive(Clone,Copy,Debug,PartialEq)]enum EndReason{Interrupted}
#[derive(Clone,Copy,Default)]struct MatchQuality{generation:u64,end_reason:Option<EndReason>}
#[derive(Clone,Copy)]struct MatchSample{generation:u64,update:u64}
struct Recording{bytes:Vec<u8>,limit:usize,generation:Option<u64>,finished:bool}
impl Recording{
 fn bytes(&self)->&[u8]{&self.bytes} fn payload_limit(&self)->usize{self.limit}
 fn truncated(&self)->bool{self.finished}
 fn begin(&mut self,s:&MatchSample)->Result<(),()>{self.generation=Some(s.generation);Ok(())}
 fn finish(&mut self,_:EndReason)->Result<(),()>{self.finished=true;Ok(())}
}
struct State{queued:Option<(Recording,MatchQuality)>,spare:Option<Recording>,generation:Option<u64>,
 buffer:Option<Recording>,quality:Option<MatchQuality>,last_capture:Option<Instant>,
 capture_error:Option<&'static str>,last_observed_update:Option<u64>,counted_contention:[Option<u64>;8]}
impl State{fn match_quality(&self)->Option<MatchQuality>{self.quality} ROTATE}
fn state()->State{State{queued:None,spare:Some(Recording{bytes:vec![],limit:100,generation:None,finished:false}),
 generation:Some(7),buffer:Some(Recording{bytes:vec![0;75],limit:100,generation:Some(7),finished:false}),
 quality:Some(MatchQuality{generation:7,end_reason:None}),last_capture:Some(Instant::now()),capture_error:None,
 last_observed_update:Some(40),counted_contention:[None;8]}}
#[test]fn rotation_keeps_generation_and_next_update_without_losing_base(){
 let mut s=state();s.rotate_chunk(&MatchSample{generation:7,update:41});
 let (old,q)=s.queued.as_ref().unwrap();assert!(old.finished);assert_eq!(old.bytes.len(),75);
 assert_eq!(q.end_reason,Some(EndReason::Interrupted));assert_eq!(q.generation,7);
 assert_eq!(s.buffer.as_ref().unwrap().generation,Some(7));assert_eq!(s.last_observed_update,Some(40));
 assert!(s.spare.is_none());assert!(s.last_capture.is_none());
 s.rotate_chunk(&MatchSample{generation:7,update:42});assert_eq!(s.last_observed_update,Some(40));
}
#[test]fn rotation_rejects_other_generation_and_under_budget(){
 let mut s=state();s.rotate_chunk(&MatchSample{generation:8,update:41});assert!(s.queued.is_none());
 s.buffer.as_mut().unwrap().bytes.truncate(74);s.rotate_chunk(&MatchSample{generation:7,update:41});assert!(s.queued.is_none());
}
'''.replace('ROTATE', rotate)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-stream-test-') as directory:
            source = Path(directory) / 'stream.rs'
            binary = Path(directory) / 'stream-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary), '--test-threads=1'], check=True)

    def test_idle_finalizes_and_drains_packets_before_next_match(self):
        end = section('src/game_reader/recorder.rs', '    pub(super) fn end(',
                      '    pub(super) fn result(')
        phase = section('src/game_reader/recorder.rs', '    pub(super) fn phase(',
                        '    pub(super) fn timeout(')
        job = section('src/game_reader/recorder.rs', '    pub(super) fn take_job(',
                      '    pub(super) fn complete(')
        packets = (ROOT / 'src/game_reader/local_packets.rs').read_text()
        harness = r'''
#![allow(dead_code)]
use std::{time::{Instant,Duration},sync::{Mutex,atomic::{AtomicBool,AtomicU64,Ordering}}};
mod recording {
    use super::*;
    #[derive(Clone,Copy)]pub struct ControllerObservation{pub index:i32,pub captured:Instant}
}
mod local_packets { PACKETS }
static LOCAL_PACKETS:Mutex<local_packets::Packets>=Mutex::new(local_packets::Packets::new());
static PACKET_CONTENTION:AtomicU64=AtomicU64::new(0);
static PACKET_RESET:AtomicBool=AtomicBool::new(false);
fn reset_packets(p:&mut local_packets::Packets){
 if PACKET_RESET.swap(false,Ordering::AcqRel){p.discard();PACKET_CONTENTION.swap(0,Ordering::Relaxed);}
}
fn seal_quality(_: &mut Recording,_:()){}
enum LossReason{Contention}
struct LossObservation{reason:LossReason,domain:u8,count:u64,generation:Option<u64>,
 updates:Option<(u64,u64)>,captured:Option<(Instant,Instant)>,queries:u32,controllers:u32,lower_bound:bool}
static STREAM:AtomicBool=AtomicBool::new(false);
const SAVE_GRACE:Duration=Duration::from_millis(100);
#[derive(Clone,Copy,Debug,PartialEq)]enum EndReason{Interrupted,Ended}
#[derive(Default)]struct Recording{active:bool,reason:Option<EndReason>,dropped:u64}
impl Recording{
 fn note_observation_omissions(&mut self,_:u64,d:u64,_:()){self.dropped+=d;}
 fn note_loss(&mut self,_:LossObservation){}
 fn finish(&mut self,r:EndReason)->Result<(),()>{self.active=false;self.reason=Some(r);Ok(())}
}
struct State{quality:Option<()>,spare:Option<Recording>,queued:Option<(Recording,())>,writing_quality:Option<()>,
 capture_error:Option<&'static str>,phase_active:bool,inactive_since:Instant,last_sample:Option<Instant>,
 generation:Option<u64>,buffer:Option<Recording>,pending:bool,writing:bool,retry_after:Option<Instant>}
impl State { fn match_quality(&self)->Option<()>{self.quality} END PHASE JOB }
#[test]fn idle_closes_recording_drains_packets_and_respects_save_grace(){
 let now=Instant::now();let mut s=State{quality:None,spare:None,queued:None,writing_quality:None,capture_error:Some("prior warning"),phase_active:true,inactive_since:now,last_sample:Some(now),
 generation:Some(1),buffer:Some(Recording{active:true,..Default::default()}),pending:false,writing:false,retry_after:None};
 LOCAL_PACKETS.lock().unwrap().push(local_packets::Packet{fence:(1,0),observation:recording::ControllerObservation{index:0,captured:now}});
 s.phase(false,now);assert!(!s.buffer.as_ref().unwrap().active);assert!(s.pending);assert!(s.capture_error.is_none());
 assert_eq!(s.buffer.as_ref().unwrap().dropped,1);assert_eq!(s.generation,None);
 assert!(LOCAL_PACKETS.lock().unwrap().drain(Some((2,0)),now).0.iter().all(Option::is_none));
 assert!(s.take_job(now,false).is_none());assert!(s.take_job(now+SAVE_GRACE,true).is_none());
 s.phase(false,now+SAVE_GRACE);assert!(s.take_job(now+SAVE_GRACE,false).is_some());
}
#[test]fn streaming_only_saves_sealed_queued_chunks_during_battle(){
 let now=Instant::now();let mut s=State{quality:None,spare:None,queued:Some((Recording::default(),())),writing_quality:None,capture_error:None,phase_active:true,inactive_since:now,last_sample:None,
 generation:Some(1),buffer:Some(Recording{active:true,..Default::default()}),pending:false,writing:false,retry_after:None};
 assert!(s.take_job(now,true).is_none());STREAM.store(true,Ordering::Release);
 assert!(s.take_job(now,true).is_some());assert!(s.buffer.as_ref().unwrap().active);
 assert!(s.take_job(now,true).is_none());STREAM.store(false,Ordering::Release);
}
#[test]fn pre_go_idle_has_no_recording_or_save_job(){
 let now=Instant::now();let mut s=State{quality:None,spare:None,queued:None,writing_quality:None,capture_error:None,phase_active:true,inactive_since:now,last_sample:None,
 generation:None,buffer:Some(Recording::default()),pending:false,writing:false,retry_after:None};
 s.phase(false,now);assert!(!s.pending);assert!(s.take_job(now+SAVE_GRACE,false).is_none());
}
'''
        harness = harness.replace('mod local_packets { PACKETS }', 'mod local_packets {' + packets + '}').replace('END PHASE JOB', (end + phase + job).replace('pub(super)', 'pub(crate)'))
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-recorder-idle-') as directory:
            source = Path(directory) / 'idle.rs'
            binary = Path(directory) / 'idle-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary), '--test-threads=1'], check=True)

    def test_capture_lifecycle_and_unavailable_indexed_details(self):
        capture = section('src/game_reader/queries.rs',
                          'pub(crate) unsafe fn capture_battle_facts(',
                          '#[path = "queries/battle_details.rs"]')
        capture += section('src/game_reader/queries.rs', 'unsafe fn capture_admitted(', '#[cfg(test)]\npub(crate) fn controller(')
        indexed = section('src/game_reader/queries/geometry.rs',
                          'fn record_unavailable_indexed_collision_details(',
                          'fn invalid_vector()')
        gate = section('src/game_reader/reader.rs',
                       'pub(crate) unsafe fn capture_current(',
                       '/// Copied lifecycle fence only:')
        harness = r'''
#![allow(dead_code, unused_imports)]
extern crate self as kirby_assist_core;
mod fighters { pub mod native_states {
    pub mod status { pub const DEAD:i32=181; pub const REBIRTH:i32=182;
        pub const DAMAGE:i32=70; pub const DAMAGE_FALL:i32=90; pub const DAMAGE_FLY:i32=72; }
    pub mod work_ids {
        pub const FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X:i32=1;
        pub const FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y:i32=2;
        pub const FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID:i32=3;
        pub const FIGHTER_STATUS_DAMAGE_FLAG_FLY_DISABLE_PASSIVE:i32=4;
    }
}}
use std::{cell::{Cell, RefCell}, time::Instant, sync::atomic::{AtomicU64, Ordering}};
thread_local! {
    static READY:Cell<bool>=const{Cell::new(true)};
    static ROUTE:Cell<bool>=const{Cell::new(true)};
    static STAGE:Cell<i32>=const{Cell::new(2)};
    static STATUS:Cell<i32>=const{Cell::new(0)};
    static MOTION:Cell<u64>=const{Cell::new(1)};
    static ACTIVE:Cell<bool>=const{Cell::new(true)};
    static READS:RefCell<Vec<&'static str>>=const{RefCell::new(Vec::new())};
    static FAIL_AFTER:Cell<usize>=const{Cell::new(0)};
    static FENCE:Cell<Option<(u64,u64,Instant)>>=const{Cell::new(None)};
    static DETAILS:RefCell<Vec<Detail>>=const{RefCell::new(Vec::new())};
}
fn read(name:&'static str) { READS.with(|r|r.borrow_mut().push(name));
    if READS.with(|r|r.borrow().len()) == FAIL_AFTER.get() { READY.set(false); }
}
mod sampling {
    use super::*;
    #[derive(Clone,Copy)] pub struct Additional {pub battle:Option<()>}
    #[derive(Clone,Copy)] pub struct FighterSample {pub id:u32,pub status:i32,pub motion:u64,pub additional:Additional}
    #[derive(Clone,Copy)] pub struct MatchSample {pub local:u32,pub generation:u64,pub update:u64,
        pub captured:Instant,pub stage_id:Option<i32>,pub fighters:[Option<FighterSample>;1]}
    impl MatchSample {pub fn fighter(&self,id:u32,now:Instant)->Option<FighterSample>{
        if now.checked_duration_since(self.captured)?.as_millis()>35{return None;}
        self.fighters.iter().flatten().find(|f|f.id==id).copied()
    }}
}
mod reader {
    use super::*;
    use super::sampling::MatchSample;
    thread_local!{static SAMPLE:Cell<Option<sampling::MatchSample>>=const{Cell::new(None)};
        static COMPLETE:Cell<bool>=const{Cell::new(true)};}
    pub fn current()->Option<sampling::MatchSample>{SAMPLE.get()}
    pub fn complete()->bool{COMPLETE.get()}
    pub fn unavailable(){COMPLETE.set(false);}
    pub fn install(s: sampling::MatchSample){SAMPLE.set(Some(s));COMPLETE.set(true);}
    thread_local! { static REVISION:Cell<u64>=const{Cell::new(0)}; }
    fn packet_fence()->Option<(u64,u64,Instant)>{FENCE.get()}
    GATE
}
mod native {
    use super::*;
    pub type Object=std::ffi::c_void;
    pub const COLLISION_KIND_MASK_HIT:i32=1;
    pub unsafe fn module_accessor(_:u32)->*mut Object{std::ptr::NonNull::<u64>::dangling().as_ptr().cast()}
    pub unsafe fn is_active(_:u32)->bool{ACTIVE.get()}
    pub unsafe fn stage_id()->i32{STAGE.get()}
    pub unsafe fn status_kind(_: *mut Object)->i32{STATUS.get()}
    pub unsafe fn motion_kind(_: *mut Object)->u64{MOTION.get()}
}
mod observations {
    use super::*;
    pub unsafe fn battle_menu_ready_go()->Option<bool>{Some(READY.get())}
    pub unsafe fn valid_local_route(_:u32,_:i32)->bool{ROUTE.get()}
}
mod battle_capture {pub fn current(_: &super::sampling::MatchSample)->bool{panic!("expected mapper admission")}}

#[derive(Clone,Debug)] struct Detail {kind:u8,availability:u8}
mod queries {
    use super::*;
    use super::{reader,native};
    fn recording_enabled()->bool{true}
    fn unavailable_observation(){}
    unsafe fn admitted_object(_: *mut native::Object)->Option<u32>{
        (ACTIVE.get() && reader::complete()).then_some(1)
    }
    fn geometry_detail(_:u32,_:u64,kind:u8,_:[u64;2])->Detail{Detail{kind,availability:1}}
    fn observe_geometry(d:Detail){DETAILS.with(|g|g.borrow_mut().push(d));}
    macro_rules! stub {($name:ident($($arg:ident:$ty:ty),*))=>{
        unsafe fn $name($($arg:$ty),*){ $(let _=$arg;)* read(stringify!($name)); }
    };}
    stub!(slow_rate()); stub!(world_move_seed());
    stub!(effective_button_on(o:*mut native::Object,b:i32));
    stub!(effective_stick_x(o:*mut native::Object)); stub!(effective_stick_y(o:*mut native::Object));
    stub!(effective_command_flags(o:*mut native::Object,c:i32));
    stub!(clatter_time(o:*mut native::Object,c:i32)); stub!(kinetic_type(o:*mut native::Object));
    stub!(attack_contact_mask(o:*mut native::Object)); stub!(attack_status_contact_mask(o:*mut native::Object));
    stub!(attack_infliction_now(o:*mut native::Object,c:i32));
    stub!(pos_z(o:*mut native::Object)); stub!(scale(o:*mut native::Object));
    stub!(motion_end_frame(o:*mut native::Object)); stub!(cancel_enabled(o:*mut native::Object));
    stub!(passable_ground(o:*mut native::Object)); stub!(attack_active(o:*mut native::Object,s:i32,b:bool));
    stub!(cancel_frame(o:*mut native::Object,m:u64,b:bool));
    stub!(work_float(o:*mut native::Object,w:i32)); stub!(work_int(o:*mut native::Object,w:i32));
    stub!(is_flag(o:*mut native::Object,w:i32));
    CAPTURE
    INDEXED
}
fn reset()->sampling::MatchSample {
    READY.set(true);ROUTE.set(true);STAGE.set(2);STATUS.set(0);MOTION.set(1);ACTIVE.set(true);
    FAIL_AFTER.set(0);READS.with(|r|r.borrow_mut().clear());DETAILS.with(|d|d.borrow_mut().clear());
    let sample=sampling::MatchSample{local:1,generation:1,update:1,captured:Instant::now(),stage_id:Some(2),
        fighters:[Some(sampling::FighterSample{id:1,status:0,motion:1,additional:sampling::Additional{battle:Some(())}})]};
    reader::install(sample);FENCE.set(Some((1,0,sample.captured)));sample
}
#[test] fn rejects_scene_route_stage_and_revision_changes_before_capture(){
    for reason in 0..4 {reset();match reason {0=>READY.set(false),1=>ROUTE.set(false),
        2=>STAGE.set(3),_=>FENCE.set(None)};
        unsafe{queries::capture_battle_facts(0)};assert!(READS.with(|r|r.borrow().is_empty()));
    }
}
#[test] fn stops_immediately_when_scene_changes_during_a_read(){
    reset();FAIL_AFTER.set(1);unsafe{queries::capture_battle_facts(0)};
    assert_eq!(READS.with(|r|r.borrow().clone()),vec!["slow_rate"]);
    assert!(!reader::complete());
}
#[test] fn stops_fighter_reads_when_scene_changes_mid_capture(){
    reset();FAIL_AFTER.set(3);unsafe{queries::capture_battle_facts(0)};
    assert_eq!(READS.with(|r|r.borrow().clone()),vec!["slow_rate","effective_button_on","effective_button_on"]);
    assert!(DETAILS.with(|d|d.borrow().is_empty()));
}
#[test] fn changed_fighter_status_or_motion_blocks_fighter_reads(){
    for motion in [false,true]{reset();if motion{MOTION.set(2)}else{STATUS.set(1)};
        unsafe{queries::capture_battle_facts(0)};
        assert!(READS.with(|r|r.borrow().is_empty()));
    }
}
#[test] fn live_capture_preserves_scalars_and_marks_indexed_reads_unavailable(){
    reset();unsafe{queries::capture_battle_facts(0)};
    assert!(READS.with(|r|r.borrow().contains(&"effective_button_on")));
    DETAILS.with(|d|{let d=d.borrow();assert_eq!(d.len(),2);
        assert_eq!((d[0].kind,d[1].kind),(4,5));assert!(d.iter().all(|g|g.availability==4));});
}
#[test] fn stale_sample_cannot_capture(){
    let mut s=reset();s.captured-=std::time::Duration::from_millis(100);
    reader::install(s);FENCE.set(Some((1,0,s.captured)));
    unsafe{queries::capture_battle_facts(0)};assert!(READS.with(|r|r.borrow().is_empty()));
}
'''
        harness = harness.replace('GATE', gate).replace('CAPTURE', capture).replace('INDEXED', indexed)
        with tempfile.TemporaryDirectory(dir=ROOT, prefix='kirby-capture-safety-') as directory:
            source = Path(directory) / 'capture.rs'
            binary = Path(directory) / 'capture-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)


if __name__ == '__main__':
    unittest.main()
