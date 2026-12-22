//! Read-only, fighter-specific instance selectors from skyline-smash d2ca90d.
//! Work IDs overlap across kinds. Never use the selected costume or copied ability
//! to choose a fighter's allocation layout.
use kirby_assist_core::{fighters::{fighter_kinds as kind, native_states::work_ids}, recording_schema::Query};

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
            (Query::KazuyaStandReflector, 0x200000f4),
        ],
    ),
    (
        kind::KING_K_ROOL,
        &[
            (Query::KroolWaistLife, 0x4d),
            (Query::KroolWaistCracks, 0x100000c3),
            (Query::KroolCounterReflected, 0x200000f2),
        ],
    ),
    (
        kind::MII_GUNNER,
        &[
            (Query::GunnerAbsorberPower, 0x51),
            (Query::GunnerChargeCount, 0x100000c0),
            (Query::GunnerAbsorberFacing, 0x52),
            (Query::GunnerReflector, 0x200000e7),
            (Query::GunnerReflectorBreak, 0x200000e8),
        ],
    ),
    (
        kind::LINK,
        &[
            (Query::LinkWaitShieldDamage, 0x50),
            (Query::LinkDownAirHits, 0x100000be),
            (Query::LinkShieldEnabled, 0x200000e5),
            (Query::LinkWaitShield, 0x200000e4),
            (Query::LinkWaitShieldFacing, 0x51),
            (Query::LinkWaitShieldHitstop, 0x52),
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
        &[
            (Query::PitShieldDamage, 0x4d),
            (Query::PitDownCharge, 0x100000bd),
            (Query::PitReflectorGroup, 0x100000bf),
            (Query::PitReflectorBreak, 0x200000e1),
            (Query::PitDownReflector, 0x200000e0),
            (Query::PitSideReflectorStopFrames, 0x100000c0),
        ],
    ),
    (kind::GRENINJA, &[(Query::GreninjaNeutralCharge, 0x4c)]),
    (kind::CORRIN, &[(Query::CorrinSideDisabled, 0x200000e2)]),
    (kind::BOWSER_JR, &[(Query::JuniorSideDisabled, 0x200000e1)]),
    (kind::PALUTENA, &[(Query::PalutenaDownCharge, 0x100000bd)]),
    (kind::RYU, &[(Query::RyuAirSideDisabled, 0x200000e6)]),
    (
        kind::SIMON,
        &[
            (Query::SimonNeutralLockout, 0x100000be),
            (Query::SimonWhipReflect, 0x200000ec),
            (Query::SimonWhipNoReflect, 0x200000eb),
        ],
    ),
    (
        kind::MIN_MIN,
        &[
            (Query::MinminAttackCharge, 0x200000e6),
            (Query::MinminDisablePassCount, 0x100000d3),
            (Query::MinminUpSmashReflector, 0x20000108),
            (Query::MinminUpSmashReflectorBreak, 0x20000109),
            (Query::MinminReflectorHitstop, 0x100000d5),
            (Query::MinminReflectorHitstopId, 0x100000d6),
        ],
    ),
    (kind::SONIC, &[(Query::SonicNeutralBonus, 0x4c)]),
    (kind::DUCK_HUNT, &[(Query::DuckhuntDownCharge, 0x100000bd)]),
    (
        kind::LUIGI,
        &[
            (Query::LuigiDownCharge, 0x100000bf),
            (Query::LuigiCatchSearch, 0x200000e6),
        ],
    ),
    (
        kind::DR_MARIO,
        &[
            (Query::DoctorDownCharge, 0x100000be),
            (Query::DoctorReflector, 0x200000e1),
            (Query::DoctorReflectorBreak, 0x200000e2),
        ],
    ),
    (kind::MARTH, &[(Query::MarthDownCharge, 0x100000bd)]),
    (kind::META_KNIGHT, &[(Query::MetaKnightDownCharge, 0x100000bd)]),
    (kind::JIGGLYPUFF, &[(Query::JigglypuffDownCharge, 0x100000bd)]),
    (kind::ROY, &[(Query::RoyDownCharge, 0x100000bd)]),
    (kind::YOSHI, &[(Query::YoshiDownCharge, 0x100000bd)]),
    (
        kind::MARIO,
        &[
            (Query::MarioFluddCharge, 0x100000bd),
            (Query::MarioReflector, 0x200000e1),
            (Query::MarioReflectorBreak, 0x200000e2),
        ],
    ),
    (kind::DONKEY_KONG, &[(Query::DonkeyPunchCount, 0x100000be)]),
    (kind::SAMUS, &[(Query::SamusChargeShotCount, 0x100000be)]),
    (
        kind::KIRBY,
        &[
            (Query::KirbyCopyNoCancelFrames, 0x10000107),
            (Query::KirbyCopyDamageNoCancel, 0x20000103),
            (Query::KirbyInhaleNearHits, 0x10000108),
            (Query::KirbyHammerFlashCount, 0x10000105),
            (Query::KirbyStarMissileDamage, 0x6a),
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
    (
        kind::MEWTWO,
        &[
            (Query::MewtwoShadowBallCharge, 0x100000bd),
            (Query::MewtwoReflect, 0x200000e4),
            (Query::MewtwoReflectorBreak, 0x200000e5),
        ],
    ),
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
            (Query::HeroReflectAfterFrames, 0x100000cd),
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
    (
        kind::FOX,
        &[
            (Query::FoxReflector, 0x200000e0),
            (Query::FoxReflectorBreak, 0x200000e1),
            (Query::FoxReflectorLanding, 0x200000e3),
        ],
    ),
    (
        kind::FALCO,
        &[
            (Query::FalcoReflector, 0x200000e0),
            (Query::FalcoReflectorBreak, 0x200000e1),
        ],
    ),
    (
        kind::NESS,
        &[
            (Query::NessReflector, 0x200000e1),
            (Query::NessMagnetFacing, 0x4c),
            (Query::NessReflectorBreak, 0x200000e2),
        ],
    ),
    (
        kind::LUCAS,
        &[
            (Query::LucasReflector, 0x200000e1),
            (Query::LucasMagnetFacing, 0x4e),
            (Query::LucasReflectorBreak, 0x200000e2),
        ],
    ),
    (
        kind::PEACH,
        &[
            (Query::PeachFloat, 0x200000e1),
            (Query::PeachSporeShots, 0x100000be),
        ],
    ),
    (
        kind::BOWSER,
        &[
            (Query::BowserBreathScale, 0x4d),
            (Query::BowserBreathSpeedMultiplier, 0x4c),
            (Query::BowserBreathNearCount, 0x100000be),
        ],
    ),
    (
        kind::ZELDA,
        &[
            (Query::ZeldaBuildingPhantom, 0x200000e4),
            (Query::ZeldaReflector, 0x200000e0),
            (Query::ZeldaReflectorBreak, 0x200000e1),
        ],
    ),
    (
        kind::MR_GAME_AND_WATCH,
        &[
            (Query::GameWatchBucketAttack, 0x4d),
            (Query::GameWatchJudgeKind, 0x100000c2),
            (Query::GameWatchPreviousJudgeKind, 0x100000c1),
            (Query::GameWatchReflector, 0x200000e6),
            (Query::GameWatchReflectorBreak, 0x200000e7),
        ],
    ),
    (
        kind::ZERO_SUIT_SAMUS,
        &[
            (Query::ZeroSuitFlipJump, 0x200000e0),
            (Query::ZeroSuitSpecialLanding, 0x200000e1),
        ],
    ),
    (
        kind::SNAKE,
        &[
            (Query::SnakeGrenadeGlowAttack, 0x100000be),
            (Query::SnakePreDamageStatus, 0x100000c0),
        ],
    ),
    (kind::IKE, &[(Query::IkeUpSpecialCliffCount, 0x100000bd)]),
    (kind::IVYSAUR, &[(Query::IvysaurAirUpHop, 0x200000e0)]),
    (
        kind::CHARIZARD,
        &[
            (Query::CharizardExplosionDelay, 0x100000c1),
            (Query::CharizardBreathScale, 0x50),
            (Query::CharizardBreathSpeedMultiplier, 0x4f),
        ],
    ),
    (
        kind::OLIMAR,
        &[
            (Query::OlimarUpSpecialFrame, 0x4c),
            (Query::OlimarSideHop, 0x200000e0),
        ],
    ),
    (
        kind::MEGA_MAN,
        &[
            (Query::MegaManBusterCount, 0x100000bf),
            (Query::MegaManRushWait, 0x100000c2),
            (Query::MegaManLeafShield, 0x200000e0),
            (Query::MegaManLeafHold, 0x100000c3),
        ],
    ),
    (
        kind::ROSALINA_AND_LUMA,
        &[
            (Query::RosalinaAirDown, 0x200000e0),
            (Query::RosalinaRebirthXlu, 0x200000e1),
        ],
    ),
    (
        kind::RIDLEY,
        &[
            (Query::RidleySideUnavailable, 0x200000e1),
            (Query::RidleyCriticalDisabled, 0x200000e2),
        ],
    ),
    (kind::ISABELLE, &[(Query::IsabelleRocketReady, 0x200000f1)]),
    (
        kind::MII_BRAWLER,
        &[
            (Query::BrawlerKickCharge, 0x4c),
            (Query::BrawlerCounterShieldHit, 0x200000e9),
        ],
    ),
    (
        kind::MII_SWORDFIGHTER,
        &[
            (Query::SwordfighterSlashCharge, 0x53),
            (Query::SwordfighterChakramId, 0x100000c2),
            (Query::SwordfighterReflectorBreak, 0x200000e6),
        ],
    ),
    (
        kind::ICE_CLIMBERS_POPO,
        &[
            (Query::PopoUpUnavailable, 0x200000e1),
            (Query::PopoTransitionCounter, 0x100000bf),
        ],
    ),
    (
        kind::BYLETH,
        &[
            (Query::BylethUpHitWall, 0x100000c2),
            (Query::BylethUpHop, 0x100000c3),
        ],
    ),
    (
        kind::PYRA,
        &[
            (Query::PyraHasSword, 0x200000e2),
            (Query::PyraSwordReplaceCount, 0x100000c1),
        ],
    ),
    (
        kind::MYTHRA,
        &[
            (Query::MythraForesightDisabled, 0x200000e4),
            (Query::MythraForesightSuccess, 0x200000e3),
            (Query::MythraForesightFrame, 0x100000c2),
            (Query::MythraForesightState, 0x100000c3),
            (Query::MythraForesightCount, 0x100000c4),
            (Query::MythraForesightReuse, 0x100000c5),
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
    (Query::LandingFrame, 0x0),
    (Query::LastReactionFrame, 0x14),
    (Query::DamageSpeedMultiplier, 0x17),
    (Query::DamageSpeedUp, 0x20000089),
    (Query::DamageFlyAir, 0x20000072),
    (Query::HitAttack, 0x200000a9),
    (Query::HitReflector, 0x2000004b),
    (Query::AttackStopSuspendFrames, 0x1000007b),
    (Query::ShieldLocked, 0x20000092),
    (Query::GuardCaptureLockout, 0x10000078),
    (Query::CaptureLockout, 0x10000054),
    (Query::CatchLockout, work_ids::FIGHTER_INSTANCE_WORK_ID_INT_INVALID_CATCH_FRAME),
    (Query::AirEscapeExtraXluStart, 0x1000008a),
    (Query::LandingCancelDisabled, 0x20000003),
    (Query::MiniJumpDisabled, 0x200000b5),
    (Query::MiniJumpAttack, 0x20000095),
    (Query::WallJumpPastFrames, 0x10000006),
    (Query::WallAttachLockout, 0x1000000c),
    (Query::AirLassoCount, 0x10000049),
    (Query::TreadJumpCount, 0x10000007),
    (Query::CliffRobbedFrames, 0x10000053),
    (Query::ItemPickupLockout, 0x10000047),
    (Query::NoDeath, 0x20000001),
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
    (Query::ShieldReboundSpeedMultiplier, 0x47),
    (Query::ShieldRecoveryLockout, 0x1000009a),
    (Query::BackshieldForceVisible, 0x2000007e),
    (Query::BackshieldInvisible, 0x2000007d),
    (Query::ShieldFighterShot, 0x20000086),
    (Query::ReflectReverseMotion, 0x20000083),
];

/// Shared status reservation fields, valid only while status storage is stable.
pub const RESERVE: Fields = &[
    (Query::DiveReserved, 0x21000001),
    (Query::MiniJumpReserved, 0x21000003),
    (Query::FallSlowlyReserved, 0x21000005),
    (Query::CliffCatchMoveReserved, 0x21000009),
    (Query::GravityStableDisabled, 0x21000000),
    (Query::OutsideEnergyDisabled, 0x21000004),
    (Query::JumpFrom, 0x11000000),
    (Query::ReflectEscapeLockout, 0x11000002),
    (Query::MiniJumpAttackFrame, 0x11000003),
    (Query::HoldRate, 0x1000000),
    (Query::DamageFacing, 0x1000006),
    (Query::MotionSpeedMultiplier, 0x1000004),
    (Query::AttackSpeedMultiplier, 0x1000005),
];

pub const GUARD_DAMAGE: Fields = &[
    (Query::ShieldImpactHitstop, 0x1000010),
    (Query::ShieldImpactObject, 0x1100000f),
    (Query::ShieldImpactDamage, 0x11000010),
    (Query::ShieldDelayMultiplier, 0x100000b),
    (Query::PreImpactShield, 0x100000f),
    (Query::ShieldImpactPower, 0x100000d),
    (Query::ShieldImpactDirection, 0x100000e),
    (Query::ShieldSetoffMultiplier, 0x1000011),
    (Query::GuardPreviousScaleFrames, 0x11000011),
    (Query::GuardGoldEye, 0x21000014),
    (Query::GuardStiffFrames, 0x1100000e),
];

pub const GUARD_ON: Fields = &[
    (Query::GuardMinimumFrames, 0x11000005),
    (Query::GuardJustFrames, 0x11000006),
    (Query::GuardCatchFrames, 0x11000007),
    (Query::GuardJustCount, 0x11000009),
    (Query::GuardHitXlu, 0x21000010),
    (Query::GuardPreviousReachX, 0x1000009),
    (Query::GuardPreviousReachY, 0x100000a),
    (Query::GuardJustShield, 0x2100000e),
    (Query::GuardDelayMultiplier, 0x100000b),
    (Query::GuardPreviousX, 0x1000007),
    (Query::GuardPreviousY, 0x1000008),
    (Query::GuardDisableStickDelay, 0x2100000f),
    (Query::GuardJustShieldSlowWhole, 0x21000011),
    (Query::GuardSpecialHi, 0x21000012),
];

pub const GUARD_OFF: Fields = &[(Query::GuardCancelFrame, 0x1100000e)];

pub const DAMAGE_FLY: Fields = &[
    (Query::DamageStatusFrame, 0x11000007),
    (Query::DamageHitstopFrame, 0x11000006),
    (Query::DamageAttackLockout, 0x11000009),
    (Query::DamageEscapeLockout, 0x1100000a),
    (Query::DamageStatusReaction, 0x100000f),
    (Query::DamageFlightDistance, 0x1000008),
    (Query::DamageVectorAngle, 0x100000e),
    (Query::DamageVectorStickX, 0x1000010),
    (Query::DamageVectorStickY, 0x1000011),
];

pub const ATTACK: Fields = &[
    (Query::JabComboEnabled, 0x2100000d),
    (Query::JabComboInputEnabled, 0x2100000f),
    (Query::JabRapidEnabled, 0x21000011),
    (Query::JabRestartEnabled, 0x21000013),
];

pub const ATTACK_AIR: Fields = &[
    (Query::AerialFrame, 0x11000006),
    (Query::AerialLandingEnabled, 0x2100000c),
    (Query::AerialKeepAir, 0x2100000e),
];

pub const SMASH_HOLD: Fields = &[
    (Query::SmashHoldKeepFrame, 0x11000009),
    (Query::SmashLoopFrame, 0x11000008),
    (Query::SmashLoopTotalFrame, 0x1100000d),
];

pub const ESCAPE: Fields = &[
    (Query::DodgeFrame, 0x11000005),
    (Query::DodgeXluFrame, work_ids::DODGE_XLU_FRAME),
    (Query::DodgeNormalFrame, work_ids::DODGE_NORMAL_FRAME),
    (Query::DodgeRatePenalty, 0x1000009),
];

pub const ESCAPE_AIR: Fields = &[
    (Query::AirDodgeStiffFrame, 0x100000c),
    (Query::AirDodgeStiffStartFrame, 0x100000b),
    (Query::AirDodgeSlide, 0x21000012),
    (Query::AirDodgeFall, 0x2100000e),
];

pub const ESCAPE_AIR_SLIDE: Fields = &[
    (Query::AirDodgeSlideFrame, 0x1100000c),
    (Query::AirDodgeSlideStep, 0x1100000d),
    (Query::AirDodgeDirectionX, 0x1000007),
    (Query::AirDodgeDirectionY, 0x1000008),
];

pub const CLIFF_WAIT: Fields = &[
    (Query::CliffCatchRestTime, 0x11000005),
    (Query::CliffWaitFrame, 0x11000006),
];

pub const ITEM: Fields = &[
    (Query::ItemLifeTime, 0x1000000b),
    (Query::ItemLifeTimeMax, 0x1000000c),
    (Query::ItemLifeTimeForceCounter1, 0x1000000e),
    (Query::ItemLifeTimeForceCounter2, 0x1000000f),
    (Query::ItemNoDamageFrame, 0x10000010),
    (Query::ItemNoPickupFrame, 0x10000011),
    (Query::ItemBombCounter, 0x10000015),
    (Query::ItemBombCounterMax, 0x10000016),
    (Query::ItemBullet, 0x10000018),
    (Query::ItemPutInPocketCount, 0x10000019),
    (Query::ItemNoGroundDamageFrame, 0x1000001a),
    (Query::ItemGroundDamageCount, 0x1000001c),
    (Query::ItemTargetTaskId, 0x10000021),
    (Query::ItemHitKind, 0x10000022),
    (Query::ItemBoundFlag, 0x10000025),
    (Query::ItemBoundCount, 0x10000026),
    (Query::ItemThrowFrame, 0x1000002a),
    (Query::ItemAttackSerialId, 0x1000002b),
    (Query::ItemAttackKind, 0x1000002c),
    (Query::ItemHaveCount, 0x1000002d),
    (Query::ItemThrowCount, 0x1000002e),
    (Query::ItemHitCount, 0x1000002f),
    (Query::ItemHitStopAttackSuspendFrame, 0x10000030),
    (Query::ItemTrackingCounter, 0x10000031),
    (Query::ItemAttackerAttribute, 0x10000033),
    (Query::ItemForceRemoveCounter, 0x10000034),
    (Query::ItemIgnoreCaptureCount, 0x10000035),
    (Query::ItemHp, 0x9),
    (Query::ItemHpMax, 0xa),
    (Query::ItemTargetPosX, 0xb),
    (Query::ItemTargetPosY, 0xc),
    (Query::ItemTargetPosZ, 0xd),
    (Query::ItemBaseScale, 0x11),
    (Query::ItemInhaledCount, 0x12),
    (Query::ItemPowerUpThrow, 0x14),
    (Query::ItemPowerUpShoot, 0x15),
    (Query::ItemDamageReactionMul, 0x18),
    (Query::ItemDamageSpeedMul, 0x19),
    (Query::ItemDamageBrakeMulGround, 0x1a),
    (Query::ItemDamageBrakeMulAir, 0x1b),
    (Query::ItemBulletMul, 0x1d),
    (Query::ItemStrength, 0x20),
    (Query::ItemDamageMax, 0x22),
    (Query::ItemDamageMul, 0x26),
    (Query::ItemReaction, 0x20000006),
    (Query::ItemReflectGround, 0x20000007),
    (Query::ItemVanish, 0x20000008),
    (Query::ItemTargetFound, 0x2000000a),
    (Query::ItemDisableJostle, 0x2000000b),
    (Query::ItemWater, 0x2000000d),
    (Query::ItemEatable, 0x2000000e),
    (Query::ItemForceWholeHitNormal, 0x20000012),
    (Query::ItemDisableAutoGravityMove, 0x20000013),
    (Query::ItemTargetable, 0x20000015),
    (Query::ItemTimerSlow, 0x20000016),
    (Query::ItemSpeedDamage, 0x20000020),
    (Query::ItemGroundDamage, 0x20000023),
    (Query::ItemIsSmashDamage, 0x2000002c),
    (Query::ItemImmortal, 0x2000002e),
    (Query::ItemGroundLost, 0x20000032),
];

pub const WEAPON: Fields = &[
    (Query::WeaponActiveGlobalFrame, 0x0),
    (Query::WeaponOwnerAttackMultiplier, 0x1),
    (Query::WeaponOwnerReactionMultiplier, 0x2),
    (Query::WeaponCustomizeNumber, 0x10000006),
    (Query::WeaponWarpContactCount, 0x10000007),
    (Query::WeaponAttackStopSuspendFrames, 0x10000008),
    (Query::WeaponNoDead, 0x20000000),
    (Query::WeaponNoDetachInstance, 0x20000001),
    (Query::WeaponTaskPriorityChange, 0x20000002),
    (Query::WeaponWarpAreaCheck, 0x20000003),
    (Query::WeaponSwallowed, 0x20000004),
    (Query::WeaponSoundMute, 0x20000005),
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
        for fields in FIGHTERS.iter().map(|row| row.1).chain([
            COMMON,
            RESERVE,
            GUARD_DAMAGE,
            GUARD_ON,
            GUARD_OFF,
            DAMAGE_FLY,
            ATTACK,
            ATTACK_AIR,
            SMASH_HOLD,
            ESCAPE,
            ESCAPE_AIR,
            ESCAPE_AIR_SLIDE,
            CLIFF_WAIT,
            ITEM,
            WEAPON,
            ARSENE,
            TRAINER,
        ]) {
            for (i, &(query, id)) in fields.iter().enumerate() {
                assert_eq!(query.value_type(), [4, 2, 1][(id >> 28) as usize]);
                assert!(fields[..i].iter().all(|row| row.1 != id && row.0 != query));
            }
        }
    }
}
