//! Serialized menu and live editor saves. No SD work on the input/render/observation thread.
use kirby_assist_core::fighters::fighter_profiles::{presets::PresetSlot, profile_name, FighterProfiles, PROFILE_NAMES};
use kirby_assist_core::sequence_config::toml_format::{self, persist};
use kirby_assist_core::config::document::{read_bounded_bytes, CONFIG_PATH, FIGHTERS_PATH};
use kirby_assist_core::settings_menu::MenuPreferences;
use kirby_assist_core::sequence_config::{Catalog, Sequence};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};


pub(super) fn fighter_paths(kind: i32) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let name = profile_name(kind).ok_or("Unknown fighter profile")?;
    let (path, temp) = recovery_paths(name);
    let backup = path.with_extension("toml.menu.bak");
    Ok((path, temp, backup))
}

fn recovery_paths(name: &str) -> (PathBuf, PathBuf) {
    let path = PathBuf::from(format!("{FIGHTERS_PATH}/{name}.toml"));
    let temp = path.with_extension("toml.menu.tmp");
    (path, temp)
}
/// Stack allocation reserved for the save worker thread.
const WORKER_STACK_BYTES: usize = 2 * 1024 * 1024;
pub(super) use kirby_assist_core::shared::filesystem::is_not_found;
/// Immutable request data captured for one explicit save operation.
#[derive(Clone)]
pub(super) struct Job {
    /// Native fighter kind associated with this request.
    pub kind: i32,
    /// Preset category containing the selected choice.
    pub slot: PresetSlot,
    /// Index of the selected preset in the category.
    pub index: usize,
    /// Stable catalog identifier used to revalidate the selected recipe.
    pub choice: String,
    /// Optional persisted display-name override.
    pub name: Option<String>,
    /// Whether this request removes rather than updates the recipe.
    pub delete: bool,
    /// Whether a successful update should set the startup default.
    pub make_default: bool,
    /// Whether the selected catalog entry may be created by persistence.
    pub allow_new: bool,
    /// Value snapshot of the recipe to persist.
    pub sequence: Sequence,
    /// Optional fighter-tuning payload; present for tuning-only jobs.
    pub tuning: Option<kirby_assist_core::config::fighter::Tuning>,
}
/// What a result must report when its worker cannot deliver one itself.
#[derive(Clone, Copy)]
struct Identity {
    /// Fighter kind retained for a fallback failure message.
    kind: i32,
    /// Preset category retained for a fallback failure message.
    slot: PresetSlot,
    /// Selected catalog index retained for result correlation.
    index: usize,
    /// Whether the request represented deletion.
    delete: bool,
    /// Optional tuning payload identity.
    tuning: Option<kirby_assist_core::config::fighter::Tuning>,
}
impl Job {
    pub(super) fn tuning(kind: i32, value: kirby_assist_core::config::fighter::Tuning) -> Self {
        Self {
            kind, slot: PresetSlot::Neutral, index: 0, choice: String::new(), name: None,
            delete: false, make_default: false, allow_new: false, sequence: Sequence::default(),
            tuning: Some(value),
        }
    }

    /// Copies the fields needed to correlate an eventual completion.
    fn identity(&self) -> Identity {
        Identity {
            kind: self.kind,
            slot: self.slot,
            index: self.index,
            delete: self.delete,
            tuning: self.tuning,
        }
    }
}
/// Completion payload returned from the worker to the menu owner.
pub(super) struct ResultMessage {
    /// Stable catalog identifier of the completed recipe, if applicable.
    pub choice: Option<String>,
    /// Native fighter kind associated with the completed request.
    pub kind: i32,
    /// Preset category associated with the completed request.
    pub slot: PresetSlot,
    /// Catalog index associated with the completed request.
    pub index: usize,
    /// User-facing completion or failure status.
    pub message: String,
    /// Whether the file operation completed successfully.
    pub success: bool,
    /// Whether the operation deleted the selected recipe.
    pub deleted: bool,
    /// Written recipe snapshot used to reconcile current edits.
    pub snapshot: Option<(Sequence, Option<String>)>,
    /// Optional tuning payload associated with the operation.
    pub tuning: Option<kirby_assist_core::config::fighter::Tuning>,
}
impl ResultMessage {
    pub(super) fn from_job(job: Job, success: bool, message: String) -> Self {
        Self {
            message,
            success,
            snapshot: (success && !job.delete && job.tuning.is_none())
                .then_some((job.sequence, job.name)),
            choice: Some(job.choice),
            kind: job.kind,
            slot: job.slot,
            index: job.index,
            deleted: job.delete,
            tuning: job.tuning,
        }
    }

