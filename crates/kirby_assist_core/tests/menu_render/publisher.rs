// Compile the native publisher itself.
struct PublicationAllocator;
thread_local! {
    static PUBLICATION_THREAD: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static RENDER_HEAP_OPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
static DROP_TARGET: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static DROP_THREAD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
#[global_allocator]
static PUBLICATION_ALLOCATOR: PublicationAllocator = PublicationAllocator;
unsafe impl std::alloc::GlobalAlloc for PublicationAllocator {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        let _ = PUBLICATION_THREAD.try_with(|role| {
            if role.get() == 1 {
                let _ = RENDER_HEAP_OPS.try_with(|count| count.set(count.get() + 1));
            }
        });
        std::alloc::System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        let _ = PUBLICATION_THREAD.try_with(|role| {
            if role.get() == 1 {
                let _ = RENDER_HEAP_OPS.try_with(|count| count.set(count.get() + 1));
            }
            if DROP_TARGET.compare_exchange(
                ptr as usize, 0,
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
            ).is_ok() {
                DROP_THREAD.store(role.get(), std::sync::atomic::Ordering::Relaxed);
            }
        });
        std::alloc::System.dealloc(ptr, layout);
    }
}
mod save {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard,
    };
    pub static BUSY: AtomicBool = AtomicBool::new(false);
    static GATE: Mutex<()> = Mutex::new(());
    pub fn busy() -> bool {
        BUSY.load(Ordering::Acquire)
    }
    pub fn try_ui_edit() -> Option<MutexGuard<'static, ()>> {
        if BUSY.load(Ordering::Acquire) {
            None
        } else {
            GATE.try_lock().ok()
        }
    }
}
mod publisher {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
        Arc, Mutex,
    };
    static TEST: Mutex<()> = Mutex::new(());
    static BATTLE_HUD: view::BattleHud = view::BattleHud::new();
    static VIEW: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
    static VIEW_GENERATION: AtomicU64 = AtomicU64::new(0);
    static DEFERRED_CLEAR: AtomicBool = AtomicBool::new(false);
    static MENU_VISIBLE: AtomicBool = AtomicBool::new(false);
    static REQUESTED_FIGHTER: AtomicI32 = AtomicI32::new(-1);
    static REQUESTED_REVISION: AtomicU64 = AtomicU64::new(0);
    static RENDER_VIEW: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
    include!("../../../kirby_assist/src/live/settings_menu/menu.rs");
    use publication::*;

    #[test]
    fn render_retains_complete_card_during_lock_contention_and_rejects_other_sessions() {
        let profiles = profiles();
        let p = profiles.profile(FIXTURE_KIND).unwrap();
        let mut m = MenuSelection::new(&p.menu_options);
        input(&mut m, p, 0, false);
        input(&mut m, p, MAPPER_MINUS, false);
        input(&mut m, p, 0, false);
        let original = Arc::new(view::build(p, &m, false, 7).unwrap());
        let published = Mutex::new(Some(original.clone()));
        let mut retained = None;
        assert!(Arc::ptr_eq(
            &render_snapshot(&published, &mut retained).unwrap(),
            &original
        ));
        {
            let _lock = published.lock().unwrap();
            let rendered = render_snapshot(&published, &mut retained).unwrap();
            assert!(Arc::ptr_eq(&rendered, &original));
            assert!(rendered.matches_session(p.fighter_kind, 7));
            assert!(!rendered.matches_session(p.fighter_kind + 1, 7));
            assert!(!rendered.matches_session(p.fighter_kind, 8));
        }
        m.revision += 1;
        let updated = Arc::new(view::build(p, &m, false, 7).unwrap());
        *published.lock().unwrap() = Some(updated.clone());
        assert!(Arc::ptr_eq(
            &render_snapshot(&published, &mut retained).unwrap(),
            &updated
        ));
        *published.lock().unwrap() = None;
        assert!(render_snapshot(&published, &mut retained).is_none());
    }

    fn reset_publication() {
        super::save::BUSY.store(false, Ordering::Release);
        DEFERRED_CLEAR.store(true, Ordering::Release);
        finish_deferred_clear();
        reclaim_retired_views();
        VIEW_GENERATION.store(0, Ordering::Release);
    }

    #[test]
    fn actual_publisher_retires_local_draw_owner_until_worker_can_destroy_it() {
        let _test = TEST.lock().unwrap();
        let profiles = profiles();
        let p = profiles.profile(FIXTURE_KIND).unwrap();
        for replacements in [0, 3] {
            reset_publication();
            let mut m = MenuSelection::new(&p.menu_options);
            m.menu_hidden = false;
            assert!(publish(p, &m, false));
            DROP_THREAD.store(0, Ordering::Relaxed);
            DROP_TARGET.store(VIEW.lock().unwrap().as_ref().unwrap().location.as_ptr() as usize, Ordering::Relaxed);
            let (ready, drawn_ready) = std::sync::mpsc::channel();
            let (cleared, view_cleared) = std::sync::mpsc::channel();
            let timeout = std::time::Duration::from_secs(5);
            std::thread::scope(|scope| {
                let render = scope.spawn(move || {
                    PUBLICATION_THREAD.with(|role| role.set(1));
                    RENDER_HEAP_OPS.with(|count| count.set(0));
                    let drawn = render_snapshot(&VIEW, &mut RENDER_VIEW.try_lock().unwrap()).unwrap();
                    PUBLICATION_THREAD.with(|role| role.set(0));
                    ready.send(()).unwrap();
                    view_cleared.recv_timeout(timeout).expect("publisher did not clear the view");
                    PUBLICATION_THREAD.with(|role| role.set(1));
                    drop(drawn);
                    assert_eq!(RENDER_HEAP_OPS.with(|count| count.get()), 0);
                    PUBLICATION_THREAD.with(|role| role.set(0));
                });
                drawn_ready.recv_timeout(timeout).expect("renderer did not acquire the view");
                // Rapid replacement retires the draw's old card; clearing also
                // releases RENDER_VIEW while its local draw owner is still alive.
                for _ in 0..replacements {
                    m.revision += 1;
                    assert!(publish(p, &m, false));
                }
                VIEW_GENERATION.fetch_add(1, Ordering::AcqRel);
                m.menu_hidden = true;
                assert!(publish(p, &m, false));
                assert!(RENDER_VIEW.lock().unwrap().is_none());
                reclaim_retired_views();
                assert_eq!(DROP_THREAD.load(Ordering::Relaxed), 0);
                cleared.send(()).unwrap();
                render.join().unwrap();
            });
            assert_eq!(DROP_THREAD.load(Ordering::Relaxed), 0);
            PUBLICATION_THREAD.with(|role| role.set(2));
            reclaim_retired_views();
            PUBLICATION_THREAD.with(|role| role.set(0));
            assert_eq!(DROP_THREAD.load(Ordering::Relaxed), 2);
            DROP_TARGET.store(0, Ordering::Relaxed);
        }
        reset_publication();
    }

    #[test]
    fn retirement_capacity_and_contention_defer_updates_and_clear_without_losing_owners() {
        let _test = TEST.lock().unwrap();
        reset_publication();
        let profiles = profiles();
        let p = profiles.profile(FIXTURE_KIND).unwrap();
        let mut m = MenuSelection::new(&p.menu_options);
        m.menu_hidden = false;
        assert!(publish(p, &m, false));
        let mut held = Vec::new();
        for _ in 0..RETIRED_VIEW_CAPACITY {
            held.push(VIEW.lock().unwrap().as_ref().unwrap().clone());
            m.revision += 1;
            assert!(publish(p, &m, false));
        }
        let local_draw = render_snapshot(&VIEW, &mut RENDER_VIEW.lock().unwrap()).unwrap();
        reclaim_retired_views();
        let revision = REQUESTED_REVISION.load(Ordering::Acquire);
        m.revision += 1;
        assert!(!publish(p, &m, false));
        assert_eq!(REQUESTED_REVISION.load(Ordering::Acquire), revision);
        m.menu_hidden = true;
        assert!(!publish(p, &m, false));
        assert!(DEFERRED_CLEAR.load(Ordering::Acquire));
        assert!(Arc::ptr_eq(VIEW.lock().unwrap().as_ref().unwrap(), &local_draw));
        assert!(Arc::ptr_eq(RENDER_VIEW.lock().unwrap().as_ref().unwrap(), &local_draw));
        drop(held);
        reclaim_retired_views();
        {
            let _busy = RETIRED_VIEWS.lock().unwrap();
            finish_deferred_clear();
            assert!(DEFERRED_CLEAR.load(Ordering::Acquire));
            m.menu_hidden = false;
            assert!(!publish(p, &m, false));
        }
        {
            let _busy = RENDER_VIEW.lock().unwrap();
            finish_deferred_clear();
            assert!(DEFERRED_CLEAR.load(Ordering::Acquire));
        }
        {
            let _busy = VIEW.lock().unwrap();
            finish_deferred_clear();
            assert!(DEFERRED_CLEAR.load(Ordering::Acquire));
        }
        finish_deferred_clear();
        assert!(!DEFERRED_CLEAR.load(Ordering::Acquire));
        assert!(VIEW.lock().unwrap().is_none());
        assert!(RENDER_VIEW.lock().unwrap().is_none());
        reclaim_retired_views();
        assert_eq!(Arc::strong_count(&local_draw), 2);
        drop(local_draw);
        reclaim_retired_views();
        assert!(RETIRED_VIEWS.lock().unwrap().iter().all(Option::is_none));
        assert!(publish(p, &m, false));
        reset_publication();
    }

    #[test]
    fn full_retirement_queue_defers_publication_before_allocating() {
        let _test = TEST.lock().unwrap();
        reset_publication();
        let profiles = profiles();
        let p = profiles.profile(FIXTURE_KIND).unwrap();
        let mut menu = MenuSelection::new(&p.menu_options);
        menu.menu_hidden = false;
        assert!(publish(p, &menu, false));
        let snapshot = VIEW.lock().unwrap().as_ref().unwrap().clone();
        for slot in RETIRED_VIEWS.lock().unwrap().iter_mut() {
            *slot = Some(snapshot.clone());
        }
        RENDER_HEAP_OPS.with(|count| count.set(0));
        PUBLICATION_THREAD.with(|role| role.set(1));
        let published = publish(p, &menu, false);
        PUBLICATION_THREAD.with(|role| role.set(0));
        assert!(!published);
        assert_eq!(RENDER_HEAP_OPS.with(|count| count.get()), 0);
        *RETIRED_VIEWS.lock().unwrap() = [const { None }; RETIRED_VIEW_CAPACITY];
        drop(snapshot);
        reset_publication();
    }

    #[test]
    fn hidden_mode_publication_does_not_wait_for_cached_menu_or_depend_on_l_hold() {
        let _test = TEST.lock().unwrap();
        use kirby_assist_core::config::button_bindings::Builtin;
        use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
        let profiles = profiles();
        let p = profiles.profile(FIXTURE_KIND).unwrap();
        let mut m = MenuSelection::new(&p.menu_options);
        m.menu_hidden = true;
        m.choices[PresetSlot::DpadUp as usize] =
            p.menu_options.list(PresetSlot::DpadUp).options.len()
                + Builtin::LModeSwap.visible_template_offset().unwrap();
        m.input(0, &p.menu_options);
        let lock = VIEW.lock().unwrap();
        publish_hud(&m, 2);
        assert!(BATTLE_HUD.current_when(false).is_none());
        let (_, first, _) = BATTLE_HUD.current_when(true).unwrap();
        assert_eq!(first.to_str().unwrap(), "Ledge");
        m.input(kirby_assist_core::manual_controls::DPAD_UP, &p.menu_options);
        assert!(m.l_spacing_selected());
        publish_hud(&m, 2);
        let (player, label, _) = BATTLE_HUD.current().unwrap();
        assert_eq!(player, 2);
        assert_eq!(label.to_str().unwrap(), "Spacing");
        m.input(MAPPER_L, &p.menu_options);
        publish_hud(&m, 2);
        assert_eq!(BATTLE_HUD.current().unwrap().1.as_ptr(), label.as_ptr());
        m.input(0, &p.menu_options);
        publish_hud(&m, 2);
        assert_eq!(BATTLE_HUD.current().unwrap().1.as_ptr(), label.as_ptr());
        let next = MenuSelection::new(&p.menu_options);
        publish_hud(&next, 0);
        assert_eq!(BATTLE_HUD.current().unwrap().0, 0);
        assert_eq!(BATTLE_HUD.current().unwrap().1.to_str().unwrap(), "Ledge");
        BATTLE_HUD.clear();
        drop(lock);
    }
    #[test]
    fn actual_publisher_builds_refreshes_and_retries_without_missing_scope_or_blocking() {
        let _test = TEST.lock().unwrap();
        let profiles = profiles();
        let p = profiles.profile(FIXTURE_KIND).unwrap();
        let mut m = MenuSelection::new(&p.menu_options);
        input(&mut m, p, 0, false);
        input(&mut m, p, MAPPER_MINUS, false);
        input(&mut m, p, 0, false);
        assert!(publish(p, &m, false));
        let pointer = VIEW.lock().unwrap().as_ref().unwrap().values[0]
            .line
            .as_ptr();
        super::save::BUSY.store(true, Ordering::Release);
        input(
            &mut m,
            p,
            MAPPER_L | kirby_assist_core::assistance::ledge_trap::DPAD_DOWN,
            false,
        );
        assert!(
            !publish(p, &m, false),
            "save lock defers snapshot replacement"
        );
        assert_eq!(
            VIEW.lock().unwrap().as_ref().unwrap().values[0]
                .line
                .as_ptr(),
            pointer
        );
        input(&mut m, p, 0, false);
        direct_command(&mut m, p, "Button bindings", false);
        input(&mut m, p, MAPPER_L, false);
        input(&mut m, p, MAPPER_L, false);
        assert!(m.button_menu);
        assert!(
            !publish(p, &m, false),
            "content replacement must respect the save gate"
        );
        {
            let view = VIEW.lock().unwrap();
            assert!(!view
                .as_ref()
                .unwrap()
                .matches_request(p.fighter_kind, m.revision, 0));
        }
        super::save::BUSY.store(false, Ordering::Release);
        assert!(publish(p, &m, false));
        {
            let locked = VIEW.lock().unwrap();
            assert!(
                !publish(p, &m, false),
                "a held snapshot lock must not block the input thread"
            );
            drop(locked);
        }
        assert!(publish(p, &m, false));
        input(&mut m, p, 0, false);
        input(&mut m, p, MAPPER_MINUS, false);
        assert!(publish(p, &m, false));
        assert!(!MENU_VISIBLE.load(Ordering::Acquire));
        assert!(VIEW.lock().unwrap().is_none());

        input(&mut m, p, 0, true);
        input(&mut m, p, MAPPER_MINUS, true);
        assert!(!m.menu_hidden);
        assert!(publish(p, &m, false));
        let published_revision = REQUESTED_REVISION.load(Ordering::Acquire);
        m.revision += 1;
        {
            let locked = VIEW.lock().unwrap();
            assert!(!publish(p, &m, false));
            assert_eq!(
                REQUESTED_REVISION.load(Ordering::Acquire),
                published_revision
            );
            assert!(locked.as_ref().unwrap().matches_session(p.fighter_kind, 0));
        }
        let rendered = VIEW.lock().unwrap().as_ref().unwrap().clone();
        assert!(
            publish(p, &m, false),
            "a retained render snapshot must not block replacement"
        );
        assert_eq!(rendered.revision, published_revision);
        assert_eq!(REQUESTED_REVISION.load(Ordering::Acquire), m.revision);
        super::save::BUSY.store(true, Ordering::Release);
        m.save_status = Some("Saving now; keep Smash open until complete".into());
        m.revision += 1;
        assert!(!publish(p, &m, false));
        {
            let locked = VIEW.lock().unwrap();
            let v = locked.as_ref().unwrap();
            assert!(
                v.matches_request(
                    REQUESTED_FIGHTER.load(Ordering::Acquire),
                    REQUESTED_REVISION.load(Ordering::Acquire),
                    VIEW_GENERATION.load(Ordering::Acquire),
                ),
                "an active Training save must retain its last published card"
            );
        }
        input(&mut m, p, 0, false);
        assert!(!publish(p, &m, false));
        {
            let locked = VIEW.lock().unwrap();
            assert!(
                locked.as_ref().unwrap().matches_request(
                    p.fighter_kind,
                    REQUESTED_REVISION.load(Ordering::Acquire),
                    0,
                ),
                "the same menu retains its completed snapshot while saving"
            );
        }
        super::save::BUSY.store(false, Ordering::Release);
        assert!(publish(p, &m, false));
    }
}
