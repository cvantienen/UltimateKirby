#![allow(dead_code)]

#[path = "../../../src/game_reader/sampling.rs"]
mod sampling;
#[path = "../../../src/game_reader/recording.rs"]
mod recording;
#[path = "../../../src/game_reader/frame_clock.rs"]
mod frame_clock;
macro_rules! owned_recorder_tests {
    () => {
        mod loss_tests {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/unit/game_reader/recorder_loss.rs"));
        }
    };
}
#[path = "../../../src/game_reader/recorder.rs"]
mod recorder;

#[path = "."]
mod listener {
    use std::sync::{OnceLock, atomic::AtomicBool};
    use kirby_assist_core::{live_input::LiveConfig, shared::reliability::DecisionTrace};
    static CONFIG: OnceLock<LiveConfig> = OnceLock::new();
    static LOCAL_PARTICIPANT: AtomicBool = AtomicBool::new(false);
    static RUNTIME_ENABLED: AtomicBool = AtomicBool::new(false);
    static TRAINING_PASSTHROUGH: AtomicBool = AtomicBool::new(false);
    fn passive_execution() -> bool { false }
    mod game { pub use crate::recorder::status as recording_status; }
    mod mapper { pub enum Poll { Pass, Menu(()), Assist(()) } }
    struct Route { mapping_index: Option<i32>, fighter_kind: Option<i32> }
    struct Delivery { trace: DecisionTrace<128> }
    struct State { session_route: Route, delivery: Delivery }
    macro_rules! skyline_log { ($($arg:tt)*) => { let _ = format_args!($($arg)*); }; }
    #[allow(unused_variables)]
    #[path = "../../../src/live/diagnostic.rs"]
    mod diagnostic;
}
mod objects {
    pub(crate) fn clear() {}
}
mod battle_capture { pub(crate) fn packet_fence() -> Option<(u64, u64)> { None } }
mod coordinator {
    pub(crate) fn packet_fence() -> Option<(u64, u64, std::time::Instant)> { None }
}

use recorder::{SaveError, State};
use recording::{EndReason, Recording, HEADER_LEN};
use sampling::{MatchSample, CAPACITY};
use std::time::{Duration, Instant};

fn sample(now: Instant, generation: u64, update: u64) -> MatchSample {
    MatchSample { generation, update, captured: now, local: 1, context: Default::default(), stage_id: None,
        roster_ids: [None; CAPACITY], fighters: [None; CAPACITY] }
}

fn state(now: Instant, bytes: usize) -> State {
    State::new(Recording::new(bytes).unwrap(), now)
}

#[test]
fn configured_buffer_is_recycled_after_saving() {
    let now = Instant::now();
    let capacity = recording::DEFAULT_PAYLOAD_LIMIT;
    let mut state = state(now, capacity);
    for generation in [1, 2] {
        state.phase(true, now);
        state.observe(sample(now, generation, generation), now);
        state.ended(now);
        let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
        assert_eq!(buffer.generation(), Some(generation));
        assert_eq!(buffer.payload_limit(), capacity);
        assert_eq!(u64::from_le_bytes(buffer.as_bytes()[16..24].try_into().unwrap()), capacity as u64);
        state.complete(buffer, Ok(()));
    }
}

#[test]
fn pending_recording_is_preserved_instead_of_overwritten_by_next_match() {
    let now = Instant::now();
    let mut state = state(now, 2048);
    state.observe(sample(now, 1, 1), now);
    state.ended(now);
    state.phase(true, now);
    state.observe(sample(now, 2, 2), now);
    assert!(!state.status().recording);
    assert!(state.status().pending);
    assert_eq!(state.status().skipped, 1);
    assert!(state.take_job(now + Duration::from_secs(1), true).is_none());
    state.phase(false, now);
    let first = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(first.generation(), Some(1));
    assert_eq!(first.metrics().records, 1);
    let bytes = first.as_bytes().to_vec();
    state.complete(first, Err(SaveError::Active));
    let first = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(first.as_bytes(), bytes);
    state.complete(first, Ok(()));
    assert_eq!(state.status().saved, 1);
    state.observe(sample(now, 2, 3), now);
    assert!(!state.status().recording);
    state.observe(sample(now, 3, 4), now);
    assert!(state.status().recording);
}

