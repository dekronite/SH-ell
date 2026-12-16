//! The overlay picker: a one-shot process that exits when closed.
//!
//! `app` holds state and decides what happens, `input` maps mouse and keys onto
//! it, `view` draws it, and `wayland` is the only part that knows the protocol.

mod app;
mod blur;
mod carousel;
mod input;
mod keys;
mod model;
mod motion;
mod online;
mod preview;
mod textures;
mod view;
mod wayland;

pub use wayland::run;
