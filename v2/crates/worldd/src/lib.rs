//! The world process's library (Engine v2, #2635): what `main`, its tests and the benches share: its checkers (I3,
//! #2686), its view tier (R3, #2697), which `v2/tools/bench/view-tier` drives, and the shipping of its log off the
//! machine (O3, #2732), and the thread that answers sync requests (C16, #3450). The binary is `main.rs`.
#![forbid(unsafe_code)]

/// `eprintln!` in this library: a line the clock says never holds it up (#6395, [`said::line`]).
macro_rules! eprintln {
    ($($line:tt)*) => { $crate::said::line($crate::said::To::Err, format!($($line)*)) };
}
/// `println!` in this library, as `eprintln!`.
macro_rules! println {
    ($($line:tt)*) => { $crate::said::line($crate::said::To::Out, format!($($line)*)) };
}

pub mod activity_kinds;
pub mod acts;
pub mod addons;
pub mod answers;
pub mod assembly;
pub mod away;
pub mod backup_claim;
pub mod bodies;
pub mod boot;
pub mod buildsafe;
pub mod carrier;
pub mod checkers;
pub mod climbs;
pub mod clock_end;
pub mod closed;
pub mod courses;
pub mod decks;
pub mod directory;
mod edit_joins;
mod edit_places;
pub mod engine;
pub mod entry_ends;
pub mod follow_walks;
pub mod handover;
pub mod held_way;
pub mod kept_ways;
pub mod lines;
pub mod loose;
mod made_things;
pub mod measures;
mod memory_room;
pub mod moves;
pub mod needs;
pub mod no_reach;
pub mod orders;
pub mod paces;
pub mod parts;
pub mod passing;
pub mod place_classes;
pub mod places;
pub mod refill;
pub mod removal;
pub mod roam;
pub use sim::said;
pub mod seed_parts;
pub mod setdown;
pub mod shipping;
pub mod shuts;
pub mod slides;
mod slot_room;
pub mod stalled;
pub mod start;
mod state_values;
pub mod stock;
pub mod stream_pause;
pub mod swing;
mod syncs;
pub use syncs::{SEAL_EVERY, SealClock};
pub mod testbodies;
pub mod town_compare;
pub mod undo;
pub mod unstick;
pub mod view_out;
pub mod views;
pub mod words;
pub mod worn;

/// Scratch: whether this run leaves the rule `what` out.
pub fn l21_mut(what: &str) -> bool {
    static ON: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ON.get_or_init(|| std::env::var("L21_MUT").unwrap_or_default()) == what
}
