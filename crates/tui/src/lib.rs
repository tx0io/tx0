//! Terminal user interfaces without outside libraries.
//!
//! A program draws each frame into a [`Buffer`] of cells, as if it drew the whole screen.
//! The [`Renderer`] compares the frame with the previous one and writes only the cells
//! that changed, with as few escape sequences as it can, inside a synchronized update so
//! the terminal never shows half a frame. Input bytes become keys, mouse events, pastes
//! and replies to queries through the [`Parser`]. [`layout`] divides the screen and
//! [`widgets`] draw lists, text, tabs, buttons, an input line and the like into a buffer.
//!
//! Everything above [`Session`], which owns the real terminal, works on buffers and bytes,
//! so it is tested without a terminal: [`Screen`] interprets the renderer's output the way
//! a terminal does.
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
mod session;
mod style;
pub mod widgets;
pub mod width;
mod width_table;

pub use buffer::{Buffer, Cell};
pub use input::{Event, Key, KeyCode, Mods, Mouse, MouseKind, Parser, Reply};
pub use layout::{Constraint, Direction, Rect};
pub use render::Renderer;
pub use screen::Screen;
pub use session::{Capabilities, Polled, Session, restore_after_panic};
pub use style::{Attrs, Color, ColorEnv, ColorMode, Style};
