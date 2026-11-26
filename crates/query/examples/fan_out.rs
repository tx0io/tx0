//! Measures how a wide fan-out of independent queries scales with the number of workers.
//!
//! `cargo run --release --example fan_out [items] [work]` computes `items` queries of `work`
//! rounds of mixing each, once from scratch and once after an edit that changes half of the
//! inputs without changing any result: those queries run again, and early cutoff stops there.

use std::time::Instant;

use tx0_query::{Cx, Durability, Engine, EngineConfig, Input, Priority, Query, Registry};

struct Seed;
impl Input for Seed {
    const NAME: &'static str = "seed";
    type Key = u32;
    type Value = u64;
}

struct Rounds;
impl Input for Rounds {
    const NAME: &'static str = "rounds";
    type Key = ();
    type Value = u64;
}

/// A CPU-bound function of one input.
struct Mix;
impl Query for Mix {
    const NAME: &'static str = "mix";
    type Key = u32;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &u32) -> u64 {
        let rounds = cx.input::<Rounds>(&()).map_or(0, |r| *r);
        let mut x = cx.input::<Seed>(key).map_or(0, |s| *s) / 2;
        for _ in 0..rounds {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        }
        x
    }
}

struct Total;
impl Query for Total {
    const NAME: &'static str = "total";
    type Key = u32;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, items: &u32) -> u64 {
        let keys: Vec<u32> = (0..*items).collect();
        cx.get_all::<Mix>(&keys).iter().fold(0, |a, v| a ^ **v)
    }
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u64>().expect("a number"));
    let items = u32::try_from(args.next().unwrap_or(20_000)).expect("fewer than 2^32 items");
    let work = args.next().unwrap_or(20_000);
    let available = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    println!("{items} items of {work} rounds, {available} hardware threads");
    println!("{:>7} {:>10} {:>8} {:>10} {:>8}", "threads", "cold ms", "speedup", "edit ms", "speedup");

    let mut base = None;
    let mut threads = 1;
    while threads <= available {
        let registry = Registry::new().input::<Seed>().input::<Rounds>().query::<Mix>().query::<Total>();
        let ws = Engine::new(EngineConfig::with_threads(threads), registry).workspace();
        let mut edit = ws.edit();
        edit.set::<Rounds>((), work, Durability::High);
        for key in 0..items {
            edit.set::<Seed>(key, u64::from(key) * 2, Durability::Low);
        }
        edit.commit();

        let start = Instant::now();
        let cold = ws.snapshot(Priority::Interactive).run::<Total>(&items).expect("not cancelled");
        let cold_time = start.elapsed();

        // The odd seeds grow by one, which `Mix` halves away.
        let mut edit = ws.edit();
        for key in 0..items {
            edit.set::<Seed>(key, u64::from(key) * 2 + u64::from(key % 2), Durability::Low);
        }
        edit.commit();
        let start = Instant::now();
        let warm = ws.snapshot(Priority::Interactive).run::<Total>(&items).expect("not cancelled");
        let edit_time = start.elapsed();
        assert_eq!(cold, warm, "the edit changes no result");

        let (cold_ms, edit_ms) = (cold_time.as_secs_f64() * 1e3, edit_time.as_secs_f64() * 1e3);
        let (cold_base, edit_base) = *base.get_or_insert((cold_ms, edit_ms));
        println!(
            "{threads:>7} {cold_ms:>10.1} {:>7.2}x {edit_ms:>10.1} {:>7.2}x",
            cold_base / cold_ms,
            edit_base / edit_ms
        );
        threads *= 2;
    }
}
