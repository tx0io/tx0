//! Memory goes back to the system when it is no longer used. A test binary of its own with a
//! single test, so nothing else allocates while it measures.

#![cfg(target_os = "linux")]

use std::fs;
use std::thread;

use tx0_sys::alloc::{self, Allocator};

#[global_allocator]
static GLOBAL: Allocator = Allocator;

/// Resident memory of this process in bytes.
fn resident() -> usize {
    let statm = fs::read_to_string("/proc/self/statm").unwrap();
    let pages: usize = statm.split_whitespace().nth(1).unwrap().parse().unwrap();
    pages * 4096
}

fn churn() {
    // 256 MiB in blocks of many sizes, touched, then freed in an order unlike the allocation.
    let mut blocks: Vec<Vec<u8>> = (0..64 * 1024).map(|i| vec![1u8; 64 + (i % 61) * 64]).collect();
    blocks.extend((0..64).map(|_| vec![2u8; 1 << 20]));
    let half = blocks.len() / 2;
    let (a, b) = blocks.split_at_mut(half);
    a.reverse();
    b.reverse();
    drop(blocks);
}

#[test]
fn memory_goes_back_when_threads_end_and_on_trim() {
    let before = resident();
    let mapped_before = alloc::mapped();

    let worker = thread::spawn(churn);
    worker.join().unwrap();
    let after_thread = resident();
    assert!(
        after_thread < before + (24 << 20),
        "a thread that ended still holds memory: {} MiB before, {} MiB after",
        before >> 20,
        after_thread >> 20
    );
    assert!(alloc::mapped() < mapped_before + (24 << 20), "segments of an ended thread stay mapped");

    churn();
    let busy = resident();
    alloc::trim();
    let trimmed = resident();
    assert!(
        trimmed < before + (24 << 20),
        "trim left {} MiB resident (before {} MiB, busy {} MiB)",
        trimmed >> 20,
        before >> 20,
        busy >> 20
    );
}
