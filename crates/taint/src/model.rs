//! Models: what library calls do with data that comes from outside, as lines of text.
//!
//! The rows and their reader live in [`tx0_models::taint`], which also compiles them into
//! model packs with the other kinds of rows; the format is described there.

pub use tx0_models::taint::*;
