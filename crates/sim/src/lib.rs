//! Engine-independent game rules for Poo Sticks. No rendering, no wall clock, no global state,
//! so the same crate can sit behind Bevy today or a C ABI for Unreal later.
pub mod bot;
pub mod creatures;
pub mod game;
pub mod river;
pub mod rng;
pub mod stick;

pub use creatures::{Creature, CreatureKind, CreatureState};
pub use game::{Cry, Event, Fellow, Game, Input, Mode, Stick, Twig};
pub use river::{Arch, Kind, River, SECTIONS, SolidKind};
