//! Read-only, fighter-specific instance selectors from skyline-smash d2ca90d.
//! Work IDs overlap across kinds. Never use the selected costume or copied ability
//! to choose a fighter's allocation layout.
use game_reader_api::recording_schema::Query;
use game_reader_api::fighters::{fighter_kinds as kind, native_states::work_ids};

type Fields = &'static [(Query, i32)];
// A single layout declaration drives both direct dispatch and fixed sample capacity.
macro_rules! fighter_fields {
    ($($kind:ident => [$($query:ident: $key:expr),+ $(,)?]),+ $(,)?) => {
        const FIGHTERS: &[(i32, Fields)] = &[$((kind::$kind, character(kind::$kind))),+];

        pub const fn character(kind: i32) -> Fields {
            match kind {
                $(kind::$kind => &[$((Query::$query, $key)),+],)+
                _ => &[],
            }
        }
    };
}

fighter_fields! {
    KAZUYA => [
        KazuyaRageCount: 0x100000ca,
        KazuyaRageAttack: 0x200000e9,
        KazuyaNeutralDisabled: 0x200000ec,
        KazuyaAirUpDisabled: 0x200000eb,
        KazuyaAirSideDisabled: 0x200000ea,
        KazuyaStandReflector: 0x200000f4,
    ],
    KING_K_ROOL => [
        KroolWaistLife: 0x4d,
        KroolWaistCracks: 0x100000c3,
        KroolCounterReflected: 0x200000f2,
    ],
    MII_GUNNER => [
        GunnerAbsorberPower: 0x51,
        GunnerChargeCount: 0x100000c0,
        GunnerAbsorberFacing: 0x52,
        GunnerReflector: 0x200000e7,
        GunnerReflectorBreak: 0x200000e8,
    ],
    LINK => [
        LinkWaitShieldDamage: 0x50,
        LinkDownAirHits: 0x100000be,
        LinkShieldEnabled: 0x200000e5,
        LinkWaitShield: 0x200000e4,
        LinkWaitShieldFacing: 0x51,
        LinkWaitShieldHitstop: 0x52,
    ],
    VILLAGER => [VillagerSideLockout: 0x100000cb, VillagerUpDamage: 0x4f],
    PIRANHA_PLANT => [PlantSideCount: 0x100000be],
    PIT => [
        PitShieldDamage: 0x4d,
        PitDownCharge: 0x100000bd,
        PitReflectorGroup: 0x100000bf,
        PitReflectorBreak: 0x200000e1,
        PitDownReflector: 0x200000e0,
        PitSideReflectorStopFrames: 0x100000c0,
    ],
    GRENINJA => [GreninjaNeutralCharge: 0x4c],
    CORRIN => [CorrinSideDisabled: 0x200000e2],
    BOWSER_JR => [JuniorSideDisabled: 0x200000e1],
    PALUTENA => [PalutenaDownCharge: 0x100000bd],
    RYU => [RyuAirSideDisabled: 0x200000e6],
    SIMON => [
        SimonNeutralLockout: 0x100000be,
        SimonWhipReflect: 0x200000ec,
        SimonWhipNoReflect: 0x200000eb,
    ],
    MIN_MIN => [
        MinminAttackCharge: 0x200000e6,
        MinminDisablePassCount: 0x100000d3,
        MinminUpSmashReflector: 0x20000108,
        MinminUpSmashReflectorBreak: 0x20000109,
        MinminReflectorHitstop: 0x100000d5,
        MinminReflectorHitstopId: 0x100000d6,
    ],
    SONIC => [SonicNeutralBonus: 0x4c],
    DUCK_HUNT => [DuckhuntDownCharge: 0x100000bd],
    LUIGI => [LuigiDownCharge: 0x100000bf, LuigiCatchSearch: 0x200000e6],
    DR_MARIO => [
        DoctorDownCharge: 0x100000be,
        DoctorReflector: 0x200000e1,
        DoctorReflectorBreak: 0x200000e2,
    ],
    MARTH => [MarthDownCharge: 0x100000bd],
    META_KNIGHT => [MetaKnightDownCharge: 0x100000bd],
    JIGGLYPUFF => [JigglypuffDownCharge: 0x100000bd],
    ROY => [RoyDownCharge: 0x100000bd],
    YOSHI => [YoshiDownCharge: 0x100000bd],
    MARIO => [
        MarioFluddCharge: 0x100000bd,
        MarioReflector: 0x200000e1,
        MarioReflectorBreak: 0x200000e2,
    ],
    DONKEY_KONG => [DonkeyPunchCount: 0x100000be],
    SAMUS => [SamusChargeShotCount: 0x100000be],
    KIRBY => [
        KirbyCopyNoCancelFrames: 0x10000107,
        KirbyCopyDamageNoCancel: 0x20000103,
        KirbyInhaleNearHits: 0x10000108,
        KirbyHammerFlashCount: 0x10000105,
        KirbyStarMissileDamage: 0x6a,
        KirbyHasCopy: 0x20000102,
        KirbyCopyKind: 0x100000fc,
        KirbyCopySlot: 0x100000fd,
        KirbyHammerCharge: 0x10000103,
        KirbyInk: 0x6b,
        KirbyChompInterval: 0x10000100,
    ],
    SHEIK => [
        SheikAirDownDisabled: 0x200000e5,
        SheikNeedleCount: 0x100000bd,
        SheikChargeMax: 0x200000e0,
    ],
    MEWTWO => [
        MewtwoShadowBallCharge: 0x100000bd,
        MewtwoReflect: 0x200000e4,
        MewtwoReflectorBreak: 0x200000e5,
    ],
    WARIO => [
        WarioNeutralInterval: 0x100000be,
        WarioWaftCharge: 0x100000bd,
        WarioChargeMax: 0x200000e2,
        WarioChargeStopped: 0x200000e3,
    ],
    SQUIRTLE => [SquirtleWaterGunCharge: 0x100000bd],
    DIDDY_KONG => [DiddyBananaInterval: 0x100000bf],
    KING_DEDEDE => [DededeJetHammerCharge: 0x100000bd],
    LUCARIO => [LucarioAuraPower: 0x4c, LucarioAuraSphereCharge: 0x100000bd],
    ROB => [RobBeamEnergy: 0x4c, RobBurnerEnergy: 0x4e, RobGyroCharge: 0x4d],
    WII_FIT_TRAINER => [TrainerSunSalutationRatio: 0x58],
    LITTLE_MAC => [
        MacSideDisabled: 0x200000e8,
        MacKoGauge: 0x4c,
        MacKoMax: 0x4f,
        MacKoKeepFrames: 0x100000bd,
    ],
    PAC_MAN => [PacmanChargeRate: 0x4d, PacmanChargeRank: 0x100000c1],
    ROBIN => [
        RobinThunderPoints: 0x100000bd,
        RobinArcfirePoints: 0x4c,
        RobinElwindPoints: 0x100000c4,
        RobinNosferatuPoints: 0x100000c0,
        RobinLevinPoints: 0x100000c6,
    ],
    SHULK => [ShulkArtActive: 0x200000e1, ShulkSelectedArt: 0x100000c5],
    CLOUD => [
        CloudLimitGauge: 0x4c,
        CloudLimitBreak: 0x200000e0,
        CloudLimitClearFrame: 0x100000c5,
    ],
    BAYONETTA => [
        BayonettaAirUpDisabled: 0x200000e4,
        BayonettaAirSideDisabled: 0x200000e2,
        BayonettaAirSideUses: 0x100000bd,
        BayonettaUpUses: 0x100000c1,
    ],
    INKLING => [InklingSideDisabled: 0x200000e5, InklingInk: 0x52],
    INCINEROAR => [
        IncineroarRevenge: 0x200000e8,
        IncineroarRevengeRate: 0x4e,
        IncineroarRevengeTimer: 0x100000be,
    ],
    JOKER => [
        JokerRebelGauge: 0x4d,
        JokerArseneExists: 0x200000e2,
        JokerArseneSuspendedLife: 0x100000bf,
    ],
    HERO => [
        HeroMp: 0x53,
        HeroAttackUpFrames: 0x100000ce,
        HeroSpeedUpFrames: 0x100000cf,
        HeroReflectFrames: 0x100000cc,
        HeroCharged: 0x200000ea,
        HeroCommandWindow: 0x100000d1,
        HeroReflectAfterFrames: 0x100000cd,
    ],
    BANJO_AND_KAZOOIE => [BanjoWonderwingRemaining: 0x100000be],
    TERRY => [
        TerryAirDownDisabled: 0x200000e8,
        TerryAirSideDisabled: 0x200000e7,
        TerrySuperEnabled: 0x200000e4,
    ],
    STEVE => [
        SteveGradeOne: 0x100000bd,
        SteveWood: 0x100000be,
        SteveStone: 0x100000bf,
        SteveIron: 0x100000c0,
        SteveGold: 0x100000c1,
        SteveRedstone: 0x100000c2,
        SteveDiamond: 0x100000c3,
        SteveEquippedTool: 0x100000cf,
        SteveToolMaterial: 0x100000d0,
        SteveAttackDurability: 0x50,
        SteveCraftLockout: 0x100000d4,
    ],
    SEPHIROTH => [SephirothWingActive: 0x200000e2, SephirothWingTimeLimit: 0x100000c1],
    FOX => [
        FoxReflector: 0x200000e0,
        FoxReflectorBreak: 0x200000e1,
        FoxReflectorLanding: 0x200000e3,
    ],
    FALCO => [FalcoReflector: 0x200000e0, FalcoReflectorBreak: 0x200000e1],
    NESS => [NessReflector: 0x200000e1, NessMagnetFacing: 0x4c, NessReflectorBreak: 0x200000e2],
    LUCAS => [
        LucasReflector: 0x200000e1,
        LucasMagnetFacing: 0x4e,
        LucasReflectorBreak: 0x200000e2,
    ],
    PEACH => [PeachFloat: 0x200000e1, PeachSporeShots: 0x100000be],
    BOWSER => [
        BowserBreathScale: 0x4d,
        BowserBreathSpeedMultiplier: 0x4c,
        BowserBreathNearCount: 0x100000be,
    ],
    ZELDA => [
        ZeldaBuildingPhantom: 0x200000e4,
        ZeldaReflector: 0x200000e0,
        ZeldaReflectorBreak: 0x200000e1,
    ],
    MR_GAME_AND_WATCH => [
        GameWatchBucketAttack: 0x4d,
        GameWatchJudgeKind: 0x100000c2,
        GameWatchPreviousJudgeKind: 0x100000c1,
        GameWatchReflector: 0x200000e6,
        GameWatchReflectorBreak: 0x200000e7,
    ],
    ZERO_SUIT_SAMUS => [ZeroSuitFlipJump: 0x200000e0, ZeroSuitSpecialLanding: 0x200000e1],
    SNAKE => [SnakeGrenadeGlowAttack: 0x100000be, SnakePreDamageStatus: 0x100000c0],
    IKE => [IkeUpSpecialCliffCount: 0x100000bd],
    IVYSAUR => [IvysaurAirUpHop: 0x200000e0],
    CHARIZARD => [
        CharizardExplosionDelay: 0x100000c1,
        CharizardBreathScale: 0x50,
        CharizardBreathSpeedMultiplier: 0x4f,
    ],
    OLIMAR => [OlimarUpSpecialFrame: 0x4c, OlimarSideHop: 0x200000e0],
    MEGA_MAN => [
        MegaManBusterCount: 0x100000bf,
        MegaManRushWait: 0x100000c2,
        MegaManLeafShield: 0x200000e0,
        MegaManLeafHold: 0x100000c3,
    ],
    ROSALINA_AND_LUMA => [RosalinaAirDown: 0x200000e0, RosalinaRebirthXlu: 0x200000e1],
    RIDLEY => [RidleySideUnavailable: 0x200000e1, RidleyCriticalDisabled: 0x200000e2],
    ISABELLE => [IsabelleRocketReady: 0x200000f1],
    MII_BRAWLER => [BrawlerKickCharge: 0x4c, BrawlerCounterShieldHit: 0x200000e9],
    MII_SWORDFIGHTER => [
        SwordfighterSlashCharge: 0x53,
        SwordfighterChakramId: 0x100000c2,
        SwordfighterReflectorBreak: 0x200000e6,
    ],
    ICE_CLIMBERS_POPO => [PopoUpUnavailable: 0x200000e1, PopoTransitionCounter: 0x100000bf],
    BYLETH => [BylethUpHitWall: 0x100000c2, BylethUpHop: 0x100000c3],
    PYRA => [PyraHasSword: 0x200000e2, PyraSwordReplaceCount: 0x100000c1],
    MYTHRA => [
        MythraForesightDisabled: 0x200000e4,
        MythraForesightSuccess: 0x200000e3,
        MythraForesightFrame: 0x100000c2,
        MythraForesightState: 0x100000c3,
        MythraForesightCount: 0x100000c4,
        MythraForesightReuse: 0x100000c5,
    ],
    SORA => [SoraMagicKind: 0x100000bf],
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
