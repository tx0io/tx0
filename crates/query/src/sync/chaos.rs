//! Seeded perturbation of thread schedules.
//!
//! A thread with chaos enabled may yield or sleep briefly before each synchronization
//! operation. The choices come from a generator seeded per thread, so a failing seed shows the
//! same kind of schedule again, although the operating system still decides the rest. Results
//! must not change; chaos only makes rare interleavings common.

use std::cell::Cell;
use std::thread;
use std::time::Duration;

thread_local! {
    static STATE: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Enables chaos on the current thread until the returned guard is dropped.
pub(crate) fn enable(seed: u64) -> Enabled {
    Enabled(STATE.replace(Some(seed)))
}

/// Restores the previous chaos setting of the thread when dropped.
#[derive(Debug)]
pub(crate) struct Enabled(Option<u64>);

impl Drop for Enabled {
    fn drop(&mut self) {
        STATE.set(self.0);
    }
}

pub(super) fn perturb() {
    let Some(state) = STATE.get() else { return };
    let (choice, next) = split_mix(state);
    STATE.set(Some(next));
    // Mostly short yields, which reorder threads that are ready; rarely a sleep long enough
    // for a waiting thread to block, which wakeup bugs need.
    match choice % 1024 {
        0..=63 => thread::yield_now(),
        64 => thread::sleep(Duration::from_micros(choice >> 58)),
        _ => {}
    }
}

/// Mixes `seed` with a stream number, for seeding several threads from one seed.
pub(crate) fn derive(seed: u64, stream: u64) -> u64 {
    split_mix(seed ^ stream.wrapping_mul(0x9e37_79b9_7f4a_7c15)).0
}

/// One step of `SplitMix64`: returns an output and the next state.
fn split_mix(state: u64) -> (u64, u64) {
    let next = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = next;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31), next)
}
