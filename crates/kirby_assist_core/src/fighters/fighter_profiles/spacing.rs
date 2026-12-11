//! Display-only, qualitative spacing estimates for the compiled response list.
//!
//! These describe the move's useful coverage, not the response's detection
//! radius or a guaranteed collision distance. Animation, opponent hurtboxes,
//! height and aerial drift prevent turning a hitbox radius into a universal
//! maximum. Keep numerical distances out until measured in world coordinates.
//! Nothing here gates an attack or reads live fighter/opponent state.
use super::presets::PresetSlot;
use crate::fighters::fighter_kinds as kind;

/// An empty hint deliberately leaves grabs, shield and automatic roll approaches
/// alone: their starting distance is not the move's final striking distance.
/// Fighter kind is the resolved profile kind, so fallback profiles stay coherent.
pub fn hint(fighter_kind: i32, slot: PresetSlot, choice: &str) -> &'static str {
    // Missile roll choices deliberately stay back instead of using the roll
    // approach, so retain their ranged hint even in that row.
    if matches!(
        choice,
        "homing_missile" | "super_missile" | "area_smash" | "projectile_fair"
    ) {
        return "~ranged / travel";
    }
    if slot == PresetSlot::Roll
        || matches!(choice, "shield" | "grab" | "shield_grab" | "shield_rear")
    {
        return "";
    }
    match choice {
        "nair" | "shield_nair" | "drop_nair" => nair_hint(fighter_kind),
        "down_tilt" | "down_tilt_shield" => down_tilt_hint(fighter_kind),
        "forward_tilt" | "poke" => forward_tilt_hint(fighter_kind),
        "stone" => "~close",
        "inhale" => "~close / front",
        "zair" | "shield_zair" => "~long / front",
        "bomb" => "~near ledge",
        "up_tilt" => "~close / above",
        "up_air" | "shield_up_air" => {
            if fighter_kind == kind::LITTLE_MAC {
                "~touching / above"
            } else {
                "~above"
            }
        }
        "forward_air" if fighter_kind == kind::ISABELLE => "~ranged / front",
        "forward_air" | "shield_fair" => "~mid / front",
        "bair" if fighter_kind == kind::YOSHI => "~close / rear",
        "slingshot" => "~ranged / front",
        "short_hop_dair" => short_hop_dair_hint(fighter_kind),
        "drop_fair" => "~front / offstage",
        "belly_flop" if slot == PresetSlot::Drop => "~below / offstage",
        "belly_flop" => "~mid",
        "party_popper" => "~close / front",
        "ghost" | "ghosts" => "~long",
        "down_smash" => "~mid / low",
        "forward_smash" | "low_forward_smash" => "~mid / front",
        "sweep" => "~mid / low",
        "shield_up_b" => "~close / above",
        // A new action without reviewed metadata should never inherit another
        // move's estimate just because it occupies the same menu row.
        _ => "~spacing?",
    }
}

