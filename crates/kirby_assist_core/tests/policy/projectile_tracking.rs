use kirby_assist_core::shared::observations::projectiles::{ProjectileKey, Sources};

const SHOT: u32 = 0x10000021;

fn shot(sources: &Sources) -> ProjectileKey {
    sources.remember(SHOT);
    sources.iter().find(|key| key.id == SHOT).unwrap()
}

#[test]
fn tracker_retirement_and_reuse_have_fresh_generations_without_static_history_collisions() {
    let sources = Sources::new();
    let first = shot(&sources);
    sources.forget(SHOT);
    assert!(sources.iter().next().is_none());
    let second = shot(&sources);
    assert_ne!(first, second);
    sources.clear();
    let third = shot(&sources);
    assert_ne!(second, third);
    sources.remember(1);
    assert_eq!(sources.iter().count(), 1, "melee cannot enter the ring");
    for index in 0..50 {
        sources.remember(0x10000100 + index);
    }
    let old: Vec<_> = sources.iter().collect();
    assert_eq!(old.len(), 51);
    sources.forget(old[10].id);
    sources.remember(0x40000100);
    let current: Vec<_> = sources.iter().collect();
    assert_eq!(current.len(), 51);
    assert!(old
        .iter()
        .filter(|key| key.id != old[10].id)
        .all(|key| current.contains(key)));
}
