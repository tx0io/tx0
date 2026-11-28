//! Buffers that building a tree needs only while it runs, kept per thread from one file to
//! the next.
//!
//! Lexing, parsing and building write into growable arrays: tokens and trivia before
//! their number is known, the parser's events, the node and parent arrays while nodes are
//! opened, and the side tables a front end keeps for its grammar. Allocating them fresh
//! for every file costs page faults on memory that is thrown away a moment later, and
//! leaves the tree holding arrays reserved for a guess. So each thread keeps the buffers
//! of the last file, cleared, and the tree gets copies of exactly the size it needs.
//!
//! A buffer larger than [`KEEP_BYTES`] is not kept, so that a thread that once parsed a
//! huge file does not hold on to its memory, and [`release`] gives back what a thread
//! keeps, for servers that go idle.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::mem;

/// The largest buffer a thread keeps, in bytes. It holds the arrays of source files of a
/// few hundred kilobytes, which covers almost all of them.
pub const KEEP_BYTES: usize = 1 << 20;

/// How many buffers of one element type a thread keeps.
const KEEP_PER_TYPE: usize = 8;

thread_local! {
    /// For each element type, the kept buffers, as a `Vec<Vec<T>>`.
    static POOLS: RefCell<Vec<(TypeId, Box<dyn Any>)>> = const { RefCell::new(Vec::new()) };
}

/// An empty buffer, with the capacity of one the thread kept, if any.
#[must_use]
pub fn take<T: Copy + 'static>() -> Vec<T> {
    POOLS
        .try_with(|pools| {
            let Ok(mut pools) = pools.try_borrow_mut() else { return Vec::new() };
            pools
                .iter_mut()
                .find(|(id, _)| *id == TypeId::of::<T>())
                .and_then(|(_, pool)| pool.downcast_mut::<Vec<Vec<T>>>())
                .and_then(Vec::pop)
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

/// Keeps a buffer for later, cleared, unless it is too large or the thread keeps enough.
pub fn give<T: Copy + 'static>(mut buffer: Vec<T>) {
    if buffer.capacity() == 0 || buffer.capacity().saturating_mul(mem::size_of::<T>()) > KEEP_BYTES {
        return;
    }
    buffer.clear();
    let _ = POOLS.try_with(|pools| {
        let Ok(mut pools) = pools.try_borrow_mut() else { return };
        let found = pools.iter().position(|(id, _)| *id == TypeId::of::<T>());
        let index = found.unwrap_or_else(|| {
            pools.push((TypeId::of::<T>(), Box::new(Vec::<Vec<T>>::new())));
            pools.len() - 1
        });
        if let Some(pool) = pools[index].1.downcast_mut::<Vec<Vec<T>>>()
            && pool.len() < KEEP_PER_TYPE
        {
            pool.push(buffer);
        }
    });
}

/// A copy of a buffer's contents with no spare capacity, and the buffer kept for reuse.
#[must_use]
pub fn exact<T: Copy + 'static>(buffer: Vec<T>) -> Vec<T> {
    let copy = buffer.as_slice().to_vec();
    give(buffer);
    copy
}

/// Frees the buffers the current thread keeps.
pub fn release() {
    let _ = POOLS.try_with(|pools| {
        if let Ok(mut pools) = pools.try_borrow_mut() {
            *pools = Vec::new();
        }
    });
}