    /// Constructs a failure completion preserving request correlation fields.
    fn failure(identity: Identity, message: String) -> Self {
        Self {
            choice: None,
            kind: identity.kind,
            slot: identity.slot,
            index: identity.index,
            message,
            success: false,
            deleted: identity.delete,
            snapshot: None,
            tuning: identity.tuning,
        }
    }
}
// No pending snapshots/queue: explicit local saves start one temporary
// worker immediately. Retain its handle until exit; never detach a live
// Switch worker. A second save waits until completion is consumed.
/// Serializes explicit save requests across worker creation and result consumption.
static ACTIVE_SAVE: AtomicBool = AtomicBool::new(false);
static LIVE_SAVING: AtomicBool = AtomicBool::new(false);

pub(super) fn live_saving() -> bool {
    LIVE_SAVING.load(Ordering::Acquire)
}

pub(super) struct LiveAccess;

impl LiveAccess {
    pub(super) fn acquire() -> Result<Self, String> {
        claim_worker(true)?;
        LIVE_SAVING.store(true, Ordering::Release);
        drop(UI_SAVE_GATE.lock().unwrap_or_else(|e| e.into_inner()));
        Ok(Self)
    }
}

impl Drop for LiveAccess {
    fn drop(&mut self) {
        LIVE_SAVING.store(false, Ordering::Release);
        ACTIVE_SAVE.store(false, Ordering::Release);
    }
}
pub(super) enum Completion {
    Fighter(Box<ResultMessage>),
    Settings(Result<MenuPreferences, String>),
}

struct Worker {
    handle: std::thread::JoinHandle<Completion>,
    identity: Option<Identity>,
}
/// Owns the sole current save worker until its join completes.
static WORKER: Mutex<Option<Worker>> = Mutex::new(None);
// Only explicit saves and cached-text replacement use this gate; never inputs,
// detection or drawing. Check the active save under the gate to close the start/rebuild race.
/// Serializes explicit saves with cached-view replacement.
static UI_SAVE_GATE: Mutex<()> = Mutex::new(());

