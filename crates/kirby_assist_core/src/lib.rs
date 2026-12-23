//! Platform-independent assistance policy for Kirby Assist.
//!
//! The types in this crate are deliberately *logical*, not reverse-engineered
//! Switch controller structs. The implemented Switch adapter in `src/live.rs`
//! converts requests using `native_input`; the host validator checks configuration.
//!
//! Assistance tools use focused state machines driven by copied observations.
//! The live adapter supplies detection and controller translation, with explicit
//! transition, cancellation, and native-delivery checks.
//! This crate can be tested on a computer without Skyline or a connected Switch.

// Serialized identities in declaration order. The first spelling is used on save.
macro_rules! named_enum {
    ($(#[$attr:meta])* $vis:vis enum $name:ident {
        $($(#[$item:meta])* $variant:ident => $token:literal $(| $alias:literal)* => $label:literal),+ $(,)?
    }) => {
        named_enum! {
            $(#[$attr])* $vis enum $name {
                $($(#[$item])* $variant => $token $(| $alias)*),+
            }
        }
        impl $name {
            pub const fn label(self) -> &'static str {
                match self { $(Self::$variant => $label),+ }
            }
        }
    };
    ($(#[$attr:meta])* $vis:vis enum $name:ident {
        $($(#[$item:meta])* $variant:ident => $token:literal $(| $alias:literal)*),+ $(,)?
    }) => {
        $(#[$attr])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum $name { $($(#[$item])* $variant),+ }
        impl $name {
            pub const ALL: [Self; [$($token),+].len()] = [$(Self::$variant),+];
            pub const fn spellings(self) -> &'static [&'static str] {
                match self { $(Self::$variant => &[$token $(, $alias)*]),+ }
            }
            pub const fn token(self) -> &'static str { self.spellings()[0] }
            pub fn from_token(token: &str) -> Option<Self> {
                match token {
                    $($token $(| $alias)* => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

pub mod config;
pub use config::document as central_config;
/// Fighter reference facts, profiles, native state tables and fighter-specific policies.
pub mod fighters;
pub use shared::input::{live_input, manual_controls};
/// Shared assistance policies, arbitration and survival responses.
pub mod assistance;
pub use assistance as policies;
pub mod runtime;
pub mod sequence_config;
pub mod settings_menu;
/// Contracts and survival responses shared by every policy.
pub mod shared;

/// Wire identifiers shared with the offline recording decoder.
pub mod recording_schema {
    /// Fixed payload length excludes the six-byte header and optional controller data.
    #[derive(Clone, Copy)]
    pub struct Section {
        pub id: u16,
        pub payload: usize,
        pub limit: usize,
    }

    impl Section {
        pub const fn encoded_len(self) -> usize { 6 + self.payload }

        fn write_header(self, out: &mut Vec<u8>, extra: usize) {
            out.extend_from_slice(&self.id.to_le_bytes());
            out.extend_from_slice(&((self.payload + extra) as u32).to_le_bytes());
        }
    }

    include!(concat!(env!("OUT_DIR"), "/recording_schema.rs"));

    impl Query {
        pub fn value_type(self) -> u8 {
            TYPES[self as usize]
        }
    }

    pub fn query_value_type(id: u16) -> Option<u8> {
        TYPES.get(usize::from(id)).copied().filter(|&kind| kind != 0)
    }
}