#[test]
fn new_match_during_writer_retry_preserves_only_existing_recording() {
    let now = Instant::now();
    let mut state = state(now, 2048);
    state.observe(sample(now, 1, 1), now);
    state.ended(now);
    let first = state.take_job(now + Duration::from_secs(1), false).unwrap();
    let bytes = first.as_bytes().to_vec();
    state.phase(true, now);
    state.observe(sample(now, 2, 2), now);
    state.complete(first, Err(SaveError::Active));
    assert!(!state.status().recording);
    assert!(state.status().pending);
    state.observe(sample(now, 2, 3), now);
    state.ended(now);
    let first = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(first.as_bytes(), bytes);
    state.complete(first, Ok(()));
    assert!(state.take_job(now + Duration::from_secs(1), false).is_none());
}

#[test]
fn generation_rollover_seals_existing_recording_and_reports_skipped_match() {
    let now = Instant::now();
    let mut state = state(now, 2048);
    state.observe(sample(now, 1, 1), now);
    state.observe(sample(now, 2, 2), now);
    assert_eq!(state.status().samples, 1);
    assert!(!state.status().recording);
    assert_eq!(state.status().skipped, 1);
    state.phase(false, now);
    let first = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(first.generation(), Some(1));
    assert_eq!(first.finish_reason(), Some(EndReason::Interrupted));
    state.complete(first, Ok(()));
    state.observe(sample(now, 2, 3), now);
    assert!(!state.status().recording);
    state.observe(sample(now, 3, 4), now);
    assert!(state.status().recording);
}

#[test]
fn update_holes_and_post_truncation_callbacks_are_counted_once() {
    let now = Instant::now();
    let mut state = state(now, HEADER_LEN + 82);
    state.observe(sample(now, 1, 1), now);
    state.observe(sample(now, 1, 4), now);
    state.observe(sample(now, 1, 5), now);
    state.observe(sample(now, 1, 6), now);
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 4);
    assert_eq!(buffer.finish_reason(), Some(EndReason::Truncated));
    assert_eq!(u64::from_le_bytes(buffer.as_bytes()[56..64].try_into().unwrap()), 4);
}

#[test]
fn authoritative_result_is_saved_with_ties_even_after_truncation() {
    let now = Instant::now();
    let mut state = state(now, HEADER_LEN + 41);
    state.observe(sample(now, 1, 1), now);
    state.observe(sample(now, 1, 2), now);
    state.result(recording::MatchResult { winners: 0b10000100 });
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.finish_reason(), Some(EndReason::Truncated));
    assert_eq!(buffer.as_bytes()[13] & 16, 16);
    assert_eq!(buffer.as_bytes()[120], 0b10000100);
    state.complete(buffer, Ok(()));
    state.observe(sample(now, 2, 3), now);
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.as_bytes()[13] & 16, 0);
    assert_eq!(buffer.as_bytes()[120], 0);
}

#[test]
fn skipped_match_result_cannot_contaminate_pending_recording() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.result(recording::MatchResult { winners: 1 });
    state.ended(now);
    state.observe(sample(now, 2, 2), now);
    state.result(recording::MatchResult { winners: 2 });
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.generation(), Some(1));
    assert_eq!(buffer.as_bytes()[120], 1);
}

#[test]
fn skipped_battle_cannot_finalize_an_earlier_interrupted_match() {
    let now = Instant::now();
    let mut state = state(now, 2048);
    state.observe(sample(now, 1, 1), now);
    state.phase(false, now);
    state.phase(true, now);
    let skipped = sample(now, 2, 1);
    state.observe(skipped, now);
    assert_eq!(state.capture_action(&skipped), recorder::CaptureAction::Suspended);
    state.result(recording::MatchResult { winners: 2 });
    state.ended(now);
    let saved = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(saved.finish_reason(), Some(EndReason::Interrupted));
    assert_eq!(saved.as_bytes()[13] & 16, 0);
    state.complete(saved, Ok(()));
    assert_eq!(state.capture_action(&skipped), recorder::CaptureAction::Suspended);
    let next = sample(now, 3, 1);
    state.observe(next, now);
    assert_eq!(state.capture_action(&next), recorder::CaptureAction::Enrich);
}

