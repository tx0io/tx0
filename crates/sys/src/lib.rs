//! The few operating system interfaces that the standard library does not offer.
//!
//! This is the only crate in the workspace that may use `unsafe`: to call the operating
//! system, and for the memory allocators, which hand out raw memory by their nature. Each call
//! is wrapped in a safe function directly next to it, with the reason it is sound, and
//! everything above that layer is ordinary safe code.

#![allow(unsafe_code)]

pub mod alloc;
pub mod counting;
pub mod cpu;
pub mod disk;
pub mod fs;
pub mod heap;
pub mod lock;
pub mod map;
pub mod path;
pub mod process;
#[cfg(unix)]
pub mod pty;
pub mod term;
#[cfg(unix)]
mod unix;
pub mod usage;
pub mod watch;

pub use map::Map;
