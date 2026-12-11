//! Fighter identities only; no option lists, move recipes or schedules.
/// Available `ResponseImplementation` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResponseImplementation {
    /// `Kirby` option in the `ResponseImplementation` Smash policy state.
    Kirby,
    /// `Luigi` option in the `ResponseImplementation` Smash policy state.
    Luigi,
    /// `CaptainFalcon` option in the `ResponseImplementation` Smash policy state.
    CaptainFalcon,
    /// `Mario` option in the `ResponseImplementation` Smash policy state.
    Mario,
    /// `DonkeyKong` option in the `ResponseImplementation` Smash policy state.
    DonkeyKong,
    /// `Link` option in the `ResponseImplementation` Smash policy state.
    Link,
    /// `Samus` option in the `ResponseImplementation` Smash policy state.
    Samus,
    /// `Yoshi` option in the `ResponseImplementation` Smash policy state.
    Yoshi,
    /// `Fox` option in the `ResponseImplementation` Smash policy state.
    Fox,
    /// `Pikachu` option in the `ResponseImplementation` Smash policy state.
    Pikachu,
    /// `Sonic` option in the `ResponseImplementation` Smash policy state.
    Sonic,
    /// `KingKRool` option in the `ResponseImplementation` Smash policy state.
    KingKRool,
    /// `Isabelle` option in the `ResponseImplementation` Smash policy state.
    Isabelle,
    /// `PacMan` option in the `ResponseImplementation` Smash policy state.
    PacMan,
    /// `LittleMac` option in the `ResponseImplementation` Smash policy state.
    LittleMac,
    /// `DarkSamus` option in the `ResponseImplementation` Smash policy state.
    DarkSamus,
    /// `Ness` option in the `ResponseImplementation` Smash policy state.
    Ness,
    /// `Jigglypuff` option in the `ResponseImplementation` Smash policy state.
    Jigglypuff,
    /// `Peach` option in the `ResponseImplementation` Smash policy state.
    Peach,
    /// `Daisy` option in the `ResponseImplementation` Smash policy state.
    Daisy,
    /// `Bowser` option in the `ResponseImplementation` Smash policy state.
    Bowser,
    /// `Sheik` option in the `ResponseImplementation` Smash policy state.
    Sheik,
    /// `Zelda` option in the `ResponseImplementation` Smash policy state.
    Zelda,
    /// `DrMario` option in the `ResponseImplementation` Smash policy state.
    DrMario,
    /// `Pichu` option in the `ResponseImplementation` Smash policy state.
    Pichu,
    /// `Falco` option in the `ResponseImplementation` Smash policy state.
    Falco,
    /// `Marth` option in the `ResponseImplementation` Smash policy state.
    Marth,
    /// `Lucina` option in the `ResponseImplementation` Smash policy state.
    Lucina,
    /// `YoungLink` option in the `ResponseImplementation` Smash policy state.
    YoungLink,
    /// `Ganondorf` option in the `ResponseImplementation` Smash policy state.
    Ganondorf,
    /// `Mewtwo` option in the `ResponseImplementation` Smash policy state.
    Mewtwo,
    /// `Roy` option in the `ResponseImplementation` Smash policy state.
    Roy,
    /// `Chrom` option in the `ResponseImplementation` Smash policy state.
    Chrom,
    /// `MrGameAndWatch` option in the `ResponseImplementation` Smash policy state.
    MrGameAndWatch,
    /// `MetaKnight` option in the `ResponseImplementation` Smash policy state.
    MetaKnight,
    /// `Pit` option in the `ResponseImplementation` Smash policy state.
    Pit,
    /// `DarkPit` option in the `ResponseImplementation` Smash policy state.
    DarkPit,
    /// `ZeroSuitSamus` option in the `ResponseImplementation` Smash policy state.
    ZeroSuitSamus,
    /// `Wario` option in the `ResponseImplementation` Smash policy state.
    Wario,
    /// `Snake` option in the `ResponseImplementation` Smash policy state.
    Snake,
    /// `Ike` option in the `ResponseImplementation` Smash policy state.
    Ike,
    /// `Squirtle` option in the `ResponseImplementation` Smash policy state.
    Squirtle,
    /// `Ivysaur` option in the `ResponseImplementation` Smash policy state.
    Ivysaur,
    /// `Charizard` option in the `ResponseImplementation` Smash policy state.
    Charizard,
    /// `DiddyKong` option in the `ResponseImplementation` Smash policy state.
    DiddyKong,
    /// `Lucas` option in the `ResponseImplementation` Smash policy state.
    Lucas,
    /// `KingDedede` option in the `ResponseImplementation` Smash policy state.
    KingDedede,
    /// `Olimar` option in the `ResponseImplementation` Smash policy state.
    Olimar,
    /// `Lucario` option in the `ResponseImplementation` Smash policy state.
    Lucario,
    /// `Rob` option in the `ResponseImplementation` Smash policy state.
    Rob,
    /// `ToonLink` option in the `ResponseImplementation` Smash policy state.
    ToonLink,
    /// `Wolf` option in the `ResponseImplementation` Smash policy state.
    Wolf,
    /// `Villager` option in the `ResponseImplementation` Smash policy state.
    Villager,
    /// `MegaMan` option in the `ResponseImplementation` Smash policy state.
    MegaMan,
    /// `WiiFitTrainer` option in the `ResponseImplementation` Smash policy state.
    WiiFitTrainer,
    /// `RosalinaAndLuma` option in the `ResponseImplementation` Smash policy state.
    RosalinaAndLuma,
    /// `Greninja` option in the `ResponseImplementation` Smash policy state.
    Greninja,
    /// `Palutena` option in the `ResponseImplementation` Smash policy state.
    Palutena,
    /// `Robin` option in the `ResponseImplementation` Smash policy state.
    Robin,
    /// `Shulk` option in the `ResponseImplementation` Smash policy state.
    Shulk,
    /// `BowserJr` option in the `ResponseImplementation` Smash policy state.
    BowserJr,
    /// `DuckHunt` option in the `ResponseImplementation` Smash policy state.
    DuckHunt,
    /// `Ryu` option in the `ResponseImplementation` Smash policy state.
    Ryu,
    /// `Ken` option in the `ResponseImplementation` Smash policy state.
    Ken,
    /// `Cloud` option in the `ResponseImplementation` Smash policy state.
    Cloud,
    /// `Corrin` option in the `ResponseImplementation` Smash policy state.
    Corrin,
    /// `Bayonetta` option in the `ResponseImplementation` Smash policy state.
    Bayonetta,
    /// `Inkling` option in the `ResponseImplementation` Smash policy state.
    Inkling,
    /// `Ridley` option in the `ResponseImplementation` Smash policy state.
    Ridley,
    /// `Simon` option in the `ResponseImplementation` Smash policy state.
    Simon,
    /// `Richter` option in the `ResponseImplementation` Smash policy state.
    Richter,
    /// `Incineroar` option in the `ResponseImplementation` Smash policy state.
    Incineroar,
    /// `MiiBrawler` option in the `ResponseImplementation` Smash policy state.
    MiiBrawler,
    /// `MiiSwordfighter` option in the `ResponseImplementation` Smash policy state.
    MiiSwordfighter,
    /// `MiiGunner` option in the `ResponseImplementation` Smash policy state.
    MiiGunner,
    /// `IceClimbers` option in the `ResponseImplementation` Smash policy state.
    IceClimbers,
    /// `IceClimbersNana` option in the `ResponseImplementation` Smash policy state.
    IceClimbersNana,
    /// `PiranhaPlant` option in the `ResponseImplementation` Smash policy state.
    PiranhaPlant,
    /// `Joker` option in the `ResponseImplementation` Smash policy state.
    Joker,
    /// `Hero` option in the `ResponseImplementation` Smash policy state.
    Hero,
    /// `BanjoAndKazooie` option in the `ResponseImplementation` Smash policy state.
    BanjoAndKazooie,
    /// `Terry` option in the `ResponseImplementation` Smash policy state.
    Terry,
    /// `Byleth` option in the `ResponseImplementation` Smash policy state.
    Byleth,
    /// `MinMin` option in the `ResponseImplementation` Smash policy state.
    MinMin,
    /// `Steve` option in the `ResponseImplementation` Smash policy state.
    Steve,
    /// `Sephiroth` option in the `ResponseImplementation` Smash policy state.
    Sephiroth,
    /// `Pyra` option in the `ResponseImplementation` Smash policy state.
    Pyra,
    /// `Mythra` option in the `ResponseImplementation` Smash policy state.
    Mythra,
    /// `Kazuya` option in the `ResponseImplementation` Smash policy state.
    Kazuya,
    /// `Sora` option in the `ResponseImplementation` Smash policy state.
    Sora,
}
impl ResponseImplementation {
    pub fn for_kind(kind: i32) -> Option<Self> {
        match kind {
            0 => Some(Self::Mario),
            1 => Some(Self::DonkeyKong),
            2 => Some(Self::Link),
            3 => Some(Self::Samus),
            5 => Some(Self::Yoshi),
            7 => Some(Self::Fox),
            8 => Some(Self::Pikachu),
            6 => Some(Self::Kirby),
            9 => Some(Self::Luigi),
            11 => Some(Self::CaptainFalcon),
            crate::fighters::fighter_profiles::sonic::FIGHTER_KIND => Some(Self::Sonic),
            crate::fighters::fighter_profiles::krool::FIGHTER_KIND => Some(Self::KingKRool),
            crate::fighters::fighter_profiles::isabelle::FIGHTER_KIND => Some(Self::Isabelle),
            crate::fighters::fighter_profiles::pacman::FIGHTER_KIND => Some(Self::PacMan),
            crate::fighters::fighter_profiles::littlemac::FIGHTER_KIND => Some(Self::LittleMac),
            4 => Some(Self::DarkSamus),
            10 => Some(Self::Ness),
            12 => Some(Self::Jigglypuff),
            13 => Some(Self::Peach),
            14 => Some(Self::Daisy),
            15 => Some(Self::Bowser),
            16 => Some(Self::Sheik),
            17 => Some(Self::Zelda),
            18 => Some(Self::DrMario),
            19 => Some(Self::Pichu),
            20 => Some(Self::Falco),
            21 => Some(Self::Marth),
            22 => Some(Self::Lucina),
            23 => Some(Self::YoungLink),
            24 => Some(Self::Ganondorf),
            25 => Some(Self::Mewtwo),
            26 => Some(Self::Roy),
            27 => Some(Self::Chrom),
            28 => Some(Self::MrGameAndWatch),
            29 => Some(Self::MetaKnight),
            30 => Some(Self::Pit),
            31 => Some(Self::DarkPit),
            32 => Some(Self::ZeroSuitSamus),
            33 => Some(Self::Wario),
            34 => Some(Self::Snake),
            35 => Some(Self::Ike),
            36 => Some(Self::Squirtle),
            37 => Some(Self::Ivysaur),
            38 => Some(Self::Charizard),
            39 => Some(Self::DiddyKong),
            40 => Some(Self::Lucas),
            42 => Some(Self::KingDedede),
            43 => Some(Self::Olimar),
            44 => Some(Self::Lucario),
            45 => Some(Self::Rob),
            46 => Some(Self::ToonLink),
            47 => Some(Self::Wolf),
            48 => Some(Self::Villager),
            49 => Some(Self::MegaMan),
            50 => Some(Self::WiiFitTrainer),
            51 => Some(Self::RosalinaAndLuma),
            53 => Some(Self::Greninja),
            54 => Some(Self::Palutena),
            56 => Some(Self::Robin),
            57 => Some(Self::Shulk),
            58 => Some(Self::BowserJr),
            59 => Some(Self::DuckHunt),
            60 => Some(Self::Ryu),
            61 => Some(Self::Ken),
            62 => Some(Self::Cloud),
            63 => Some(Self::Corrin),
            64 => Some(Self::Bayonetta),
            65 => Some(Self::Inkling),
            66 => Some(Self::Ridley),
            67 => Some(Self::Simon),
            68 => Some(Self::Richter),
            71 => Some(Self::Incineroar),
            72 => Some(Self::MiiBrawler),
            73 => Some(Self::MiiSwordfighter),
            74 => Some(Self::MiiGunner),
            75 => Some(Self::IceClimbers),
            76 => Some(Self::IceClimbersNana),
            81 => Some(Self::PiranhaPlant),
            82 => Some(Self::Joker),
            83 => Some(Self::Hero),
            84 => Some(Self::BanjoAndKazooie),
            85 => Some(Self::Terry),
            86 => Some(Self::Byleth),
            87 => Some(Self::MinMin),
            88 => Some(Self::Steve),
            89 => Some(Self::Sephiroth),
            90 => Some(Self::Pyra),
            91 => Some(Self::Mythra),
            92 => Some(Self::Kazuya),
            93 => Some(Self::Sora),
            _ => None,
        }
    }
}