#[test]
fn capture_retries_transient_rejections_but_suspends_after_truncation() {
    let now = Instant::now();
    let mut state = state(now, HEADER_LEN + 41);
    let first = sample(now, 1, 1);
    state.observe(first, now);
    assert_eq!(state.capture_action(&first), recorder::CaptureAction::Enrich);
    state.observe(first, now);
    assert_eq!(state.capture_action(&first), recorder::CaptureAction::Retry);
    let full = sample(now, 1, 2);
    state.observe(full, now);
    assert_eq!(state.capture_action(&full), recorder::CaptureAction::Suspended);
}

#[test]
fn late_verified_result_refines_interrupted_recording() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.end(now, EndReason::Interrupted);
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.finish_reason(), Some(EndReason::Ended));
}

#[test]
fn full_buffer_does_not_restart_before_verified_end() {
    let now = Instant::now();
    let mut state = state(now, HEADER_LEN + 41);
    state.observe(sample(now, 7, 1), now);
    state.observe(sample(now, 7, 2), now);
    assert!(!state.status().recording);
    assert!(!state.status().pending);
    state.observe(sample(now, 7, 3), now);
    assert_eq!(state.status().capture_error, Some("recording full"));
    assert!(!state.status().recording);
    state.end(now, EndReason::Interrupted);
    assert_eq!(state.status().capture_error, None);
    assert_eq!(state.status().quality.unwrap().end_reason, Some(EndReason::Truncated));
    assert!(state.take_job(now + Duration::from_secs(2), true).is_none());
    state.phase(false, now);
    let buffer = state.take_job(now + Duration::from_millis(500), false).unwrap();
    assert_eq!(buffer.finish_reason(), Some(EndReason::Truncated));
    assert_eq!(buffer.metrics().records, 1);
    assert_eq!(buffer.generation(), Some(7));
}

#[test]
fn repeated_end_and_idle_observations_do_not_extend_grace() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.end(now, EndReason::Interrupted);
    state.phase(false, now);
    state.end(now + Duration::from_millis(400), EndReason::Interrupted);
    state.phase(false, now + Duration::from_millis(400));
    assert!(state.take_job(now + Duration::from_millis(499), false).is_none());
    assert!(state.take_job(now + Duration::from_millis(500), false).is_some());
}

#[test]
fn timeout_seals_without_authorizing_save_or_native_reads() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.timeout(now + Duration::from_millis(249));
    assert!(state.status().recording);
    state.timeout(now + Duration::from_millis(250));
    assert!(!state.status().pending);
    assert!(state.status().recording);
    assert!(state.take_job(now + Duration::from_secs(10), false).is_none());
    state.phase(false, now + Duration::from_secs(10));
    state.timeout(now + Duration::from_secs(10));
    assert!(state.status().pending);
    assert!(state.take_job(now + Duration::from_millis(10499), false).is_none());
    assert!(state.take_job(now + Duration::from_millis(10500), false).is_some());
}

#[test]
fn pending_and_writing_skip_callbacks_and_reuse_single_allocation() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.end(now, EndReason::Interrupted);
    state.observe(sample(now, 2, 1), now);
    state.phase(false, now);
    let buffer = state.take_job(now + Duration::from_millis(500), false).unwrap();
    let pointer = buffer.as_bytes().as_ptr();
    let capacity = buffer.allocated_capacity();
    state.observe(sample(now, 2, 2), now);
    assert_eq!(state.status().skipped, 2);
    assert!(state.take_job(now + Duration::from_secs(1), false).is_none());
    state.complete(buffer, Err(SaveError::Active));
    assert!(state.status().pending);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.as_bytes().as_ptr(), pointer);
    state.complete(buffer, Ok(()));
    assert_eq!(state.status().saved, 1);
    state.observe(sample(now, 3, 1), now);
    state.end(now, EndReason::Interrupted);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.as_bytes().as_ptr(), pointer);
    assert_eq!(buffer.allocated_capacity(), capacity);
    assert_eq!(buffer.generation(), Some(3));
    state.complete(buffer, Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "test failure"))));
    assert_eq!(state.status().failed, 1);
    assert!(state.status().pending);
    assert_eq!(state.status().last_error, Some(std::io::ErrorKind::PermissionDenied));
}

