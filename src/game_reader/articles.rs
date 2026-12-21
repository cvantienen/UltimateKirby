//! Fighter article slots explicitly named by skyline-smash d2ca90d lua_const.
//! Exclude reserved selectors, including Kirby's copy-dependent slots 0..24.
use super::{native, sampling::MatchSample};
use kirby_assist_core::fighters::fighter_kinds::*;

fn selectors(kind: i32) -> std::ops::Range<i32> {
    match kind {
        DONKEY_KONG | LUCINA | ROY | CHROM | IKE | SQUIRTLE | KOOPAG => 0..1,
        CAPTAIN_FALCON | JIGGLYPUFF | BOWSER | GANONDORF | DARK_PIT | CLOUD | RIDLEY | MII_BRAWLER
        | MII_ENEMY_G => 0..2,
        META_KNIGHT | WARIO | IVYSAUR | CHARIZARD | LUCARIO | SHULK | RYU | KEN => 0..3,
        YOSHI | LUIGI | PEACH | DAISY | ZELDA | MEWTWO | SONIC | ROSALINA_AND_LUMA | GRENINJA
        | INCINEROAR | PIRANHA_PLANT | TERRY => 0..4,
        SHEIK | DR_MARIO | OLIMAR | WOLF | LITTLE_MAC | CORRIN | MII_SWORDFIGHTER | SEPHIROTH | PYRA
        | KAZUYA => 0..5,
        MARIO | FOX | PIKACHU | PICHU | FALCO | PIT | PAC_MAN | BAYONETTA => 0..6,
        ROBIN | KING_K_ROOL => 0..7,
        NESS | YOUNG_LINK | ZERO_SUIT_SAMUS | WII_FIT_TRAINER | ICE_CLIMBERS_POPO | JOKER | MYTHRA | SORA => {
            0..8
        }
        LINK | SAMUS | MR_GAME_AND_WATCH | KING_DEDEDE | TOON_LINK | PALUTENA | BOWSER_JR | BYLETH => 0..9,
        DARK_SAMUS | DIDDY_KONG | LUCAS | ROB | SIMON | RICHTER | HERO | BANJO_AND_KAZOOIE => 0..10,
        DUCK_HUNT | INKLING => 0..12,
        MII_GUNNER => 0..14,
        SNAKE => 0..15,
        MEGA_MAN => 0..17,
        ISABELLE => 0..20,
        VILLAGER => 0..21,
        MIN_MIN => 0..22,
        STEVE => 0..24,
        KIRBY => 24..39,
        _ => 0..0,
    }
}

#[derive(Clone, Copy)]
pub struct Article {
    pub fighter: u32,
    pub selector: i32,
    pub count: i32,
    pub weapon: Option<u32>,
}

unsafe fn accessor(id: u32) -> Option<*mut native::Object> {
    if !native::is_active(id) {
        return None;
    }
    let object = native::module_accessor(id);
    (native::object_pointer_aligned(object) && native::battle_object_id(object) == id).then_some(object)
}

/// The unindexed getter proves one identity. The active count alone does not
/// establish valid article numbers for the indexed getter.
unsafe fn first(object: *mut native::Object, selector: i32) -> Option<u32> {
    let article = native::article_first(object, selector);
    if !native::object_pointer_aligned(article) {
        return None;
    }
    let id = u32::try_from(native::article_object_id(article)).ok()?;
    if id >> 28 != 1 || accessor(id).is_none() {
        return None;
    }
    (native::article_first(object, selector) == article
        && native::article_object_id(article) == u64::from(id))
    .then_some(id)
}

pub unsafe fn scan(sample: &MatchSample, mut visit: impl FnMut(Article)) {
    'fighters: for f in sample.fighters.iter().flatten().filter(|f| f.has_recording_pose()) {
        let Some(object) = accessor(f.id) else {
            continue;
        };
        if native::fighter_kind(f.id) != f.kind || native::status_kind(object) != f.status {
            continue;
        }
        for selector in selectors(f.kind) {
            if !native::article_exists(object, selector) {
                continue;
            }
            let count = native::article_active_count(object, selector);
            if count <= 0 {
                continue;
            }
            let weapon = first(object, selector);
            if accessor(f.id) != Some(object)
                || native::fighter_kind(f.id) != f.kind
                || native::status_kind(object) != f.status
            {
                continue 'fighters;
            }
            if native::article_exists(object, selector)
                && native::article_active_count(object, selector) == count
            {
                visit(Article {
                    fighter: f.id,
                    selector,
                    count,
                    weapon,
                });
            }
        }
        // The Pokémon Trainer is a linked weapon, not a generated fighter article.
        if matches!(f.kind, SQUIRTLE | IVYSAUR | CHARIZARD) && native::is_link(object, 0xc) {
            let raw = native::link_node_object_id(object, 0xc);
            let Ok(id) = u32::try_from(raw) else { continue };
            if id >> 28 == 1
                && accessor(id).is_some()
                && native::fighter_kind(id) == 0x1ca
                && accessor(f.id) == Some(object)
                && native::fighter_kind(f.id) == f.kind
                && native::is_link(object, 0xc)
                && native::link_node_object_id(object, 0xc) == raw
            {
                visit(Article {
                    fighter: f.id,
                    selector: -1,
                    count: 1,
                    weapon: Some(id),
                });
            }
        }
    }
}
