//! What the script compiler (`script`) writes and the game reads: a script's
//! commands, what items, skills and songs do, an animation's steps, how
//! much of each fits, and how text is broken into boxes. With the `bake`
//! feature they print themselves as Rust, for `game/build.rs`.

#![no_std]

#[cfg(any(test, feature = "bake"))]
extern crate std;

#[cfg(feature = "bake")]
use std::string::{String, ToString as _};

mod affinity;
mod anims;
mod board;
mod breaks;
mod habits;
mod items;
mod limits;
mod ops;
mod runes;
mod skills;
mod songs;
mod text;
mod written;

pub use affinity::*;
pub use anims::*;
pub use board::*;
pub use breaks::*;
pub use habits::*;
pub use items::*;
pub use limits::*;
pub use ops::*;
pub use runes::*;
pub use skills::*;
pub use songs::*;
pub use text::*;
pub use written::*;

/// FNV-1a: a name by number, for saves.
pub fn hash(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// `value` as Rust, for the code the game's build script writes.
#[cfg(feature = "bake")]
pub fn rust(value: &impl databake::Bake) -> String {
    value.bake(&databake::CrateEnv::default()).to_string()
}

#[cfg(all(test, feature = "bake"))]
mod tests {
    use super::*;

    /// What's printed is what's there, by its path here.
    #[test]
    fn values_print_as_rust() {
        let op = Op::Cards {
            who: "mira",
            deck: &[0, 1],
            skill: (2, 3),
            rules: Rules::KEEPS,
        };
        let code: String = rust(&op).split_whitespace().collect();
        assert_eq!(
            code,
            "defs::Op::Cards{who:\"mira\",deck:&[0u16,1u16],skill:(2u8,3u8),rules:defs::Rules\
             {friendly:false,open:false,sudden_death:false,level:0u8,},}"
        );
        let sum = Num::Calc(Calc::Sub, &Num::Money, &Num::Int(5));
        let code: String = rust(&sum).split_whitespace().collect();
        assert_eq!(
            code,
            "defs::Num::Calc(defs::Calc::Sub,&defs::Num::Money,&defs::Num::Int(5u32,),)"
        );
    }
}