#[test]
fn generation_change_preserves_old_recording_and_skips_new_session() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 10, 1), now);
    state.observe(sample(now, 11, 1), now);
    assert!(state.status().pending);
    assert_eq!(state.status().skipped, 1);
    state.end(now, EndReason::Interrupted);
    state.phase(false, now);
    let buffer = state.take_job(now + Duration::from_millis(500), false).unwrap();
    assert_eq!(buffer.generation(), Some(10));
    assert_eq!(buffer.metrics().records, 1);
    assert_eq!(buffer.finish_reason(), Some(EndReason::Interrupted));
}

#[test]
fn rejected_sample_is_counted_without_destroying_recording() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 2), now);
    state.observe(sample(now, 1, 1), now);
    assert!(state.status().recording);
    assert_eq!(state.status().skipped, 1);
    state.end(now, EndReason::Interrupted);
    state.phase(false, now);
    let buffer = state.take_job(now + Duration::from_millis(500), false).unwrap();
    assert_eq!(buffer.metrics().records, 1);
    assert_eq!(buffer.metrics().omitted_callbacks, 1);
}

#[test]
fn verified_result_is_ended_and_repeated_end_does_not_replace_reason() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.end(now, EndReason::Ended);
    state.end(now + Duration::from_millis(400), EndReason::Interrupted);
    state.phase(false, now);
    let buffer = state.take_job(now + Duration::from_millis(500), false).unwrap();
    assert_eq!(buffer.finish_reason(), Some(EndReason::Ended));
    assert_eq!(buffer.metrics().records, 1);
    state.complete(buffer, Ok(()));
    state.end(now + Duration::from_secs(1), EndReason::Ended);
    assert_eq!(state.status().saved, 1);
    assert!(!state.status().pending);
}

#[test]
fn verified_result_releases_save_gate_without_another_phase_callback() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.ended(now);
    assert!(!state.status().waiting_for_idle);
    state.ended(now + Duration::from_millis(400));
    assert!(state.take_job(now + Duration::from_millis(499), false).is_none());
    let buffer = state.take_job(now + Duration::from_millis(500), false).unwrap();
    assert_eq!(buffer.finish_reason(), Some(EndReason::Ended));
    state.complete(buffer, Ok(()));
    state.phase(true, now + Duration::from_secs(1));
    state.observe(sample(now + Duration::from_secs(1), 2, 1), now + Duration::from_secs(1));
    assert!(state.status().recording);
    state.ended(now + Duration::from_secs(2));
    assert!(state.take_job(now + Duration::from_millis(2500), true).is_none());
    let buffer = state.take_job(now + Duration::from_millis(2500), false).unwrap();
    assert_eq!(buffer.generation(), Some(2));
    state.complete(buffer, Ok(()));
    assert_eq!(state.status().saved, 2);
}

#[test]
fn active_gate_blocks_ready_job_and_new_idle_phase_restarts_grace() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.end(now, EndReason::Interrupted);
    state.phase(false, now);
    assert!(state.take_job(now + Duration::from_secs(1), true).is_none());
    state.phase(true, now + Duration::from_secs(1));
    state.phase(false, now + Duration::from_secs(2));
    assert!(state.take_job(now + Duration::from_millis(2499), false).is_none());
    assert!(state.take_job(now + Duration::from_millis(2500), false).is_some());
}

#[test]
fn readable_save_names_handle_calendar_dates_without_sequence_suffixes() {
    assert_eq!(recorder::filename(Duration::ZERO, false), "battle_1970-01-01_00-00-00_UTC.bin");
    assert_eq!(recorder::filename(Duration::from_secs(951_782_400), false), "battle_2000-02-29_00-00-00_UTC.bin");
    assert_eq!(recorder::filename(Duration::from_millis(1_704_067_200_123), true), "battle_2024-01-01_00-00-00.123_UTC.bin");
}

