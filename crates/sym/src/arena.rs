//! A typed arena addressed by `u32` indices.
//!
//! Items are never freed one by one; [`Arena::clear`] drops them all and keeps the
//! allocation, so an arena reused across functions stops allocating once it has grown to
//! the largest function's size.

use std::fmt;

/// A growing vector of `T` addressed by `u32`.
pub struct Arena<T> {
    items: Vec<T>,
}

impl<T> Arena<T> {
    #[must_use]
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self { items: Vec::with_capacity(capacity) }
    }

    /// Stores `item` and returns its index.
    ///
    /// # Panics
    ///
    /// When the arena already holds `u32::MAX` items.
    pub fn alloc(&mut self, item: T) -> u32 {
        let index = u32::try_from(self.items.len()).expect("an arena holds fewer than 2^32 items");
        assert!(index != u32::MAX, "an arena holds fewer than 2^32 - 1 items");
        self.items.push(item);
        index
    }

    /// The item at `index`.
    ///
    /// # Panics
    ///
    /// When `index` was not returned by [`Arena::alloc`] since the last clear.
    #[must_use]
    #[inline]
    pub fn get(&self, index: u32) -> &T {
        &self.items[index as usize]
    }

    /// The item at `index`, mutably.
    ///
    /// # Panics
    ///
    /// When `index` was not returned by [`Arena::alloc`] since the last clear.
    #[inline]
    pub fn get_mut(&mut self, index: u32) -> &mut T {
        &mut self.items[index as usize]
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Drops every item and keeps the allocation.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Drops the items from `len` on, for undoing allocations made after a mark.
    pub fn truncate(&mut self, len: usize) {
        self.items.truncate(len);
    }

    /// Bytes reserved, used or not.
    #[must_use]
    pub fn reserved_bytes(&self) -> usize {
        self.items.capacity() * size_of::<T>()
    }

    /// The items in allocation order.
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.items
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> fmt::Debug for Arena<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Arena").field("len", &self.items.len()).finish_non_exhaustive()
    }
}
