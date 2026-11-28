//! Terminal pieces that tx0 keeps for itself: a terminal emulator for tests, input parsing,
//! color detection and Unicode widths. The interface of `tx0 ui` draws with ratatui; this
//! crate is what reads terminals rather than drawing on them.
//!
//! [`Screen`] interprets what a program writes to a terminal the way a terminal does, so
//! tests of `tx0 ui` look at the screen a person would see. Input bytes become keys, mouse
//! events, pastes and replies to queries through the [`Parser`], which `tx0 ui` uses to read
//! the terminal's background color. A [`Buffer`] of cells and the [`Renderer`], which writes
//! only the cells that changed, are what the emulator is tested with. [`ColorMode`] says
//! what colors a terminal can show from its environment.
//!
//! Widths follow the Unicode tables in [`width`]: East Asian wide characters and emoji
//! take two columns, combining marks none.

// Cell positions and sizes are `u16`, as terminals count them. Values are narrowed only
// after being limited to the screen or the buffer, so the casts cannot truncate.
#![allow(clippy::cast_possible_truncation)]

mod buffer;
pub mod input;
pub mod layout;
mod render;
mod screen;
mod style;
pub mod width;
mod width_table;

pub use buffer::{Buffer, Cell};
pub use input::{Event, Key, KeyCode, Mods, Mouse, MouseKind, Parser, Reply};
pub use layout::{Constraint, Direction, Rect};
pub use render::Renderer;
pub use screen::Screen;
pub use style::{Attrs, Color, ColorEnv, ColorMode, Style};