#[test]
fn filename_collision_preserves_saved_recording_and_uses_timestamp_precision() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(format!("kirby-battle-collision-test-{}", std::process::id()));
    assert!(!directory.exists());
    let stamp = Duration::from_millis(1_704_067_200_123);
    let path = directory.to_str().unwrap();
    recorder::save_to_at(path, b"first", || false, stamp).map_err(|_| "first save").unwrap();
    recorder::save_to_at(path, b"second", || false, stamp).map_err(|_| "second save").unwrap();
    recorder::save_to_at(path, b"third", || false, stamp).map_err(|_| "third save").unwrap();
    assert_eq!(std::fs::read(directory.join(recorder::filename(stamp, true).replace(".bin", "_2.bin"))).unwrap(), b"third");
    assert_eq!(std::fs::read(directory.join(recorder::filename(stamp, false))).unwrap(), b"first");
    assert_eq!(std::fs::read(directory.join(recorder::filename(stamp, true))).unwrap(), b"second");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn interrupted_save_cleans_only_its_own_temporary_files_on_idle_retry() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(format!("kirby-save-retry-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.to_str().unwrap();
    let name = recorder::filename(Duration::ZERO, false);
    let pending = dir.join(format!("{name}.tmp"));
    let unrelated = dir.join("unrelated.tmp");
    std::fs::write(&unrelated, b"keep").unwrap();
    let mut unfinished = Vec::new();
    let mut save = |active: &dyn Fn() -> bool| {
        recorder::save_files(path, b"match", None, &mut unfinished, active, Duration::ZERO)
    };
    assert!(matches!(save(&|| pending.exists()), Err(SaveError::Active)));
    assert!(matches!(save(&|| true), Err(SaveError::Active)));
    assert!(pending.exists());
    let saved = save(&|| false).map_err(|_| "idle retry failed").unwrap();
    assert_eq!(&*saved, name);
    assert!(!pending.exists());
    assert!(!dir.join(format!("{name}.tmp")).exists());
    assert_eq!(std::fs::read(dir.join(name)).unwrap(), b"match");
    assert_eq!(std::fs::read(unrelated).unwrap(), b"keep");
    assert!(unfinished.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sd_worker_writes_exact_bytes_and_active_gate_creates_no_files() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(format!("kirby-battle-save-test-{}", std::process::id()));
    assert!(!directory.exists());
    let path = directory.to_str().unwrap();
    assert!(matches!(recorder::save_to(path, b"record", || true), Err(SaveError::Active)));
    assert!(!directory.exists());
    let result = (|| {
        // Exercise multiple complete write and verification blocks and a short tail.
        let bytes: Vec<u8> = (0..1_048_593).map(|i| (i % 251) as u8).collect();
        let polls = std::cell::Cell::new(0);
        recorder::save_to(path, &bytes, || {
            polls.set(polls.get() + 1);
            false
        }).map_err(|_| "save failed")?;
        assert!(polls.get() < 40, "too many SD operations for one MiB");
        let files = std::fs::read_dir(&directory).map_err(|_| "directory missing")?
            .collect::<Result<Vec<_>, _>>().map_err(|_| "listing failed")?;
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path().extension().unwrap(), "bin");
        assert_eq!(std::fs::read(files[0].path()).unwrap(), bytes);
        Ok::<(), &str>(())
    })();
    if directory.exists() { std::fs::remove_dir_all(&directory).unwrap(); }
    result.unwrap();
}

#[test]
fn skipped_match_does_not_start_a_partial_log_after_pending_save_finishes() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.end(now, EndReason::Ended);
    state.phase(false, now);
    let buffer = state.take_job(now + Duration::from_millis(500), false).unwrap();
    state.observe(sample(now, 2, 1), now);
    state.complete(buffer, Ok(()));
    state.observe(sample(now, 2, 2), now);
    assert!(!state.status().recording);
    state.observe(sample(now, 3, 1), now);
    assert!(state.status().recording);
}

#[test]
fn active_pause_preserves_recording_until_resumed_callbacks() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.timeout(now + Duration::from_secs(2));
    assert!(state.status().recording);
    assert!(!state.status().pending);
    state.observe(sample(now, 1, 2), now + Duration::from_secs(2));
    state.end(now + Duration::from_secs(2), EndReason::Ended);
    state.phase(false, now + Duration::from_secs(2));
    let buffer = state.take_job(now + Duration::from_millis(2500), false).unwrap();
    assert_eq!(buffer.metrics().records, 2);
    assert_eq!(buffer.metrics().gaps, 1);
    assert_eq!(buffer.finish_reason(), Some(EndReason::Ended));
}

