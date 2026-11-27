//! The few operating system interfaces that the standard library does not offer.
//!
//! This is the only crate in the workspace that may use `unsafe`, and only to call the
//! operating system and, for benchmarks, to wrap the system allocator. Each call is wrapped
//! in a safe function directly next to it, with the reason it is sound, and everything above
//! that layer is ordinary safe code.

#![allow(unsafe_code)]

pub mod alloc;
pub mod cpu;
#[cfg(all(unix, target_pointer_width = "64"))]
pub mod map;
#[cfg(unix)]
pub mod pty;
pub mod term;
#[cfg(unix)]
mod unix;
pub mod watch;
