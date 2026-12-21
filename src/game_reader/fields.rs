//! Read-only, fighter-specific instance selectors from skyline-smash d2ca90d.
//! Work IDs overlap across kinds. Never use the selected costume or copied ability
//! to choose a fighter's allocation layout.
use kirby_assist_core::{fighters::fighter_kinds as kind, recording_schema::Query};

type Fields = &'static [(Query, i32)];
const FIGHTERS: &[(i32, Fields)] = &[
    (
        kind::KAZUYA,
        &[
            (Query::KazuyaRageCount, 0x100000ca),
            (Query::KazuyaRageAttack, 0x200000e9),
            (Query::KazuyaNeutralDisabled, 0x200000ec),
            (Query::KazuyaAirUpDisabled, 0x200000eb),
            (Query::KazuyaAirSideDisabled, 0x200000ea),
        ],
    ),
    (
        kind::KING_K_ROOL,
        &[
            (Query::KroolWaistLife, 0x4d),
            (Query::KroolWaistCracks, 0x100000c3),
        ],
    ),
    (
        kind::MII_GUNNER,
        &[
            (Query::GunnerAbsorberPower, 0x51),
            (Query::GunnerChargeCount, 0x100000c0),
        ],
    ),
    (
        kind::LINK,
        &[
            (Query::LinkWaitShieldDamage, 0x50),
            (Query::LinkDownAirHits, 0x100000be),
        ],
    ),
    (
        kind::VILLAGER,
        &[
            (Query::VillagerSideLockout, 0x100000cb),
            (Query::VillagerUpDamage, 0x4f),
        ],
    ),
    (kind::PIRANHA_PLANT, &[(Query::PlantSideCount, 0x100000be)]),
    (
        kind::PIT,
        &[(Query::PitShieldDamage, 0x4d), (Query::PitDownCharge, 0x100000bd)],
    ),
    (kind::GRENINJA, &[(Query::GreninjaNeutralCharge, 0x4c)]),
    (kind::CORRIN, &[(Query::CorrinSideDisabled, 0x200000e2)]),
    (kind::BOWSER_JR, &[(Query::JuniorSideDisabled, 0x200000e1)]),
    (kind::PALUTENA, &[(Query::PalutenaDownCharge, 0x100000bd)]),
    (kind::RYU, &[(Query::RyuAirSideDisabled, 0x200000e6)]),
    (kind::SIMON, &[(Query::SimonNeutralLockout, 0x100000be)]),
    (
        kind::MIN_MIN,
        &[
            (Query::MinminAttackCharge, 0x200000e6),
            (Query::MinminDisablePassCount, 0x100000d3),
        ],
    ),
    (kind::SONIC, &[(Query::SonicNeutralBonus, 0x4c)]),
    (kind::DUCK_HUNT, &[(Query::DuckhuntDownCharge, 0x100000bd)]),
    (kind::LUIGI, &[(Query::LuigiDownCharge, 0x100000bf)]),
    (kind::DR_MARIO, &[(Query::DoctorDownCharge, 0x100000be)]),
    (kind::MARTH, &[(Query::MarthDownCharge, 0x100000bd)]),
    (kind::META_KNIGHT, &[(Query::MetaKnightDownCharge, 0x100000bd)]),
    (kind::JIGGLYPUFF, &[(Query::JigglypuffDownCharge, 0x100000bd)]),
    (kind::ROY, &[(Query::RoyDownCharge, 0x100000bd)]),
    (kind::YOSHI, &[(Query::YoshiDownCharge, 0x100000bd)]),
    (kind::MARIO, &[(Query::MarioFluddCharge, 0x100000bd)]),
    (kind::DONKEY_KONG, &[(Query::DonkeyPunchCount, 0x100000be)]),
    (kind::SAMUS, &[(Query::SamusChargeShotCount, 0x100000be)]),
    (
        kind::KIRBY,
        &[
            (Query::KirbyHasCopy, 0x20000102),
            (Query::KirbyCopyKind, 0x100000fc),
            (Query::KirbyCopySlot, 0x100000fd),
            (Query::KirbyHammerCharge, 0x10000103),
            (Query::KirbyInk, 0x6b),
            (Query::KirbyChompInterval, 0x10000100),
        ],
    ),
    (
        kind::SHEIK,
        &[
            (Query::SheikAirDownDisabled, 0x200000e5),
            (Query::SheikNeedleCount, 0x100000bd),
            (Query::SheikChargeMax, 0x200000e0),
        ],
    ),
    (kind::MEWTWO, &[(Query::MewtwoShadowBallCharge, 0x100000bd)]),
    (
        kind::WARIO,
        &[
            (Query::WarioNeutralInterval, 0x100000be),
            (Query::WarioWaftCharge, 0x100000bd),
            (Query::WarioChargeMax, 0x200000e2),
            (Query::WarioChargeStopped, 0x200000e3),
        ],
    ),
    (kind::SQUIRTLE, &[(Query::SquirtleWaterGunCharge, 0x100000bd)]),
    (kind::DIDDY_KONG, &[(Query::DiddyBananaInterval, 0x100000bf)]),
    (kind::KING_DEDEDE, &[(Query::DededeJetHammerCharge, 0x100000bd)]),
    (
        kind::LUCARIO,
        &[
            (Query::LucarioAuraPower, 0x4c),
            (Query::LucarioAuraSphereCharge, 0x100000bd),
        ],
    ),
    (
        kind::ROB,
        &[
            (Query::RobBeamEnergy, 0x4c),
            (Query::RobBurnerEnergy, 0x4e),
            (Query::RobGyroCharge, 0x4d),
        ],
    ),
    (kind::WII_FIT_TRAINER, &[(Query::TrainerSunSalutationRatio, 0x58)]),
    (
        kind::LITTLE_MAC,
        &[
            (Query::MacSideDisabled, 0x200000e8),
            (Query::MacKoGauge, 0x4c),
            (Query::MacKoMax, 0x4f),
            (Query::MacKoKeepFrames, 0x100000bd),
        ],
    ),
    (
        kind::PAC_MAN,
        &[
            (Query::PacmanChargeRate, 0x4d),
            (Query::PacmanChargeRank, 0x100000c1),
        ],
    ),
    (
        kind::ROBIN,
        &[
            (Query::RobinThunderPoints, 0x100000bd),
            (Query::RobinArcfirePoints, 0x4c),
            (Query::RobinElwindPoints, 0x100000c4),
            (Query::RobinNosferatuPoints, 0x100000c0),
            (Query::RobinLevinPoints, 0x100000c6),
        ],
    ),
    (
        kind::SHULK,
        &[
            (Query::ShulkArtActive, 0x200000e1),
            (Query::ShulkSelectedArt, 0x100000c5),
        ],
    ),
    (
        kind::CLOUD,
        &[
            (Query::CloudLimitGauge, 0x4c),
            (Query::CloudLimitBreak, 0x200000e0),
            (Query::CloudLimitClearFrame, 0x100000c5),
        ],
    ),
    (
        kind::BAYONETTA,
        &[
            (Query::BayonettaAirUpDisabled, 0x200000e4),
            (Query::BayonettaAirSideDisabled, 0x200000e2),
            (Query::BayonettaAirSideUses, 0x100000bd),
            (Query::BayonettaUpUses, 0x100000c1),
        ],
    ),
    (
        kind::INKLING,
        &[
            (Query::InklingSideDisabled, 0x200000e5),
            (Query::InklingInk, 0x52),
        ],
    ),
    (
        kind::INCINEROAR,
        &[
            (Query::IncineroarRevenge, 0x200000e8),
            (Query::IncineroarRevengeRate, 0x4e),
            (Query::IncineroarRevengeTimer, 0x100000be),
        ],
    ),
    (
        kind::JOKER,
        &[
            (Query::JokerRebelGauge, 0x4d),
            (Query::JokerArseneExists, 0x200000e2),
            (Query::JokerArseneSuspendedLife, 0x100000bf),
        ],
    ),
    (
        kind::HERO,
        &[
            (Query::HeroMp, 0x53),
            (Query::HeroAttackUpFrames, 0x100000ce),
            (Query::HeroSpeedUpFrames, 0x100000cf),
            (Query::HeroReflectFrames, 0x100000cc),
            (Query::HeroCharged, 0x200000ea),
            (Query::HeroCommandWindow, 0x100000d1),
        ],
    ),
    (
        kind::BANJO_AND_KAZOOIE,
        &[(Query::BanjoWonderwingRemaining, 0x100000be)],
    ),
    (
        kind::TERRY,
        &[
            (Query::TerryAirDownDisabled, 0x200000e8),
            (Query::TerryAirSideDisabled, 0x200000e7),
            (Query::TerrySuperEnabled, 0x200000e4),
        ],
    ),
    (
        kind::STEVE,
        &[
            (Query::SteveGradeOne, 0x100000bd),
            (Query::SteveWood, 0x100000be),
            (Query::SteveStone, 0x100000bf),
            (Query::SteveIron, 0x100000c0),
            (Query::SteveGold, 0x100000c1),
            (Query::SteveRedstone, 0x100000c2),
            (Query::SteveDiamond, 0x100000c3),
            (Query::SteveEquippedTool, 0x100000cf),
            (Query::SteveToolMaterial, 0x100000d0),
            (Query::SteveAttackDurability, 0x50),
            (Query::SteveCraftLockout, 0x100000d4),
        ],
    ),
    (
        kind::SEPHIROTH,
        &[
            (Query::SephirothWingActive, 0x200000e2),
            (Query::SephirothWingTimeLimit, 0x100000c1),
        ],
    ),
    (kind::SORA, &[(Query::SoraMagicKind, 0x100000bf)]),
];

