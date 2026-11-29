//! The allocator under load. It is installed for this whole test binary, so the test harness
//! and everything it does runs on it too.

#![allow(unsafe_code)]
// Patterns and random sizes are cut to the width they need.
#![allow(clippy::cast_possible_truncation)]

use std::alloc::{GlobalAlloc, Layout};
use std::collections::BTreeMap;
use std::sync::mpsc;
use std::sync::{Arc, Barrier};
use std::thread;

use tx0_sys::alloc::Allocator;
use tx0_testkit::{Gen, Rng, cases, check, for_each_seed};

#[global_allocator]
static GLOBAL: Allocator = Allocator;

/// A block with a pattern derived from its id in every byte, so corruption or overlap with
/// another block shows when it is checked.
struct Live {
    ptr: *mut u8,
    layout: Layout,
    id: u64,
}

// SAFETY: a `Live` owns its block exclusively; the allocator accepts frees from any thread.
unsafe impl Send for Live {}

fn byte(id: u64, i: usize) -> u8 {
    (id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as u8 ^ (i as u8)
}

impl Live {
    fn new(layout: Layout, id: u64, zeroed: bool) -> Self {
        // SAFETY: the layouts drawn below all have a non-zero size.
        let ptr = unsafe { if zeroed { GLOBAL.alloc_zeroed(layout) } else { GLOBAL.alloc(layout) } };
        assert!(!ptr.is_null(), "allocation of {layout:?} failed");
        assert_eq!(ptr.addr() % layout.align(), 0, "{layout:?} is misaligned");
        if zeroed {
            // SAFETY: the block is `layout.size()` bytes long.
            let bytes = unsafe { std::slice::from_raw_parts(ptr, layout.size()) };
            assert!(bytes.iter().all(|&b| b == 0), "zeroed block of {layout:?} is not zero");
        }
        let live = Self { ptr, layout, id };
        live.fill();
        live
    }

    /// Writes the pattern. Large blocks get their ends and a stride, so
    /// that huge blocks do not dominate the run time.
    fn fill(&self) {
        for i in Self::probes(self.layout.size()) {
            // SAFETY: probes lie inside the block.
            unsafe { self.ptr.add(i).write(byte(self.id, i)) };
        }
    }

    fn verify(&self, len: usize) {
        self.verify_probes(self.layout.size(), len);
    }

    /// Checks the bytes that a block of `size` bytes was filled at, below `len`.
    fn verify_probes(&self, size: usize, len: usize) {
        for i in Self::probes(size).filter(|&i| i < len) {
            // SAFETY: as above.
            let got = unsafe { self.ptr.add(i).read() };
            assert_eq!(got, byte(self.id, i), "block {} of {:?} changed at byte {i}", self.id, self.layout);
        }
    }

    fn probes(size: usize) -> impl Iterator<Item = usize> {
        let stride = if size <= 4096 { 1 } else { 61 };
        (0..size).step_by(stride).chain(size.saturating_sub(64)..size)
    }

    fn realloc(&mut self, new_size: usize) {
        self.verify(self.layout.size());
        // SAFETY: the block is live and was allocated with this layout.
        let ptr = unsafe { GLOBAL.realloc(self.ptr, self.layout, new_size) };
        assert!(!ptr.is_null(), "reallocation to {new_size} failed");
        assert_eq!(ptr.addr() % self.layout.align(), 0, "reallocation lost the alignment");
        let old = self.layout.size();
        self.ptr = ptr;
        self.layout = Layout::from_size_align(new_size, self.layout.align()).unwrap();
        self.verify_probes(old, old.min(new_size));
        // The pattern depends only on the id and the offset, so writing it again over the
        // kept part changes nothing there and fills the new part.
        self.fill();
    }

    fn free(self) {
        self.verify(self.layout.size());
        // SAFETY: the block is live and was allocated with this layout.
        unsafe { GLOBAL.dealloc(self.ptr, self.layout) };
    }
}

/// Sizes around every interesting boundary: classes, pages, the huge limit.
fn draw_size(g: &mut Gen) -> usize {
    match g.below(10) {
        0..=4 => g.int_in(1..=256),
        5..=6 => g.int_in(1..=16 * 1024),
        7 => g.int_in(16 * 1024..=300 * 1024),
        8 => *g.pick(&[8, 16, 128, 129, 4096, 65536, 65537, 256 * 1024, 256 * 1024 + 1]),
        _ => g.int_in(256 * 1024..=6 << 20),
    }
}

fn draw_layout(g: &mut Gen) -> Layout {
    let size = draw_size(g);
    let align = if g.ratio(1, 4) { 1 << g.int_in(0..=17u32) } else { 8 };
    Layout::from_size_align(size, align).unwrap()
}

/// No two live blocks overlap.
fn assert_disjoint(live: &[Live]) {
    let mut ranges = BTreeMap::new();
    for block in live {
        ranges.insert(block.ptr.addr(), block.ptr.addr() + block.layout.size());
    }
    let mut end = 0;
    for (&start, &stop) in &ranges {
        assert!(start >= end, "blocks overlap at {start:#x}");
        end = stop;
    }
    assert_eq!(ranges.len(), live.len(), "two blocks start at the same address");
}

#[test]
fn random_sequences_keep_every_block_intact() {
    check("allocator_sequence", cases(40), |g| {
        let mut live: Vec<Live> = Vec::new();
        let steps = g.int_in(1..=300usize);
        for id in 0..steps as u64 {
            match g.below(8) {
                0..=3 => live.push(Live::new(draw_layout(g), id, g.ratio(1, 5))),
                4 | 5 if !live.is_empty() => {
                    let i = g.index(live.len());
                    live.swap_remove(i).free();
                }
                6 if !live.is_empty() => {
                    let i = g.index(live.len());
                    let size = draw_size(g);
                    live[i].realloc(size);
                }
                _ => {}
            }
            if id % 32 == 0 {
                assert_disjoint(&live);
            }
        }
        assert_disjoint(&live);
        for block in live {
            block.free();
        }
    });
}

#[test]
fn huge_blocks_grow_and_shrink_in_place_or_move_intact() {
    let mut block = Live::new(Layout::from_size_align(300 * 1024, 8).unwrap(), 7, false);
    for size in [1 << 20, 3 << 20, 9 << 20, 40 << 20, 2 << 20, 300 * 1024, 200 * 1024, 40, 5 << 20] {
        block.realloc(size);
    }
    block.free();
}

#[test]
fn zeroed_blocks_are_zero_even_when_memory_is_reused() {
    for round in 0..4u64 {
        let blocks: Vec<Live> = [24, 1000, 70_000, 300 * 1024, 3 << 20]
            .iter()
            .map(|&size| Live::new(Layout::from_size_align(size, 8).unwrap(), round, true))
            .collect();
        for block in blocks {
            block.free();
        }
    }
}

#[test]
fn alignments_up_to_two_mib_are_honored() {
    for shift in 0..=21 {
        for size in [1, 100, 70_000, 1 << 20] {
            let block = Live::new(Layout::from_size_align(size, 1 << shift).unwrap(), shift, false);
            block.free();
        }
    }
}

#[test]
fn ordinary_collections_work() {
    let mut map = std::collections::HashMap::new();
    for i in 0..100_000u32 {
        map.insert(i, i.to_string());
    }
    let mut total = 0usize;
    for i in (0..100_000u32).step_by(3) {
        total += map.remove(&i).unwrap().len();
    }
    assert_eq!(total, 162_964);
    let mut big: Vec<u64> = Vec::new();
    for i in 0..5_000_000 {
        big.push(i);
    }
    assert_eq!(big.iter().sum::<u64>(), 5_000_000 * 4_999_999 / 2);
}

/// An element whose variants leave most of its bytes unwritten, which a `Vec` still moves.
#[derive(Clone, Copy)]
enum Task {
    Open,
    Visit([u64; 3]),
}

/// Safe code copies the bytes of a block it never wrote: a `Vec` moves whole elements when it
/// grows or is reversed, padding and unwritten variants included. Whatever a block held
/// before it was handed out must not make it look freed when it is freed once, as checked
/// builds would then stop the program over a correct one.
#[test]
fn bytes_a_program_never_wrote_do_not_make_a_block_look_freed() {
    for elements in [2usize, 3, 4, 8, 16, 100] {
        for _ in 0..50 {
            let layout = Layout::array::<Task>(elements).unwrap();
            // A block of the size the vector will get, written and freed, so that the
            // vector is likely to get the same memory back.
            // SAFETY: the layout has a non-zero size; the block is freed with it.
            unsafe {
                let p = GLOBAL.alloc(layout);
                assert!(!p.is_null());
                p.write_bytes(0x5a, layout.size());
                GLOBAL.dealloc(p, layout);
            }
            let mut tasks: Vec<Task> = Vec::with_capacity(elements);
            tasks.push(Task::Visit([1, 2, 3]));
            while tasks.len() < elements {
                tasks.push(Task::Open);
            }
            tasks.reverse();
            assert!(matches!(tasks.last(), Some(Task::Visit([1, 2, 3]))));
            // Growing copies the unwritten bytes into a new block; dropping frees both once.
            tasks.push(Task::Open);
            tasks.reverse();
            drop(tasks);
        }
    }
}

/// Threads allocate, free their own blocks and hand others to the next thread, which frees
/// them: the remote free path, parked full pages and heaps of ended threads being adopted.
#[test]
fn threads_free_each_others_blocks() {
    for_each_seed(4, |seed| {
        let threads = 8;
        for _round in 0..3 {
            let barrier = Arc::new(Barrier::new(threads));
            let (senders, receivers): (Vec<_>, Vec<_>) =
                (0..threads).map(|_| mpsc::channel::<Live>()).unzip();
            let handles: Vec<_> = receivers
                .into_iter()
                .enumerate()
                .map(|(t, receive)| {
                    let send = senders[(t + 1) % threads].clone();
                    let barrier = Arc::clone(&barrier);
                    thread::spawn(move || {
                        let mut rng = Rng::new(seed ^ (t as u64) << 32);
                        let mut mine = Vec::new();
                        barrier.wait();
                        for step in 0..4000u64 {
                            let size = match rng.below(16) {
                                0..=11 => 1 + rng.below(512) as usize,
                                12..=14 => 1 + rng.below(64 * 1024) as usize,
                                _ => 256 * 1024 + rng.below(1 << 20) as usize,
                            };
                            let id = (t as u64) << 40 | step;
                            mine.push(Live::new(Layout::from_size_align(size, 8).unwrap(), id, false));
                            if rng.chance(1, 3) {
                                let i = rng.index(mine.len());
                                let _ = send.send(mine.swap_remove(i));
                            }
                            if rng.chance(1, 3) && !mine.is_empty() {
                                let i = rng.index(mine.len());
                                mine.swap_remove(i).free();
                            }
                            while let Ok(block) = receive.try_recv() {
                                if rng.chance(1, 2) { block.free() } else { mine.push(block) }
                            }
                        }
                        barrier.wait();
                        drop(send);
                        for block in mine {
                            block.free();
                        }
                        receive
                    })
                })
                .collect();
            drop(senders);
            // Blocks still in flight are freed here, on a thread that allocated none of them.
            for handle in handles {
                for block in handle.join().unwrap().try_iter() {
                    block.free();
                }
            }
        }
    });
}

/// Many short threads: each one's heap is parked when it ends and adopted by a later one.
#[test]
fn short_threads_reuse_parked_heaps() {
    let mut kept = Vec::new();
    for round in 0..200u64 {
        let handles: Vec<_> = (0..4)
            .map(|t| {
                thread::spawn(move || {
                    let blocks: Vec<Live> = (0..50)
                        .map(|i| {
                            Live::new(Layout::from_size_align(16 + i * 40, 8).unwrap(), round << 8 | t, false)
                        })
                        .collect();
                    blocks
                })
            })
            .collect();
        for handle in handles {
            let mut blocks = handle.join().unwrap();
            // Keep some blocks alive across rounds, freed later by another thread.
            kept.extend(blocks.drain(..5));
            for block in blocks {
                block.free();
            }
        }
    }
    let freer = thread::spawn(move || {
        for block in kept {
            block.free();
        }
    });
    freer.join().unwrap();
}

/// Threads free whole segments of another thread's blocks while that thread keeps
/// allocating, so its pages empty through remote frees, are taken back and their segments
/// given back while the freeing threads may still be finishing their frees.
#[test]
fn segments_emptied_by_other_threads_go_back_safely() {
    let workers = 6;
    let (send, receive) = mpsc::sync_channel::<Vec<Live>>(4);
    let receive = Arc::new(std::sync::Mutex::new(receive));
    let freers: Vec<_> = (0..workers)
        .map(|_| {
            let receive = Arc::clone(&receive);
            thread::spawn(move || {
                loop {
                    let batch = receive.lock().unwrap().recv();
                    let Ok(batch) = batch else { break };
                    for block in batch {
                        block.free();
                    }
                }
            })
        })
        .collect();
    let mut rng = Rng::new(7);
    let mut churn = Vec::new();
    for round in 0..300u64 {
        // About a segment of blocks of one class, all freed by other threads.
        let size = [48, 200, 1000, 3000, 20_000][rng.index(5)];
        let count = (4 << 20) / size;
        let batch: Vec<Live> = (0..count)
            .map(|i| Live::new(Layout::from_size_align(size, 8).unwrap(), round << 32 | i as u64, false))
            .collect();
        send.send(batch).unwrap();
        // Meanwhile this thread allocates and frees, taking back what the others freed.
        for step in 0..2000u64 {
            churn.push(Live::new(
                Layout::from_size_align(1 + rng.below(4096) as usize, 8).unwrap(),
                step,
                false,
            ));
            if churn.len() > 500 {
                churn.swap_remove(rng.index(churn.len())).free();
            }
        }
    }
    drop(send);
    for freer in freers {
        freer.join().unwrap();
    }
    for block in churn {
        block.free();
    }
}