#[test]
fn failed_sd_save_preserves_bytes_and_retries_only_after_backoff() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.end(now, EndReason::Ended);
    state.phase(false, now);
    let buffer = state.take_job(now + Duration::from_millis(500), false).unwrap();
    let bytes = buffer.as_bytes().to_vec();
    state.complete(buffer, Err(SaveError::Io(std::io::Error::from_raw_os_error(514))));
    assert!(state.status().pending);
    assert_eq!(state.status().last_os_error, Some(514));
    assert!(state.take_job(Instant::now(), false).is_none());
    let buffer = state.take_job(Instant::now() + Duration::from_secs(6), false).unwrap();
    assert_eq!(buffer.as_bytes(), bytes);
    state.complete(buffer, Ok(()));
    assert_eq!(state.status().saved, 1);
    assert!(state.status().last_error.is_none());
}

#[test]
fn native_sd_export_allocates_file_before_writing_or_publishing() {
    let source = include_str!("../../../src/game_reader/recorder.rs");
    let save = source.split("pub(super) fn save_to(").nth(1).unwrap();
    // Host std implies create for create_new; Skyline requires both explicitly.
    assert!(save.contains(".create(true).create_new(true).open(&temporary)"));
    let write = save.split("fn write_verified(").nth(1).unwrap();
    assert!(write.find("file.set_len(end)").unwrap() < write.find("file.write_all(chunk)").unwrap());
    assert!(write.find("file.sync_all()").unwrap() < write.find("verification.read_exact").unwrap());
    let streamed = include_str!("../../../src/game_reader/match_writer.rs");
    for writer in [save, streamed] {
        assert!(writer.find("write_verified(").unwrap() < writer.find("fs::rename(").unwrap());
    }
}

#[test]
fn recorder_diagnostics_distinguish_no_samples_recording_and_waiting_idle() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    assert_eq!(state.status().samples, 0);
    state.observe(sample(now, 1, 1), now);
    assert_eq!(state.status().samples, 1);
    assert_eq!(state.status().records, 1);
    state.end(now, EndReason::Ended);
    assert!(state.status().waiting_for_idle);
    state.phase(false, now);
    assert!(!state.status().waiting_for_idle);
}

#[test]
fn go_false_is_observed_before_empty_roster_rejects_phase() {
    let source = include_str!("../../../src/game_reader/reads/identity.rs");
    let phase = source.split("unsafe fn battle_phase()").nth(1).unwrap()
        .split("unsafe fn recording_match_result").next().unwrap();
    assert!(phase.find("BattlePhase::Idle").unwrap() < phase.find("game::entry_count(manager)").unwrap());
}

#[test]
fn rejected_callback_exposes_capture_error_without_discarding_prior_records() {
    let now = Instant::now();
    let mut state = state(now, 1024);
    state.observe(sample(now, 1, 1), now);
    state.observe(sample(now, 1, 1), now);
    assert_eq!(state.status().capture_error, Some("sample update out of order"));
    assert_eq!(state.status().records, 1);
    state.observe(sample(now, 1, 2), now);
    assert!(state.status().capture_error.is_none());
    assert_eq!(state.status().records, 2);
}

#[test]
fn observed_sample_counter_restarts_for_each_match_but_saved_total_remains() {
    let now = Instant::now();
    let mut state = state(now, 4096);
    state.observe(sample(now, 7, 1), now);
    state.observe(sample(now + Duration::from_millis(1), 7, 2), now + Duration::from_millis(1));
    assert_eq!(state.status().samples, 2);
    state.ended(now + Duration::from_millis(2));
    let buffer = state.take_job(now + Duration::from_secs(2), false).unwrap();
    state.complete(buffer, Ok(()));
    state.phase(true, now + Duration::from_secs(3));
    let captured = Instant::now();
    state.observe(sample(captured, 8, 1), captured);
    assert_eq!(state.status().samples, 1);
    assert_eq!(state.status().records, 1);
    assert_eq!(state.status().saved, 1);
}

