//! Mochi Tiles' rules, without Windows: where windows go in each layout, what a workspace holds, and the settings.
//! Everything that decides is here and tested; the rest of the program only finds out and carries out.

pub mod arrangement;
pub mod command;
pub mod config;
pub mod layout;
pub mod motion;
pub mod sheet;
pub mod status;
pub mod tree;
pub mod way_back;
pub mod why;
pub mod workspace;
pub mod world;

/// A window, by its handle's number.
pub type Id = isize;
