//! Work spread over threads with results in a fixed order.
//!
//! Every stage that checks or measures many files works the same way: a few threads take
//! the next item as soon as they are free, and the results are put back in the order of the
//! items, so that what comes out never depends on how the threads were scheduled.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// The number of threads to use by default: what the system says it can run at once, or one
/// if it cannot say. Asked once per process, since the answer reads the process's control
/// group files on Linux. `TX0_THREADS` (a positive number) overrides it, so that
/// measurements and the training of optimized builds do the same work on every machine.
#[must_use]
pub fn threads() -> usize {
    static THREADS: OnceLock<usize> = OnceLock::new();
    *THREADS.get_or_init(|| {
        std::env::var("TX0_THREADS")
            .ok()
            .and_then(|n| n.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or_else(|| thread::available_parallelism().map_or(1, usize::from))
    })
}

/// `f` applied to every item on up to `threads` threads, with the results in the order of
/// the items, or the first error a thread met; a thread stops at its first error, the others
/// finish what they took.
///
/// # Errors
///
/// The first error of `f`, in the order of the threads.
///
/// # Panics
///
/// If `f` panics.
pub fn try_map<T: Sync, R: Send, E: Send>(
    items: &[T],
    threads: usize,
    f: impl Fn(&T) -> Result<R, E> + Sync,
) -> Result<Vec<R>, E> {
    let next = AtomicUsize::new(0);
    let threads = threads.clamp(1, items.len().max(1));
    let parts: Vec<Result<Vec<(usize, R)>, E>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { return Ok(done) };
                        done.push((i, f(item)?));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
            .collect()
    });
    let mut all = Vec::with_capacity(items.len());
    for part in parts {
        all.extend(part?);
    }
    all.sort_by_key(|(i, _)| *i);
    Ok(all.into_iter().map(|(_, r)| r).collect())
}

#[cfg(test)]
mod tests {
    use super::{threads, try_map};

    #[test]
    fn results_keep_the_order_of_the_items_whatever_the_threads() {
        let items: Vec<u32> = (0..1000).collect();
        for n in [1, 2, 7, 64] {
            let doubled: Result<Vec<u32>, ()> = try_map(&items, n, |&x| Ok(x * 2));
            assert_eq!(doubled, Ok(items.iter().map(|x| x * 2).collect()));
        }
        assert!(threads() >= 1);
    }

    #[test]
    fn an_error_is_given_back_and_no_items_are_nothing_to_do() {
        let items: Vec<u32> = (0..100).collect();
        assert_eq!(try_map(&items, 4, |&x| if x == 50 { Err(x) } else { Ok(x) }), Err(50));
        assert_eq!(try_map(&[] as &[u32], 4, |&x| Ok::<u32, ()>(x)), Ok(Vec::new()));
    }
}