pub fn character(kind: i32) -> Fields {
    FIGHTERS.iter().find(|row| row.0 == kind).map_or(&[], |row| row.1)
}

// Size follows the largest supported layout. No character's fields are truncated.
pub const WIDTH: usize = {
    let mut i = 0;
    let mut width = 0;
    while i < FIGHTERS.len() {
        if FIGHTERS[i].1.len() > width {
            width = FIGHTERS[i].1.len();
        }
        i += 1;
    }
    width
};

pub const COMMON: Fields = &[
    (Query::AttackSerial, 0x10000041),
    (Query::SucceedHitCount, 0x10000037),
    (Query::SucceedHitDamage, 0x11),
    (Query::DamageEntryId, 0x1000004a),
    (Query::ParryLockout, 0x10000094),
    (Query::WallJumpLockout, 0x10000090),
    (Query::EscapeRecovery, 0x1000007a),
    (Query::CliffCount, 0x100000ab),
    (Query::WallJumpCount, 0x10000005),
    (Query::FlyReflectCount, 0x10000048),
    (Query::CliffCatchDisabled, 0x20000036),
    (Query::CliffTranslucent, 0x2000006b),
    (Query::GuardDisabled, 0x200000b6),
    (Query::AirDodgeDisabled, 0x20000099),
    (Query::ContinuousUpSpecialDisabled, 0x200000cd),
    (Query::StickJumpCommandLife, 0x10000071),
    (Query::ShieldMinimum, 0x7),
    (Query::ShieldLevel, 0x9),
    (Query::FinalSmashGauge, 0x32),
];