#[test]
fn quality_tracks_observation_timing_without_inventing_simulation_frames() {
    let now = Instant::now();
    let earlier = now - Duration::from_millis(8);
    let mut state = state(now, 4096);
    state.observe(sample(earlier, 9, 1), earlier);
    state.observe(sample(now, 9, 2), now);
    state.observe(sample(now, 9, 2), now);
    state.observe(sample(now - Duration::from_secs(1), 9, 3), now);
    let quality = state.status().quality.unwrap();
    assert_eq!(quality.generation, 9);
    assert_eq!(quality.metrics.records, 2);
    assert_eq!(quality.duplicate_updates, 1);
    assert_eq!(quality.stale, 1);
    assert_eq!(quality.longest_interval_us, 8000);
}

#[test]
fn retained_capture_saves_self_contained_binary() {
    let now = Instant::now();
    let mut state = state(now, 4096);
    let mut observation = sample(now, 12, 1);
    observation.stage_id = Some(42);
    state.phase(true, now);
    state.observe(observation, now);
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    let quality = state.status().quality.unwrap();
    assert_eq!(quality.stage, Some(42));
    assert_eq!(quality.used_bytes, buffer.as_bytes().len());
    assert_eq!(quality.capacity, 4096);
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(format!("kirby-descriptive-save-{}", std::process::id()));
    let name = recorder::save_files(directory.to_str().unwrap(), buffer.as_bytes(), Some(quality),
        &mut Vec::new(), || false, Duration::ZERO).map_err(|_| "save failed").unwrap();
    assert_eq!(&*name, "battle_1970-01-01_00-00-00_UTC_match-12_stage-42_0m00s_ended.bin");
    assert_eq!(std::fs::read(directory.join(&*name)).unwrap(), buffer.as_bytes());
    assert!(!directory.join(format!("{name}.quality.txt")).exists());
    assert_eq!(u64::from_le_bytes(buffer.as_bytes()[128..136].try_into().unwrap()), 1);
    std::fs::remove_dir_all(directory).unwrap();
}

#[path = "../../../src/game_reader/controller.rs"]
mod controller;
#[path = "../../../src/game_reader/controller_capture.rs"]
mod controller_capture;
use recording::LocalPacket;
thread_local! {
    static CAPTURE_GENERATION: std::cell::Cell<Option<(u64, u64)>> = const { std::cell::Cell::new(None) };
    static PACKET: std::cell::Cell<Option<LocalPacket>> = const { std::cell::Cell::new(None) };
    static LOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn recording_packet_fence() -> Option<(u64, u64)> { CAPTURE_GENERATION.get() }
fn local_packet(packet: LocalPacket, _: Option<u32>) { PACKET.set(Some(packet)); }
fn local_packet_dropped() { LOST.set(true); }

#[test]
fn standalone_recorder_copies_both_sides_of_mapping_and_rejects_changed_generation() {
    // The pinned controller prefix contains only integers, floats and byte arrays.
    let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
    pad.connected = 1;
    pad.current_buttons = 3;
    pad.left_stick_y = -0.75;
    let mut wrapper: [*mut controller::Controller; 3] = [std::ptr::null_mut(), std::ptr::null_mut(), &mut pad];
    let wrapper = wrapper.as_mut_ptr().cast();
    let mut mapped = controller::MappedInputs { buttons: 0, left_x: 0, left_y: 0, right_x: 0, right_y: 0 };
    let output = std::ptr::addr_of_mut!(mapped).cast();
    CAPTURE_GENERATION.set(Some((7, 0)));
    let capture = unsafe { controller_capture::begin(wrapper, 0, output) };
    mapped.buttons = 8;
    drop(capture);
    let packet = PACKET.take().unwrap();
    assert_eq!(packet.fence, (7, 0));
    let observation = packet.observation;
    assert!(observation.detached);
    assert_eq!(observation.physical.unwrap().sticks[1], -0.75);
    assert_eq!(observation.physical.unwrap().buttons, 3);
    assert_eq!(observation.mapped.unwrap().buttons, u64::from(mapped.buttons));
    assert_eq!(pad.current_buttons, 3);
    let capture = unsafe { controller_capture::begin(wrapper, 0, output) };
    CAPTURE_GENERATION.set(Some((8, 0)));
    drop(capture);
    assert!(PACKET.take().is_none() && LOST.get());
}