/// Acquires the short cached-UI edit gate only while no save is active.
pub(super) fn try_ui_edit() -> Option<std::sync::MutexGuard<'static, ()>> {
    if busy() {
        return None;
    }
    let guard = UI_SAVE_GATE.try_lock().ok()?;
    if busy() {
        None
    } else {
        Some(guard)
    }
}
/// Reads the save-in-progress flag with acquire ordering.
pub(super) fn busy() -> bool {
    ACTIVE_SAVE.load(Ordering::Acquire)
}
#[cfg(test)]
/// Serializes tests that access the process-wide worker state.
pub(super) static WORKER_TEST: Mutex<()> = Mutex::new(());
pub(super) fn has_result() -> bool {
    busy()
        && try_worker_lock(&WORKER).is_some_and(|slot| {
            slot.as_ref().is_some_and(|worker| worker.handle.is_finished())
        })
}
// A panicking worker may leave a poisoned slot. Recover it without ever waiting.
fn try_worker_lock<T>(slot: &Mutex<T>) -> Option<std::sync::MutexGuard<'_, T>> {
    match slot.try_lock() {
        Ok(guard) => Some(guard),
        Err(std::sync::TryLockError::Poisoned(error)) => Some(error.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

/// Joins only a finished worker, consumes its result, and releases the save gate.
pub(super) fn poll_completion() -> Option<Completion> {
    if !busy() {
        return None;
    }
    // Keep the gate through teardown. Only one poller can take the finished worker.
    let worker = {
        let mut slot = try_worker_lock(&WORKER)?;
        slot.take_if(|worker| worker.handle.is_finished())?
    };
    let result = worker.handle.join().unwrap_or_else(|_| {
        let error = "Save worker stopped unexpectedly; save not confirmed. Retry Save".into();
        match worker.identity {
            Some(id) => Completion::Fighter(Box::new(ResultMessage::failure(id, error))),
            None => Completion::Settings(Err(error)),
        }
    });
    ACTIVE_SAVE.store(false, Ordering::Release);
    Some(result)
}
#[cfg(test)]
pub(super) fn poll() -> Option<ResultMessage> {
    match poll_completion()? {
        Completion::Fighter(result) => Some(*result),
        Completion::Settings(_) => panic!("Expected a fighter save"),
    }
}

/// Claims the exclusive save state only for a connected menu controller.
fn claim_worker(available: bool) -> Result<(), &'static str> {
    if !available {
        return Err("Menu controller unavailable; reopen the menu to save");
    }
    ACTIVE_SAVE.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map(|_| ())
        .map_err(|_| "Save in progress; retry when it finishes")
}
/// Validates and starts one explicit save, returning immediate status text.
pub(super) fn request(job: Job, available: bool) -> String {
    #[cfg(test)]
    if let Some(operation) = *TEST_OPERATION.lock().unwrap_or_else(|e| e.into_inner()) {
        return request_with(job, available, operation);
    }
    request_with(job, available, |job| write_fighter(job.kind, |path, temp, backup| {
        write_recipe_paths(job, path, temp, backup)
    }))
}
#[cfg(test)]
type TestOperation = fn(&Job) -> Result<bool, String>;
/// Allows tests to substitute filesystem operations without touching the SD path.
#[cfg(test)]
pub(super) static TEST_OPERATION: Mutex<Option<TestOperation>> = Mutex::new(None);
/// Applies the save validation and worker path with an injectable operation.
fn request_with(job: Job, available: bool, operation: impl FnOnce(&Job) -> Result<bool, String> + Send + 'static) -> String {
    if job.tuning.is_none() && !job.delete {
        if usize::from(job.sequence.len) > kirby_assist_core::sequence_config::MAX_ACTIONS {
            return "Save failed: recipe exceeds the action limit".into();
        }
        if job.sequence.len == 0 && job.sequence.mode.is_none() && job.sequence.builtin.is_none() {
            return "Save failed: add an action or delay before saving".into();
        }
    }
    match start_worker(job, available, operation) {
        Ok(()) => "Saving now; keep Smash open until complete".into(),
        Err(message) => message,
    }
}

fn start_worker(job: Job, available: bool, operation: impl FnOnce(&Job) -> Result<bool, String> + Send + 'static) -> Result<(), String> {
    spawn_worker(available, Some(job.identity()), move || {
        let outcome = operation(&job);
        let message = completion_message(&job, &outcome);
        Completion::Fighter(Box::new(ResultMessage::from_job(job, outcome.is_ok(), message)))
    })
}

pub(super) fn request_settings(settings: MenuPreferences, available: bool) -> String {
    request_settings_at(PathBuf::from(CONFIG_PATH), settings, available)
}

fn request_settings_at(path: PathBuf, settings: MenuPreferences, available: bool) -> String {
    let result = spawn_worker(available, None, move || {
        Completion::Settings(write_settings(&path, settings).map(|()| settings))
    });
    result.err().unwrap_or_else(|| "Saving config.toml...".into())
}

fn spawn_worker(
    available: bool, identity: Option<Identity>, operation: impl FnOnce() -> Completion + Send + 'static,
) -> Result<(), String> {
    claim_worker(available)?;
    // Keep native thread ownership through completion. Detaching immediately
    // after creation overlapped the cached-menu destruction in crash reports.
    let Some(mut worker) = try_worker_lock(&WORKER) else {
        ACTIVE_SAVE.store(false, Ordering::Release);
        return Err("Save busy; retry Save".into());
    };
    let handle = std::thread::Builder::new()
        .name("menu-save".into())
        .stack_size(WORKER_STACK_BYTES)
        .spawn(move || {
            drop(UI_SAVE_GATE.lock().unwrap_or_else(|e| e.into_inner()));
            operation()
        });
    match handle {
        Ok(handle) => {
            *worker = Some(Worker { handle, identity });
            Ok(())
        }
        Err(error) => {
            ACTIVE_SAVE.store(false, Ordering::Release);
            Err(format!("Cannot start save worker: {error}"))
        }
    }
}
/// Maps the operation outcome and request flags to stable user-facing text.
fn completion_message(job: &Job, outcome: &Result<bool, String>) -> String {
    match outcome {
        Ok(false) => "Already saved; file unchanged".into(),
        Ok(true) if job.delete => "Deleted from fighter TOML".into(),
        Ok(true) if job.make_default => "Saved as startup default".into(),
        Ok(true) => "Saved to fighter TOML".into(),
        Err(error) => format!("Save failed: {error}"),
    }
}
pub(super) fn load_settings(path: &Path) -> Result<MenuPreferences, String> {
    let source = live_source(path, &path.with_extension("toml.menu.tmp"))?;
    MenuPreferences::parse(source.as_deref().unwrap_or_default())
}

fn write_settings(path: &Path, settings: MenuPreferences) -> Result<(), String> {
    ensure_parent_directory(path)?;
    let temp = path.with_extension("toml.menu.tmp");
    let original = live_source(path, &temp)?;
    let updated = settings.update(original.as_deref().unwrap_or_default())?;
    if let Some(source) = &original {
        if toml_format::same_document(source, &updated)? {
            return ensure_unchanged(path, source);
        }
    }
    if updated.len() as u64 > kirby_assist_core::sequence_config::MAX_FILE_BYTES {
        return Err("config.toml exceeds the save limit".into());
    }
    if MenuPreferences::parse(&updated)? != settings {
        return Err("Invalid menu settings".into());
    }
    publish_file(path, &temp, original.as_deref(), &updated, &path.with_extension("toml.menu.bak"))?;
    verify_saved_bytes(path, &updated)
}

/// Publish the validated catalog only after verifying the saved bytes.
fn write_fighter(
    kind: i32,
    commit: impl FnOnce(&Path, &Path, &Path) -> Result<(Catalog, bool), String>,
) -> Result<bool, String> {
    let (path, temp, backup) = fighter_paths(kind)?;
    let (catalog, changed) = commit(&path, &temp, &backup)?;
    if let Some(saved) = super::super::SEQUENCES.get() {
        let mut library = saved.lock().unwrap_or_else(|e| e.into_inner());
        library.replace_fighter(kind, catalog);
    }
    Ok(changed)
}

pub(super) fn live_source(path: &Path, temp: &Path) -> Result<Option<String>, String> {
    recover_paths(path, temp)?;
    if !exists(path)? {
        return Ok(None);
    }
    String::from_utf8(read_bounded(path)?).map(Some).map_err(|e| e.to_string())
}

/// Live editors keep the submitted bytes (including comments) as their next edit base.
pub(super) fn commit_live(
    paths: &(PathBuf, PathBuf, PathBuf), expected: &str, updated: &str,
) -> Result<(), String> {
    let (path, temp, backup) = paths;
    let original = live_source(path, temp)?;
    if original.as_deref().unwrap_or_default() != expected {
        return Err("Fighter TOML changed since loading; reload before saving".into());
    }
    if expected == updated {
        return ensure_source_unchanged(path, original.as_deref());
    }
    ensure_parent_directory(path)?;
    publish_file(path, temp, original.as_deref(), updated, backup)?;
    verify_saved_bytes(path, updated)
}

/// Recover an interrupted save, then read the live file and apply `update`.
fn read_updated(
    path: &Path,
    temp: &Path,
    update: impl FnOnce(&str) -> Result<String, String>,
) -> Result<(Option<String>, String), String> {
    ensure_parent_directory(path)?;
    let original = live_source(path, temp)?;
    let source = original.as_deref().unwrap_or("");
    let owner = path.file_stem().and_then(|name| name.to_str()).ok_or("Invalid fighter path")?;
    toml_format::validate_owner(source, Some(owner))?;
    let updated = update(source)?;
    toml_format::validate_owner(&updated, Some(owner))?;
    Ok((original, updated))
}
/// Applies tuning persistence and commits only after validating the full file.
#[cfg(test)]
fn write_tuning_paths(
    kind: i32,
    tuning: kirby_assist_core::config::fighter::Tuning,
    path: &Path,
    temp: &Path,
    backup: &Path,
) -> Result<(Catalog, bool), String> {
    write_recipe_paths(&Job::tuning(kind, tuning), path, temp, backup)
}

fn check_edit_base(source: &str, expected: &Catalog) -> Result<(), String> {
    let disk = Catalog::parse_toml(source)?;
    if disk.entries() != expected.entries() || disk.tuning != expected.tuning {
        return Err("Fighter changed since loading; reload before saving edits".into());
    }
    Ok(())
}

fn write_updated(
    kind: i32,
    path: &Path,
    temp: &Path,
    backup: &Path,
    update: impl FnOnce(&str) -> Result<String, String>,
) -> Result<(Catalog, bool), String> {
    // The single save worker publishes a new baseline only after verified replacement.
    let (original, updated) = read_updated(path, temp, |source| {
        if let Some(saved) = super::super::SEQUENCES.get() {
            let expected = saved.lock().map_err(|_| "Fighter catalog unavailable")?.for_fighter(kind);
            check_edit_base(source, &expected)?;
        }
        update(source)
    })?;
    let candidate = validated_catalog(&updated)?;
    if let Some(saved) = super::super::SEQUENCES.get() {
        let library = saved.lock().map_err(|_| "Fighter catalog unavailable")?;
        check_entry_limit(library.len(), library.fighter_entries(kind), candidate.len())?;
    }
    commit_candidate(path, temp, backup, original.as_deref(), &updated, candidate)
}

fn validated_catalog(source: &str) -> Result<Catalog, String> {
    let catalog = Catalog::parse_toml(source)?;
    catalog.validate(&FighterProfiles::default())?;
    Ok(catalog)
}

// The validated catalog can be published only if the live bytes still match.
fn verify_saved_bytes(path: &Path, expected: &str) -> Result<(), String> {
    let bytes = read_bounded(path)
        .map_err(|error| format!("Save reload failed; runtime not refreshed: {error}"))?;
    if bytes != expected.as_bytes() {
        return Err("Saved file changed before reload; runtime not refreshed. Retry Save".into());
    }
    Ok(())
}

fn read_bounded(path: &Path) -> Result<Vec<u8>, String> {
    fs::File::open(path).and_then(read_bounded_bytes)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?
        .ok_or_else(|| format!("{} exceeds the 512 KiB save limit", path.display()))
}
#[cfg(test)]
/// Test adapter returning only the parsed catalog from a recipe write.
fn write_paths(job: &Job, path: &Path, temp: &Path, backup_path: &Path) -> Result<Catalog, String> {
    write_recipe_paths(job, path, temp, backup_path).map(|(catalog, _)| catalog)
}
/// Validates and serializes recipe edits, then commits the verified replacement.
fn write_recipe_paths(
    job: &Job,
    path: &Path,
    temp: &Path,
    backup_path: &Path,
) -> Result<(Catalog, bool), String> {
    write_updated(job.kind, path, temp, backup_path, |original| update_job(original, job))
}
fn update_job(original: &str, job: &Job) -> Result<String, String> {
    if let Some(tuning) = job.tuning {
        return persist::update_tuning(original, job.kind, tuning);
    }
    let updated = if job.delete {
        persist::delete(original, job.kind, job.slot, &job.choice, job.allow_new)?
    } else {
        persist::update_named(
            original,
            job.kind,
            job.slot,
            &job.choice,
            job.sequence,
            job.allow_new,
            job.name.as_deref(),
        )?
    };
    if job.make_default && !job.delete {
        persist::set_default(&updated, job.kind, job.slot, &job.choice)
    } else {
        Ok(updated)
    }
}

/// Stage the full fighter file in memory, then commit one verified replacement.
fn write_batch_paths(jobs: &[Job], path: &Path, temp: &Path, backup: &Path)
    -> Result<(Catalog, bool), String>
{
    let kind = jobs.first().ok_or("No edits")?.kind;
    write_updated(kind, path, temp, backup, |original| {
        let mut edits = Vec::with_capacity(jobs.len());
        let mut tuning = None;
        for job in jobs {
            if job.kind != kind || job.delete || job.make_default {
                return Err("Invalid fighter save group".into());
            }
            if let Some(value) = job.tuning {
                if tuning.replace(value).is_some() {
                    return Err("Duplicate fighter settings in save group".into());
                }
            } else {
                edits.push(persist::RecipeEdit {
                    slot: job.slot, choice: &job.choice, sequence: &job.sequence,
                    allow_new: job.allow_new, name: job.name.as_deref(),
                });
            }
        }
        persist::update_batch(original, kind, &edits, tuning)
    })
}

pub(super) fn request_batch(jobs: std::sync::Arc<Vec<Job>>, available: bool) -> Result<(), String> {
    start_worker(jobs.first().ok_or("No edits")?.clone(), available, move |first| {
        write_fighter(first.kind, |path, temp, backup| write_batch_paths(&jobs, path, temp, backup))
    })
}
/// Rejects a commit when the live file changed since its initial read.
fn ensure_unchanged(path: &Path, original: &str) -> Result<(), String> {
    if read_bounded(path)? == original.as_bytes() {
        Ok(())
    } else {
        Err("Fighter TOML changed during save; retry".into())
    }
}
/// Write through an already opened file, close the native handle, then read the
/// bytes back before any rename or later step relies on them.
fn write_verified(
    mut file: fs::File,
    path: &Path,
    bytes: &[u8],
    verify_error: &str,
) -> Result<(), String> {
    // Skyline rejects writes past EOF; allocate the complete replacement first.
    file.set_len(bytes.len() as u64)
        .map_err(|e| format!("Cannot allocate {}: {e}", path.display()))?;
    file.write_all(bytes)
        .map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    file.sync_all()
        .map_err(|e| format!("Cannot flush {}: {e}", path.display()))?;
    drop(file);
    if read_bounded(path)? == bytes {
        Ok(())
    } else {
        Err(verify_error.into())
    }
}
/// Replace the live file with `updated`, keeping a verified backup of `original`.
/// Returns false, touching no file, when the update changes nothing.
#[cfg(test)]
fn commit_paths(
    path: &Path,
    temp: &Path,
    backup_path: &Path,
    original: &str,
    updated: &str,
) -> Result<bool, String> {
    commit_source_paths(path, temp, backup_path, Some(original), updated).map(|(_, changed)| changed)
}

fn ensure_source_unchanged(path: &Path, original: Option<&str>) -> Result<(), String> {
    match original {
        Some(source) => ensure_unchanged(path, source),
        None if !exists(path)? => Ok(()),
        None => Err("Fighter TOML changed during save; retry".into()),
    }
}

#[cfg(test)]
fn commit_source_paths(
    path: &Path, temp: &Path, backup_path: &Path, original: Option<&str>, updated: &str,
) -> Result<(Catalog, bool), String> {
    commit_candidate(path, temp, backup_path, original, updated, validated_catalog(updated)?)
}

fn commit_candidate(
    path: &Path,
    temp: &Path,
    backup_path: &Path,
    original: Option<&str>,
    updated: &str,
    candidate: Catalog,
) -> Result<(Catalog, bool), String> {
    // Compare the complete TOML, including extension fields outside the catalog.
    if let Some(source) = original {
        if source == updated || toml_format::same_document(source, updated).unwrap_or(false) {
            // A semantic no-op retains the original spelling and ordering.
            let saved = if source == updated { candidate } else { validated_catalog(source)? };
            ensure_unchanged(path, source)?;
            return Ok((saved, false));
        }
    }
    publish_file(path, temp, original, updated, backup_path)?;
    verify_saved_bytes(path, updated)?;
    Ok((candidate, true))
}

pub(super) fn check_entry_limit(total: usize, old: usize, new: usize) -> Result<(), String> {
    if new > old && total - old + new > kirby_assist_core::sequence_config::MAX_ENTRIES {
        return Err("Save exceeds the startup recipe limit".into());
    }
    Ok(())
}

// Only workers check disk usage. Shrinking a file must remain possible even over budget.
fn check_size_limit(path: &Path, old: usize, new: usize) -> Result<(), String> {
    use kirby_assist_core::config::document::{TEMPLATES_PATH, MAX_AGGREGATE_BYTES};
    if new <= old { return Ok(()); }
    let templates = Path::new(TEMPLATES_PATH);
    let fighters = Path::new(FIGHTERS_PATH);
    if path.parent() != Some(fighters) { return Ok(()); }
    check_projected_bytes(path, new, templates, fighters, MAX_AGGREGATE_BYTES)
}

fn check_projected_bytes(path: &Path, new: usize, templates: &Path, fighters: &Path, limit: u64) -> Result<(), String> {
    let paths = PROFILE_NAMES.iter().map(|name| fighters.join(format!("{name}.toml")));
    let mut bytes = new as u64;
    for other in std::iter::once(templates.to_owned()).chain(paths) {
        if other == path { continue; }
        match fs::metadata(&other) {
            Ok(meta) => bytes = bytes.saturating_add(meta.len()),
            Err(error) if is_not_found(&error) => continue,
            Err(error) => return Err(format!("Cannot inspect {}: {error}", other.display())),
        }
        if bytes > limit {
            return Err("Save exceeds the startup configuration size limit".into());
        }
    }
    Ok(())
}

fn verified_path(temp: &Path) -> PathBuf {
    temp.with_added_extension("verified")
}

fn publish_file(
    path: &Path,
    temp: &Path,
    original: Option<&str>,
    updated: &str,
    backup_path: &Path,
) -> Result<(), String> {
    check_size_limit(path, original.map_or(0, str::len), updated.len())?;
    // Refuse to reuse an unclaimed temporary file. Replacement preserves the
    // original under a recovery name when Switch cannot overwrite by rename.
    let temporary = OpenOptions::new()
        .write(true)
        // Skyline's Switch std backend tests create and create_new separately:
        // create_new alone returns raw FS result 514 for a missing file.
        .create(true)
        .truncate(false)
        .create_new(true)
        .open(temp)
        .map_err(|e| format!("Cannot create save temporary file: {e}"))?;
    let result = (|| {
        write_verified(temporary, temp, updated.as_bytes(), "Temporary file verification failed")?;
        ensure_source_unchanged(path, original)?;
        let Some(original) = original else {
            let verified = verified_path(temp);
            if exists(&verified)? { return Err("Previous verified save needs recovery".into()); }
            fs::rename(temp, &verified).map_err(|e| format!("Cannot mark verified save: {e}"))?;
            ensure_source_unchanged(path, None)?;
            return fs::rename(&verified, path).map_err(|e| format!("Cannot publish first save: {e}"));
        };
        let backup = OpenOptions::new().write(true).create(true).truncate(true).open(backup_path)
            .map_err(|e| format!("Cannot create backup: {e}"))?;
        write_verified(backup, backup_path, original.as_bytes(), "Backup verification failed")?;
        // Detect concurrent edits again after backup I/O.
        ensure_unchanged(path, original)?;
        replace_file(path, temp, original, |from, to| fs::rename(from, to))
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

/// Derives the rollback-marker path associated with a canonical save file.
fn recovery_path(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}.menu.rollback", path.file_name().unwrap_or_default().to_string_lossy()))
}
fn ensure_parent_directory(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create save directory {}: {e}", parent.display()))?;
    }
    Ok(())
}

fn exists(path: &Path) -> Result<bool, String> {
    kirby_assist_core::shared::filesystem::exists(path)
        .map_err(|e| format!("Cannot inspect {}: {e}", path.display()))
}
/// Bounded-reads and validates persisted sequence syntax.
fn validate_file(path: &Path, destination: &Path) -> Result<(), String> {
    let source = String::from_utf8(read_bounded(path)?).map_err(|e| e.to_string())?;
    if destination.file_name().is_some_and(|name| name == "config.toml") {
        return MenuPreferences::parse(&source).map(|_| ());
    }
    let owner = destination.file_stem().and_then(|s| s.to_str()).ok_or("Invalid fighter path")?;
    Catalog::parse_fighter_toml(&source, owner)?.validate(&FighterProfiles::default())
}
/// Restores or cleans an interrupted replacement before normal use.
pub(super) fn recover() {
    for name in PROFILE_NAMES {
        let (path, temp) = recovery_paths(name);
        if let Err(error) = recover_paths(&path, &temp) {
            #[cfg(test)]
            let _ = error;
            #[cfg(not(test))]
            skyline_log!("[kirby_assist] startup: save recovery for {name} deferred ({error})");
        }
    }
}
/// Reconciles a rollback marker with the live file and removes stale temporary data.
fn recover_paths(path: &Path, temp: &Path) -> Result<(), String> {
    let validate = |candidate: &Path| validate_file(candidate, path);
    let rollback = recovery_path(path);
    if !exists(&rollback)? {
        let verified = verified_path(temp);
        if exists(&verified)? {
            if exists(path)? {
                validate(path)?;
                fs::remove_file(&verified).map_err(|e| format!("Cannot clean verified save: {e}"))?;
            } else {
                validate(&verified)?;
                fs::rename(&verified, path).map_err(|e| format!("Cannot publish interrupted first save: {e}"))?;
            }
        }
        if exists(temp)? {
            if !exists(path)? {
                return Err(format!("Unverified draft retained at {}; review before retrying", temp.display()));
            } else {
                // An existing valid canonical file wins over an unfinished draft.
                validate(path)?;
                fs::remove_file(temp)
                    .map_err(|e| format!("Cannot remove interrupted save temporary file: {e}"))?;
            }
        }
        return Ok(());
    }
    if exists(path)? {
        validate(path).map_err(|e| {
            format!(
                "Interrupted menu save: live file invalid; original retained at {}: {e}",
                rollback.display()
            )
        })?;
        // A valid published file must still load if optional cleanup fails.
        // A later save retries cleanup before moving the live file again.
        let _ = fs::remove_file(&rollback);
    } else {
        validate(&rollback)?;
        fs::rename(&rollback, path).map_err(|e| format!("Cannot restore interrupted menu save: {e}"))?;
    }
    // The recovered/published file is valid. Cleanup must not disable the mod.
    let _ = fs::remove_file(temp);
    Ok(())
}
/// Replaces the live file, falling back to a recoverable rollback rename when needed.
fn replace_file<F>(path: &Path, temp: &Path, original: &str, mut rename: F) -> Result<(), String>
where
    F: FnMut(&Path, &Path) -> io::Result<()>,
{
    match rename(temp, path) {
        Ok(()) => return Ok(()),
        Err(e) if kirby_assist_core::shared::filesystem::already_exists(&e) => {}
        Err(e) => {
            return Err(format!(
                "Could not replace {}; original retained: {e}",
                path.display()
            ))
        }
    }
    let rollback = recovery_path(path);
    if exists(&rollback)? {
        return Err("Previous save recovery file exists; retry after recovery".into());
    }
    ensure_unchanged(path, original)?;
    rename(path, &rollback).map_err(|e| format!("Cannot preserve original before replacement: {e}"))?;
    if let Err(publish) = rename(temp, path) {
        return match rename(&rollback,path) {
            Ok(())=>Err(format!("Save failed; original restored: {publish}")),
            Err(restore)=>Err(format!("Save interrupted; original retained in {}. Restart to recover. Write: {publish}; restore: {restore}",rollback.display())),
        };
    }
    // The live file is already complete. A retained rollback is safe and is
    // cleaned up by startup/next-save recovery if this cleanup fails.
    let _ = fs::remove_file(&rollback);
    Ok(())
}

#[cfg(test)]
owned_menu_tests! { save;
    /// Filesystem-independent host regressions for save and recovery invariants.
    #[path = "../../../tests/unit/live/settings_menu/save.rs"]
    mod tests;
}