// Per-move reach classes; a fighter outside a list takes that move's shorter default.
/// Returns the neutral-air reference hint.
fn nair_hint(fighter_kind: i32) -> &'static str {
    match fighter_kind {
        kind::LITTLE_MAC => "~touching", // Little Mac's intentionally tiny aerial.
        kind::DONKEY_KONG
        | kind::LINK
        | kind::SAMUS
        | kind::DARK_SAMUS
        | kind::BOWSER
        | kind::MARTH
        | kind::LUCINA
        | kind::GANONDORF
        | kind::ROY
        | kind::CHROM
        | kind::IKE
        | kind::CHARIZARD
        | kind::SONIC
        | kind::KING_DEDEDE
        | kind::ROB
        | kind::ROSALINA_AND_LUMA
        | kind::SHULK
        | kind::CLOUD
        | kind::CORRIN
        | kind::RIDLEY
        | kind::KING_K_ROOL => "~mid",
        _ => "~close",
    }
}
/// Returns the down-tilt reference hint.
fn down_tilt_hint(fighter_kind: i32) -> &'static str {
    match fighter_kind {
        kind::DONKEY_KONG
        | kind::LINK
        | kind::SAMUS
        | kind::DARK_SAMUS
        | kind::YOSHI
        | kind::KIRBY
        | kind::CAPTAIN_FALCON
        | kind::MARTH
        | kind::LUCINA
        | kind::GANONDORF
        | kind::MEWTWO
        | kind::ROY
        | kind::CHROM
        | kind::IKE
        | kind::IVYSAUR
        | kind::CHARIZARD
        | kind::KING_DEDEDE
        | kind::TOON_LINK
        | kind::GRENINJA
        | kind::PALUTENA
        | kind::ROBIN
        | kind::SHULK
        | kind::CLOUD
        | kind::CORRIN
        | kind::RIDLEY
        | kind::KING_K_ROOL
        | kind::ISABELLE
        | kind::MII_SWORDFIGHTER => "~mid / low",
        _ => "~close / low",
    }
}
/// Returns the forward-tilt reference hint.
fn forward_tilt_hint(fighter_kind: i32) -> &'static str {
    match fighter_kind {
        kind::DONKEY_KONG
        | kind::LINK
        | kind::SAMUS
        | kind::DARK_SAMUS
        | kind::MARTH
        | kind::LUCINA
        | kind::GANONDORF
        | kind::MEWTWO
        | kind::IKE
        | kind::CHARIZARD
        | kind::SHULK
        | kind::CLOUD
        | kind::CORRIN
        | kind::RIDLEY
        | kind::SIMON
        | kind::RICHTER
        | kind::KING_K_ROOL
        | kind::MII_SWORDFIGHTER => "~long",
        _ => "~mid",
    }
}
/// Returns the short-hop down-air reference hint.
fn short_hop_dair_hint(fighter_kind: i32) -> &'static str {
    match fighter_kind {
        kind::DARK_SAMUS
        | kind::NESS
        | kind::JIGGLYPUFF
        | kind::PEACH
        | kind::DAISY
        | kind::MARTH
        | kind::LUCINA
        | kind::YOUNG_LINK
        | kind::GANONDORF
        | kind::MEWTWO
        | kind::ROY
        | kind::CHROM
        | kind::MR_GAME_AND_WATCH
        | kind::META_KNIGHT
        | kind::PIT
        | kind::DARK_PIT
        | kind::ZERO_SUIT_SAMUS
        | kind::WARIO
        | kind::SNAKE
        | kind::IKE
        | kind::SQUIRTLE
        | kind::IVYSAUR
        | kind::CHARIZARD
        | kind::DIDDY_KONG
        | kind::LUCAS
        | kind::SONIC
        | kind::KING_DEDEDE
        | kind::OLIMAR
        | kind::LUCARIO
        | kind::ROB
        | kind::TOON_LINK
        | kind::WOLF
        | kind::VILLAGER
        | kind::MEGA_MAN
        | kind::WII_FIT_TRAINER
        | kind::ROSALINA_AND_LUMA
        | kind::LITTLE_MAC
        | kind::GRENINJA
        | kind::PALUTENA
        | kind::PAC_MAN
        | kind::ROBIN
        | kind::SHULK
        | kind::BOWSER_JR
        | kind::DUCK_HUNT
        | kind::RYU
        | kind::KEN
        | kind::CLOUD
        | kind::CORRIN
        | kind::BAYONETTA
        | kind::INKLING
        | kind::RIDLEY
        | kind::SIMON
        | kind::RICHTER
        | kind::KING_K_ROOL
        | kind::ISABELLE
        | kind::INCINEROAR
        | kind::SQUIRTLE_FIGHTER
        | kind::IVYSAUR_FIGHTER
        | kind::CHARIZARD_FIGHTER
        | kind::POKEMON_TRAINER
        | kind::PYRA_FIGHTER
        | kind::MYTHRA_FIGHTER
        | kind::ICE_CLIMBERS_POPO
        | kind::ICE_CLIMBERS_NANA => "~below / near edge",
        _ => "~below / offstage",
    }
}
