//! Drawing the parts of an interface into a buffer.
//!
//! Widgets are functions and small structs that draw into a [`Buffer`](crate::Buffer)
//! within a [`Rect`](crate::Rect). They keep no state between frames except what is passed
//! in, such as a [`ListState`], so a frame is a pure function of the program's state.

mod block;
mod buttons;
mod help;
mod input_line;
mod list;
mod tabs;
mod text;

pub use block::{Block, Borders};
pub use buttons::{ButtonSpec, ButtonStyles, buttons, buttons_width};
pub use help::{Help, HelpSection};
pub use input_line::{InputAction, InputLine};
pub use list::{ListState, list};
pub use tabs::tabs;
pub use text::{Line, Span, paragraph, status_bar};
