//! Strict JSON reading and byte-stable JSON writing.
//!
//! [`parse`] accepts exactly RFC 8259 and nothing more: no comments, no trailing commas, no
//! `NaN`, no lone surrogates, no duplicate keys, and a bounded nesting depth. It returns an
//! error for every other input and never panics. [`Writer`] produces compact output whose
//! bytes depend only on the values written. [`build`] has short constructors of values.

pub mod build;
mod read;
mod value;
mod write;

pub use read::{Error, ErrorKind, MAX_DEPTH, parse};
pub use value::{Number, Value};
pub use write::{Writer, escape_into};
