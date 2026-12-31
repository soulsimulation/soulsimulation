//! What several of worldd's test files use alike (#12300): a world made and served by the real program, a Soul's hand on
//! its socket, families of bodies, small worlds and entries. For tests only: no crate has it but as a dev-dependency.
//! A helper that one file needs stays in that file.

pub mod bodies;
pub mod crate_world;
pub mod files;
pub mod log;
pub mod ramp;
pub mod served;
pub mod values;
pub mod views;
pub mod web;
pub mod world_child;
