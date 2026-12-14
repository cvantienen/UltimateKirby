"""Run the production capture gates with deterministic host-side native substitutes."""
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]


def section(path, start, end):
    text = (ROOT / path).read_text()
    return text[text.index(start):text.index(end, text.index(start))]


class NativeCaptureSafetyTests(unittest.TestCase):
    def test_unavailable_observation_cannot_cancel_newer_publication(self):
        block = section('src/game_reader/live/observation.rs', '    let collected = collect_observations(&pass);', '    if let Ok(mut state) = STATE.try_lock() {\n        publish_observation')
        harness = r'''
use std::sync::Mutex;
struct State { sequence:u64, cancelled:bool }
impl State { fn cancel(&mut self){self.cancelled=true;} }
struct Publication;
impl Publication {fn accepts_at(&self,state:&State,seq:u64)->bool{state.sequence==seq}}
static STATE:Mutex<State>=Mutex::new(State{sequence:2,cancelled:false});
mod game{pub fn complete()->bool{false}}
fn collect_observations(_: &())->(){}
fn observe(observation_sequence:u64){let pass=();let publication=Publication; BLOCK }
#[test] fn stale_failure_preserves_newer_work(){observe(1);assert!(!STATE.lock().unwrap().cancelled);observe(2);assert!(STATE.lock().unwrap().cancelled);}
'''.replace('BLOCK', block)
        with tempfile.TemporaryDirectory(prefix='kirby-observation-fence-') as directory:
            source=Path(directory)/'fence.rs'; binary=Path(directory)/'fence-tests'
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
        with tempfile.TemporaryDirectory(prefix='kirby-menu-context-') as directory:
            source = Path(directory) / 'context.rs'
            binary = Path(directory) / 'context-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_diagnostic_flags_install_independently_after_common(self):
        gate = section('src/live.rs', 'fn passive_execution()', '// Overlay physical')
        callback = section('src/live.rs', 'fn diagnose_passive_hook_on_nro(', '// exactly one supported mapper')
        callback = callback.replace('skyline::install_hook!(observe_commands);', 'assert!(passive_execution()); HOOKS.fetch_add(1, Ordering::Relaxed);')
        installers = 'fn install_selected_systems(' + (ROOT / 'src/live.rs').read_text().split('fn install_selected_systems(', 1)[1]
        attack = section('src/live.rs', 'unsafe fn install_attack_tracking_if_enabled()', 'use game::game_command_flags;')
        harness = r"""
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
static DIAGNOSTIC_LIVE_EXECUTION: AtomicBool = AtomicBool::new(false);
static HOOKS: AtomicUsize = AtomicUsize::new(0);
static MENU: AtomicUsize = AtomicUsize::new(0);
static MASTER: AtomicUsize = AtomicUsize::new(0);
static RECORD: AtomicUsize = AtomicUsize::new(0);
static ATTACK: AtomicUsize = AtomicUsize::new(0);
struct Config { diagnostic_assistance_enabled:bool, diagnostic_menu_enabled:bool, diagnostic_master_switch_enabled:bool, diagnostic_recording_enabled:bool, diagnostic_attack_tracking_enabled:bool, battle_log_enabled:bool, battle_log_max_mib:u32 }
static CONFIG:std::sync::OnceLock<Config>=std::sync::OnceLock::new();
mod skyline {pub mod nro {pub struct NroInfo<'a>{pub name:&'a str}}}
mod settings_menu {pub fn install(){super::MENU.fetch_add(1,super::Ordering::Relaxed);}}
mod master_switch {pub fn install(){super::MASTER.fetch_add(1,super::Ordering::Relaxed);}}
mod attack_sources {pub unsafe fn install(){super::ATTACK.fetch_add(1,super::Ordering::Relaxed);}}
mod game {pub fn install_recorder(enabled:bool,max:u32){assert!(enabled);assert_eq!(max,7);super::RECORD.fetch_add(1,super::Ordering::Relaxed);}}
GATE
INSTALLERS
ATTACK_INSTALLER
CALLBACK
fn main(){
 let bits:usize=std::env::args().nth(1).unwrap().parse().unwrap();
 let flag=|n:usize|bits&(1usize<<n)!=0;
 CONFIG.set(Config{diagnostic_assistance_enabled:flag(0),diagnostic_menu_enabled:flag(1),diagnostic_master_switch_enabled:flag(2),diagnostic_recording_enabled:flag(3),diagnostic_attack_tracking_enabled:flag(4),battle_log_enabled:true,battle_log_max_mib:7}).ok();
 assert!(passive_execution());
 diagnose_passive_hook_on_nro(&skyline::nro::NroInfo{name:"item"});assert_eq!(HOOKS.load(Ordering::Relaxed),0);
 diagnose_passive_hook_on_nro(&skyline::nro::NroInfo{name:"common"});assert_eq!(passive_execution(),!flag(0));
 diagnose_passive_hook_on_nro(&skyline::nro::NroInfo{name:"common"});assert_eq!(HOOKS.load(Ordering::Relaxed),1);
 assert_eq!(ATTACK.load(Ordering::Relaxed),0);
 unsafe { install_attack_tracking_if_enabled(); install_attack_tracking_if_enabled(); }
 for (i,counter) in [(1,&MENU),(2,&MASTER),(3,&RECORD),(4,&ATTACK)]{assert_eq!(counter.load(Ordering::Relaxed),usize::from(flag(i)));}
}
""".replace('GATE', gate).replace('INSTALLERS', installers).replace('ATTACK_INSTALLER', attack).replace('CALLBACK', callback)
        with tempfile.TemporaryDirectory(prefix='kirby-diagnostic-flags-') as directory:
            source = Path(directory) / 'flags.rs'
            binary = Path(directory) / 'flags'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--cfg', 'feature="diagnostic"', str(source), '-o', str(binary)], check=True)
            for bits in range(32):
                subprocess.run([str(binary), str(bits)], check=True, capture_output=True)

    def test_spacing_guard_retains_threat_while_spacing_is_held(self):
        assignment = section('src/game_reader/live/observation/collection.rs',
                             '    let spacing_requires_guard =', '    let oos_context =')
        selection = section('src/live/decisions/ledge_sampling.rs',
                            '    let guard_threat = if spacing_held', '    let guard_eligible =')
        harness = '''
struct Policy { spacing_held: bool } struct Publication { policy: Policy }
struct Ledge { guard_threat: bool } struct Collected { spacing_requires_guard: bool }
fn guard(spacing_held: bool, threat: bool) -> bool {
 let p = Publication { policy: Policy { spacing_held } };
 let ledge = Ledge { guard_threat: threat };
 ASSIGNMENT
 let c = Collected { spacing_requires_guard };
 let guard_threat = threat;
 SELECTION
 guard_threat
}
#[test] fn held_spacing_does_not_erase_guard_threat() {
 assert!(guard(true, true)); assert!(!guard(true, false));
 assert!(guard(false, true)); assert!(!guard(false, false));
}
'''.replace('ASSIGNMENT', assignment).replace('SELECTION', selection)
        with tempfile.TemporaryDirectory(prefix='kirby-spacing-guard-') as directory:
            source = Path(directory) / 'guard.rs'
            binary = Path(directory) / 'guard-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_attack_scans_and_physical_capture_admission(self):
        paths = ['baseline.rs', 'objects.rs', 'queries.rs', 'live/defense/reflect.rs',
                 'live/defense/counter.rs', 'live/game_reads/observations/threats.rs']
        for path in paths:
            text = (ROOT / 'src/game_reader' / path).read_text()
            self.assertNotIn('0..16', text, path)
            self.assertIn('0..8', text, path)
        capture = section('src/live.rs', '    let sample = game::sample_mapper(wrapper, index);',
                          '    let _sample_lease =')
        self.assertLess(capture.index('coordinator_capture_current'), capture.index('selected_controller'))
        self.assertLess(capture.index('selected_controller'), capture.index('trace(controller)'))
        self.assertNotIn('local_controller(', capture)
        reflection = section('src/game_reader/live/defense/reflect.rs',
                             '            let data = game::copy_attack_geometry(data);',
                             '            let scale = *scale.get_or_insert_with')
        self.assertIn('game::attack_capabilities(&data)', reflection)
        self.assertIn('scan_incomplete = true;', reflection)
        self.assertNotIn('data.reflectable', reflection)
        self.assertNotIn('data.absorbable', reflection)

    def test_observation_hooks_do_not_block_or_rescan_shared_roster(self):
        import re
        paths = ['observation.rs', 'observation/admission.rs', 'observation/snapshot.rs',
                 'observation/native_basics.rs', 'observation/combat_collection.rs',
                 'game_reads/observations/opponents.rs']
        for path in paths:
            text = (ROOT / 'src/game_reader/live' / path).read_text()
            self.assertIsNone(re.search(r'STATE\s*\.lock\(\)', text), path)
        admission = section('src/game_reader/live/observation/admission.rs',
                            '    let needs_roster =', '/// Begins a full observation')
        self.assertNotIn('fighter_ids()', admission)
        self.assertIn('game::current().and_then(|sample| sample.roster(Instant::now()))', admission)
        query = (ROOT / 'src/game_reader/queries.rs').read_text()
        for name in ['capture_battle_facts', 'capture_admitted', 'effective_button_on',
                     'record_unavailable_indexed_collision_details']:
            self.assertRegex(query, r'#\[cfg\(test\)\]\n(?:pub\(crate\) |pub )?(?:unsafe )?fn ' + name)

    def test_battle_floats_share_baseline_and_only_objects_use_native_fallback(self):
        readers = section('src/game_reader/cached.rs', 'macro_rules! battle_float',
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
mod cached{use super::*;fn current()->Option<Sample>{Some(Sample)}fn unavailable(){}fn count(_: &str,_:bool){}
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
        with tempfile.TemporaryDirectory(prefix='kirby-shared-reader-') as directory:
            source = Path(directory) / 'shared.rs'
            binary = Path(directory) / 'shared-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

    def test_baseline_scan_rate_and_single_enrichment(self):
        recent = section('src/game_reader/sampling.rs', '    pub fn recent(', '    pub fn suspend(')
        harness = r'''
use std::time::{Instant,Duration};
#[derive(Clone,Copy)]struct MatchSample{captured:Instant}
struct Sampler{latest:Option<MatchSample>}
impl Sampler { RECENT }
#[test]fn repeated_polls_reuse_baseline_until_sixty_hz_deadline(){
 let now=Instant::now();let s=Sampler{latest:Some(MatchSample{captured:now})};
 assert!(s.recent(now).is_some());assert!(s.recent(now+Duration::from_millis(10)).is_some());
 assert!(s.recent(now+Duration::from_nanos(16_666_666)).is_some());
 assert!(s.recent(now+Duration::from_nanos(16_666_667)).is_none());
 assert!(s.recent(now-Duration::from_millis(1)).is_none());
 assert!(Sampler{latest:None}.recent(now).is_none());
}
'''.replace('RECENT', recent)
        with tempfile.TemporaryDirectory(prefix='kirby-scan-rate-') as directory:
            source = Path(directory) / 'rate.rs'
            binary = Path(directory) / 'rate-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)
        mapper = section('src/game_reader/coordinator.rs', '    let recent =', '    let captured =')
        self.assertLess(mapper.index('return Some(sample)'), mapper.index('observations::fighter_ids()'))
        enrich = section('src/game_reader/recorder.rs', 'pub(crate) fn enrich(', 'pub fn end()')
        self.assertGreater(enrich.index('buffer.details_attached'), enrich.index('packets.drain('))
        self.assertIn('enrich_state(&mut state', enrich)
        self.assertLess(enrich.index('buffer.generation() != Some(sample.generation)'),
                        enrich.index('packets.drain('))
        self.assertIn('buffer.note_geometry_loss(sample.generation, geometry_coverage)', enrich)

    def test_ko_samples_skip_native_stock_reads_and_mapper_skips_extra_capture(self):
        mapper = section('src/live.rs', '    struct RecordingLease(', '    let _recording_lease =')
        self.assertNotIn('capture_battle_facts(', mapper)
        self.assertIn('game::queries::finish(sample)', mapper)
        stocks = section('src/game_reader/coordinator.rs', 'fn record_stocks(',
                         '/// Re-establishes recording admission')
        harness = r'''
extern crate self as kirby_assist_core;
mod fighters {pub mod native_states {pub mod status {pub const DEAD:i32=181;pub const REBIRTH:i32=182;}}}
struct FighterSample {status:i32,stocks:Option<u64>}
STOCKS
#[test]fn death_and_respawn_never_invoke_native_stock_getter(){
 for status in [181,182]{let mut f=FighterSample{status,stocks:None};
 record_stocks(&mut f,||panic!("native getter called on lifecycle sample"));assert_eq!(f.stocks,None);}
}
#[test]fn live_fighter_retains_recorded_stock_count(){
 let mut f=FighterSample{status:0,stocks:None};record_stocks(&mut f,||Some(3));assert_eq!(f.stocks,Some(3));
}
'''.replace('STOCKS', stocks)
        with tempfile.TemporaryDirectory(prefix='kirby-ko-safety-') as directory:
            source = Path(directory) / 'ko.rs'
            binary = Path(directory) / 'ko-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)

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
enum LossReason{Contention}
struct LossObservation{reason:LossReason,domain:u8,count:u64,generation:Option<u64>,
 updates:Option<(u64,u64)>,captured:Option<(Instant,Instant)>,queries:u32,controllers:u32,lower_bound:bool}
const SAVE_GRACE:Duration=Duration::from_millis(100);
#[derive(Clone,Copy,Debug,PartialEq)]enum EndReason{Interrupted,Ended}
#[derive(Default)]struct Recording{active:bool,reason:Option<EndReason>,dropped:u64}
impl Recording{
 fn note_observation_omissions(&mut self,_:u64,d:u64,_:()){self.dropped+=d;}
 fn note_loss(&mut self,_:LossObservation){}
 fn finish(&mut self,r:EndReason)->Result<(),()>{self.active=false;self.reason=Some(r);Ok(())}
}
struct State{phase_active:bool,inactive_since:Instant,last_sample:Option<Instant>,
 generation:Option<u64>,buffer:Option<Recording>,pending:bool,writing:bool,retry_after:Option<Instant>}
impl State { END PHASE JOB }
#[test]fn idle_closes_recording_drains_packets_and_respects_save_grace(){
 let now=Instant::now();let mut s=State{phase_active:true,inactive_since:now,last_sample:Some(now),
 generation:Some(1),buffer:Some(Recording{active:true,..Default::default()}),pending:false,writing:false,retry_after:None};
 LOCAL_PACKETS.lock().unwrap().push(local_packets::Packet{fence:(1,0),observation:recording::ControllerObservation{index:0,captured:now}});
 s.phase(false,now);assert!(!s.buffer.as_ref().unwrap().active);assert!(s.pending);
 assert_eq!(s.buffer.as_ref().unwrap().dropped,1);assert_eq!(s.generation,None);
 assert!(LOCAL_PACKETS.lock().unwrap().drain(Some((2,0)),now).0.iter().all(Option::is_none));
 assert!(s.take_job(now,false).is_none());assert!(s.take_job(now+SAVE_GRACE,true).is_none());
 s.phase(false,now+SAVE_GRACE);assert!(s.take_job(now+SAVE_GRACE,false).is_some());
}
#[test]fn pre_go_idle_has_no_recording_or_save_job(){
 let now=Instant::now();let mut s=State{phase_active:true,inactive_since:now,last_sample:None,
 generation:None,buffer:Some(Recording::default()),pending:false,writing:false,retry_after:None};
 s.phase(false,now);assert!(!s.pending);assert!(s.take_job(now+SAVE_GRACE,false).is_none());
}
'''
        harness = harness.replace('mod local_packets { PACKETS }', 'mod local_packets {' + packets + '}').replace('END PHASE JOB', (end + phase + job).replace('pub(super)', 'pub(crate)'))
        with tempfile.TemporaryDirectory(prefix='kirby-recorder-idle-') as directory:
            source = Path(directory) / 'idle.rs'
            binary = Path(directory) / 'idle-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary), '--test-threads=1'], check=True)

    def test_capture_lifecycle_and_unavailable_indexed_details(self):
        capture = section('src/game_reader/queries.rs',
                          'pub(crate) unsafe fn capture_battle_facts(',
                          '/// Final output is observable')
        indexed = section('src/game_reader/queries.rs',
                          'fn record_unavailable_indexed_collision_details(',
                          'fn invalid_vector()')
        gate = section('src/game_reader/coordinator.rs',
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
mod cached {
    use super::*;
    thread_local!{static SAMPLE:Cell<Option<sampling::MatchSample>>=const{Cell::new(None)};
        static COMPLETE:Cell<bool>=const{Cell::new(true)};}
    pub fn current()->Option<sampling::MatchSample>{SAMPLE.get()}
    pub fn complete()->bool{COMPLETE.get()}
    pub fn unavailable(){COMPLETE.set(false);}
    pub fn install(s: sampling::MatchSample){SAMPLE.set(Some(s));COMPLETE.set(true);}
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
mod coordinator {
    use super::*;
    use super::sampling::MatchSample;
    static REVISION:AtomicU64=AtomicU64::new(0);
    fn packet_fence()->Option<(u64,u64,Instant)>{FENCE.get()}
    GATE
}
#[derive(Clone,Debug)] struct Detail {kind:u8,availability:u8}
mod queries {
    use super::*;
    use super::{cached,native};
    fn recording_enabled()->bool{true}
    fn unavailable_observation(){}
    unsafe fn admitted_object(_: *mut native::Object)->Option<u32>{
        (ACTIVE.get() && cached::complete()).then_some(1)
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
    cached::install(sample);FENCE.set(Some((1,0,sample.captured)));sample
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
    assert!(!cached::complete());
}
#[test] fn stops_fighter_reads_when_scene_changes_mid_capture(){
    reset();FAIL_AFTER.set(3);unsafe{queries::capture_battle_facts(0)};
    assert_eq!(READS.with(|r|r.borrow().clone()),vec!["slow_rate","world_move_seed","effective_button_on"]);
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
    cached::install(s);FENCE.set(Some((1,0,s.captured)));
    unsafe{queries::capture_battle_facts(0)};assert!(READS.with(|r|r.borrow().is_empty()));
}
'''
        harness = harness.replace('GATE', gate).replace('CAPTURE', capture).replace('INDEXED', indexed)
        with tempfile.TemporaryDirectory(prefix='kirby-capture-safety-') as directory:
            source = Path(directory) / 'capture.rs'
            binary = Path(directory) / 'capture-tests'
            source.write_text(harness)
            subprocess.run(['rustc', '--edition=2021', '--test', str(source), '-o', str(binary)], check=True)
            subprocess.run([str(binary)], check=True)


if __name__ == '__main__':
    unittest.main()
