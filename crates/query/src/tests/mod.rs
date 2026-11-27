//! Tests that need the internals of the engine: the model checker, the synchronization of the
//! engine explored under it, and the state left behind by cancellation.

pub(crate) mod cancellation;
mod model_checker;
mod scenarios;

use std::sync::Arc;

use crate::{Cx, Durability, Engine, EngineConfig, Input, Priority, Query, Registry, Workspace};

/// Preemptions explored by the model checker, `TX0_PREEMPTIONS` if set.
fn preemptions(default: usize) -> usize {
    std::env::var("TX0_PREEMPTIONS").map_or(default, |v| v.parse().expect("TX0_PREEMPTIONS must be a number"))
}

pub(crate) struct Number;
impl Input for Number {
    const NAME: &'static str = "number";
    type Key = u32;
    type Value = u64;
}

/// The number plus one.
pub(crate) struct Succ;
impl Query for Succ {
    const NAME: &'static str = "succ";
    type Key = u32;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &u32) -> u64 {
        cx.input::<Number>(key).map_or(0, |n| *n) + 1
    }
}

/// The sum of `Succ` over the keys, read with one `get_all`.
pub(crate) struct Sum;
impl Query for Sum {
    const NAME: &'static str = "sum";
    type Key = Vec<u32>;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, keys: &Vec<u32>) -> u64 {
        cx.get_all::<Succ>(keys).iter().map(|v| **v).sum()
    }
}

/// The number, and a panic where there is none.
pub(crate) struct Strict;
impl Query for Strict {
    const NAME: &'static str = "strict";
    type Key = u32;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &u32) -> u64 {
        cx.input::<Number>(key).map_or_else(|| panic!("no number at {key}"), |n| *n)
    }
}

/// The sum of `Strict` over the keys, read with one `get_all`.
pub(crate) struct StrictSum;
impl Query for StrictSum {
    const NAME: &'static str = "strict_sum";
    type Key = Vec<u32>;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, keys: &Vec<u32>) -> u64 {
        cx.get_all::<Strict>(keys).iter().map(|v| **v).sum()
    }
}

/// `Ring(k)` reads `Ring((k + 1) % n)`, where `n` is the number at key 0, so the rings form a
/// cycle. Odd keys read their successor in one `get_all` with `Ring(1000)`, which reads nothing,
/// so that the cycle can cross threads.
pub(crate) struct Ring;
impl Query for Ring {
    const NAME: &'static str = "ring";
    type Key = u32;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &u32) -> u64 {
        ring::<Self>(cx, *key, key % 2 == 1)
    }
}

/// As `Ring`, but every key reads its successor in a `get_all`, so that the threads on the
/// cycle wait for each other through nested fan-outs.
pub(crate) struct FanRing;
impl Query for FanRing {
    const NAME: &'static str = "fan_ring";
    type Key = u32;
    type Value = u64;
    type Emit = ();
    fn compute(cx: &Cx<'_>, key: &u32) -> u64 {
        ring::<Self>(cx, *key, true)
    }
}

fn ring<Q: Query<Key = u32, Value = u64>>(cx: &Cx<'_>, key: u32, fan: bool) -> u64 {
    let n = u32::try_from(cx.input::<Number>(&0).map_or(1, |n| *n)).expect("small");
    let next = (key + 1) % n;
    match key {
        1000.. => 0,
        _ if fan => cx.get_all::<Q>(&[next, 1000]).iter().map(|v| **v).sum(),
        _ => *cx.get::<Q>(&next),
    }
}

fn registry() -> Registry {
    Registry::new()
        .input::<Number>()
        .query::<Succ>()
        .query::<Sum>()
        .query::<Strict>()
        .query::<StrictSum>()
        .query::<Ring>()
        .query::<FanRing>()
        .query::<cancellation::Tree>()
}

/// A workspace with one spare worker, which keeps compensation in play without multiplying
/// the threads the model checker has to interleave.
fn workspace(threads: usize) -> Arc<Workspace> {
    let config = EngineConfig { spare_threads: 1, ..EngineConfig::with_threads(threads) };
    Engine::new(config, registry()).workspace()
}

fn set(ws: &Workspace, key: u32, value: u64) {
    let mut edit = ws.edit();
    edit.set::<Number>(key, value, Durability::Low);
    edit.commit();
}

fn run<Q: Query>(ws: &Workspace, key: &Q::Key) -> Result<Arc<Q::Value>, crate::Cancelled> {
    ws.snapshot(Priority::Interactive).run::<Q>(key)
}
