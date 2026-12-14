//! Guild Master simulation core.
//!
//! Engine-independent: this crate must never depend on an engine crate (godot, bevy, ...).
//! It owns every rule and all game state; presentation layers send [`sim::Command`]s and
//! read state back.

pub mod agents;
pub mod calendar;
pub mod character;
pub mod combat;
pub mod content;
pub mod expedition;
pub mod faith;
pub mod generate;
pub mod hall;
pub mod ids;
pub mod injury;
pub mod items;
pub mod levels;
pub mod life;
pub mod loot;
pub mod mood;
pub mod nav;
pub mod places;
pub mod professions;
pub mod relations;
pub mod rng;
pub mod save;
pub mod sim;
pub mod snapshot;
pub mod social;
pub mod specs;
pub mod stats;
pub mod storyteller;
pub mod world;

pub use character::{CharId, Character};
pub use content::ContentDb;
pub use sim::{Command, NewGame, Sim};
pub use world::World;