pub const GUARD_DAMAGE: Fields = &[
    (Query::PreImpactShield, 0x100000f),
    (Query::ShieldImpactPower, 0x100000d),
    (Query::ShieldImpactDirection, 0x100000e),
    (Query::ShieldSetoffMultiplier, 0x1000011),
];

pub const GUARD_ON: Fields = &[
    (Query::GuardPreviousReachX, 0x1000009),
    (Query::GuardPreviousReachY, 0x100000a),
    (Query::GuardJustShield, 0x2100000e),
];

pub const WEAPON: Fields = &[
    (Query::WeaponLife, 0x10000005),
    (Query::WeaponInitialLife, 0x10000004),
    (Query::WeaponFounder, 0x10000001),
    (Query::WeaponLinkOwner, 0x10000000),
    (Query::WeaponAttackKind, 0x10000003),
    (Query::WeaponAttackSerial, 0x10000002),
    (Query::WeaponParryOwner, 0x10000009),
];

pub const ARSENE: Fields = &[(Query::ArseneLife, 0x6)];

pub const TRAINER: Fields = &[
    (Query::TrainerSwitchLockout, 0x10000012),
    (Query::TrainerPokemon, 0x10000015),
    (Query::TrainerPokemonCharge, 0x1000001d),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_never_alias_kinds_or_read_a_key_with_the_wrong_type() {
        for (index, &(kind, fields)) in FIGHTERS.iter().enumerate() {
            assert!(FIGHTERS[..index].iter().all(|row| row.0 != kind));
            assert_eq!(character(kind).len(), fields.len());
            assert!(fields.len() <= WIDTH);
        }
        assert!(character(-1).is_empty());
        for fields in
            FIGHTERS
                .iter()
                .map(|row| row.1)
                .chain([COMMON, GUARD_DAMAGE, GUARD_ON, WEAPON, ARSENE, TRAINER])
        {
            for (i, &(query, id)) in fields.iter().enumerate() {
                assert_eq!(query.value_type(), [4, 2, 1][(id >> 28) as usize]);
                assert!(fields[..i].iter().all(|row| row.1 != id && row.0 != query));
            }
        }
    }
}
