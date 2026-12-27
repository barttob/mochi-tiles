//! The Windows calls Mochi Tiles needs and Mochi's shared crates lack, wrapped in safe functions.

pub mod cloak;
pub mod desktops;
pub mod dialog;
pub mod environment;
pub mod games;
pub mod hiding;
pub mod limits;
pub mod mouse;
pub mod moves;
pub mod paint;
pub mod screens;
pub mod state;

pub use windows::core::{Error, Result};
