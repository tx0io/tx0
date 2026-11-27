//! The few operating system interfaces that the standard library does not offer.
//!
//! This is the only crate in the workspace that may use `unsafe`, and only to call the
//! operating system (memory maps, file notification, the heap) and, for benchmarks, to wrap
//! the system allocator. Each call is wrapped in a safe function directly next to it, with
//! the reason it is sound, and everything above that layer is ordinary safe code.

#![allow(unsafe_code)]

pub mod alloc;
pub mod heap;
pub mod map;
pub mod watch;

pub use map::Map;
