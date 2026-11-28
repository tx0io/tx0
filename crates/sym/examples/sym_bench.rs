//! Benchmarks of the symbolic core: term construction, state forks and joins, and solver
//! steps per query.
//!
//! ```text
//! cargo run --release -p tx0-sym --example sym_bench            # all three
//! cargo run --release -p tx0-sym --example sym_bench -- smt DIR # replay recorded queries
//! ```
//!
//! Times are thread CPU time, so that a loaded machine distorts them less. Solver queries
//! are synthetic path conditions shaped like those of Go functions (nil checks, error
//! correlation, bounds against lengths, loop counters, masks) until recorded queries from
//! the nullness rule replace them through the `smt` mode.

#![allow(clippy::many_single_char_names, clippy::cast_precision_loss)]

use std::time::Duration;

use tx0_sym::solve::{Budget, Check, Solver, smtlib};
use tx0_sym::{Maps, Op, PMap, Sort, TermId, Terms};
use tx0_sys::counting::{Counting, thread_allocations};
use tx0_testkit::Rng;

#[global_allocator]
static COUNTING: Counting = Counting::new();

fn cpu() -> Duration {
    tx0_sys::cpu::thread_time().unwrap_or_default()
}

fn since(start: Duration) -> Duration {
    cpu().saturating_sub(start)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, dir] if mode == "smt" => replay(dir),
        [mode] if mode == "terms" => terms(),
        [mode] if mode == "maps" => maps(),
        [mode] if mode == "solver" => solver(),
        _ => {
            terms();
            maps();
            solver();
        }
    }
}

/// 10 M term constructions (calls of `Terms::mk`, through its helpers) in functions of
/// about 10 000 each over 64 variables, the arena cleared between functions as the engine
/// does.
fn terms() {
    const TOTAL: u64 = 10_000_000;
    const PER_FUNCTION: u64 = 4_000;
    let mut t = Terms::new();
    let mut rng = Rng::new(7);
    let mut peak = 0usize;
    let mut distinct = 0usize;
    let mut warm_allocations = 0u64;
    let start = cpu();
    let mut made = 0u64;
    let mut function = 0u64;
    while made < TOTAL {
        let before = thread_allocations();
        let s = Sort::Int(64);
        let mut recent: Vec<TermId> = Vec::with_capacity(64);
        for i in 0..PER_FUNCTION {
            let x = t.var(s, u32::try_from(rng.below(64)).unwrap_or(0));
            // Constructions per kind, the variable included.
            made += [3, 3, 2, 3, 4, 3, 3, 2][(i % 8) as usize];
            let term = match i % 8 {
                0 | 1 => {
                    let k = t.int(64, i64::try_from(rng.below(64)).unwrap_or(0));
                    t.add(x, k)
                }
                2 => {
                    let y = recent.get(rng.index(recent.len().max(1))).copied().unwrap_or(x);
                    t.sub(y, x)
                }
                3 => {
                    let y = recent.get(rng.index(recent.len().max(1))).copied().unwrap_or(x);
                    let c = t.slt(x, y);
                    t.not(c)
                }
                4 => {
                    let r = t.var(Sort::Ref, u32::try_from(rng.below(32)).unwrap_or(0));
                    let null = t.null();
                    t.eq(r, null)
                }
                5 => {
                    let r = t.var(Sort::Ref, u32::try_from(rng.below(32)).unwrap_or(0));
                    t.len_of(64, r)
                }
                6 => {
                    let m = t.int(64, 0xff);
                    t.mk(Op::BitAnd, &[x, m])
                }
                _ => {
                    let y = recent.get(rng.index(recent.len().max(1))).copied().unwrap_or(x);
                    t.mul(x, y)
                }
            };
            if t.sort(term) != s {
                continue;
            }
            if recent.len() < 64 {
                recent.push(term);
            } else {
                recent[rng.index(64)] = term;
            }
        }
        distinct += t.len();
        peak = peak.max(t.reserved_bytes());
        if function > 0 {
            // `recent` allocates once per function; everything else must reuse the arena.
            warm_allocations += thread_allocations() - before - 1;
        }
        function += 1;
        t.clear();
    }
    let elapsed = since(start);
    println!("terms: {made} constructions in {function} functions, {distinct} distinct terms");
    println!(
        "terms: {:.1} ns per construction, peak arena {} KiB, {} allocations after the first function",
        elapsed.as_secs_f64() * 1e9 / made as f64,
        peak / 1024,
        warm_allocations
    );
}

/// 1 M forks and joins of an environment of 300 entries, with 1 to 4 writes per branch,
/// in functions of 1 000 forks each.
fn maps() {
    const ROUNDS: u64 = 1_000_000;
    const PER_FUNCTION: u64 = 1_000;
    let mut maps: Maps<u32> = Maps::new();
    let mut rng = Rng::new(11);
    let mut peak = 0usize;
    let mut nodes = 0usize;
    let mut calls = 0u64;
    let mut env = PMap::EMPTY;
    let start = cpu();
    for round in 0..ROUNDS {
        if round % PER_FUNCTION == 0 {
            nodes += maps.nodes();
            peak = peak.max(maps.reserved_bytes());
            maps.clear();
            env = PMap::EMPTY;
            for k in 0..300u32 {
                env = maps.insert(env, k, k);
            }
        }
        // Fork: both branches start from env.
        let mut left = env;
        let mut right = env;
        for _ in 0..=rng.below(3) {
            let k = u32::try_from(rng.below(300)).unwrap_or(0);
            left = maps.insert(left, k, u32::try_from(rng.below(4)).unwrap_or(0));
        }
        for _ in 0..=rng.below(3) {
            let k = u32::try_from(rng.below(300)).unwrap_or(0);
            right = maps.insert(right, k, u32::try_from(rng.below(4)).unwrap_or(0));
        }
        // Join: keep the values both branches agree on.
        env = maps.join_with(left, right, &mut |_, a, b| {
            calls += 1;
            Some(a.max(b))
        });
    }
    let elapsed = since(start);
    nodes += maps.nodes();
    peak = peak.max(maps.reserved_bytes());
    println!(
        "maps: {ROUNDS} forks and joins, {:.1} ns each, {:.2} combine calls per join, {} nodes made, peak store {} KiB",
        elapsed.as_secs_f64() * 1e9 / ROUNDS as f64,
        calls as f64 / ROUNDS as f64,
        nodes,
        peak / 1024
    );
}

/// A random condition of the kinds Go path conditions have, over a function's values.
fn condition(t: &mut Terms, rng: &mut Rng) -> TermId {
    let s = Sort::Int(64);
    let v = |t: &mut Terms, rng: &mut Rng| t.var(s, u32::try_from(rng.below(12)).unwrap_or(0));
    let r = |t: &mut Terms, rng: &mut Rng| t.var(Sort::Ref, 100 + u32::try_from(rng.below(6)).unwrap_or(0));
    let c = match rng.below(9) {
        0 | 1 => {
            let p = r(t, rng);
            let null = t.null();
            t.eq(p, null)
        }
        2 => {
            // err != nil correlated with a result: err == nil || x == 0.
            let e = r(t, rng);
            let null = t.null();
            let ok = t.eq(e, null);
            let x = v(t, rng);
            let zero = t.int(64, 0);
            let z = t.eq(x, zero);
            t.or(ok, z)
        }
        3 => {
            let i = v(t, rng);
            let xs = r(t, rng);
            let len = t.len_of(64, xs);
            t.slt(i, len)
        }
        4 => {
            let i = v(t, rng);
            let one = t.int(64, 1);
            let i1 = t.add(i, one);
            let n = v(t, rng);
            t.sle(i1, n)
        }
        5 => {
            let x = v(t, rng);
            let k = t.int(64, i64::try_from(rng.below(10)).unwrap_or(0));
            t.eq(x, k)
        }
        6 => {
            let x = v(t, rng);
            let m = t.int(64, 7);
            let low = t.mk(Op::BitAnd, &[x, m]);
            let zero = t.int(64, 0);
            t.eq(low, zero)
        }
        7 => {
            let a = v(t, rng);
            let b = v(t, rng);
            let d = t.sub(a, b);
            let zero = t.int(64, 0);
            t.eq(d, zero)
        }
        _ => {
            let x = v(t, rng);
            let zero = t.int(64, 0);
            t.sle(zero, x)
        }
    };
    if rng.chance(1, 2) { t.not(c) } else { c }
}

fn percentile(sorted: &[u32], p: f64) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

fn report(name: &str, mut steps: Vec<u32>, answers: [u64; 3], elapsed: Duration) {
    steps.sort_unstable();
    let n = steps.len().max(1);
    println!(
        "{name}: {} queries, sat {} unsat {} unknown {}; steps p50 {} p90 {} p99 {} max {}; {:.2} µs per query",
        steps.len(),
        answers[0],
        answers[1],
        answers[2],
        percentile(&steps, 0.5),
        percentile(&steps, 0.9),
        percentile(&steps, 0.99),
        steps.last().copied().unwrap_or(0),
        elapsed.as_secs_f64() * 1e6 / n as f64
    );
}

fn tally(answers: &mut [u64; 3], c: &Check) {
    match c {
        Check::Sat(_) => answers[0] += 1,
        Check::Unsat => answers[1] += 1,
        Check::Unknown => answers[2] += 1,
    }
}

/// Writes the query to `TX0_SYM_DUMP/<n>.smt2` when that variable is set.
fn dump(t: &Terms, atoms: &[TermId], n: usize) {
    if let Ok(dir) = std::env::var("TX0_SYM_DUMP") {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(format!("{dir}/{n:06}.smt2"), smtlib::script(t, atoms));
    }
}

/// Path conditions explored depth first: after every branch the path is refuted or kept
/// (`refute`), and every third branch a dereference `p == null` is checked for a witness
/// under the path (`check_with`). With `TX0_SYM_DUMP` set, witness checks answered
/// `Unknown` are written there.
fn solver() {
    let mut rng = Rng::new(3);
    let mut t = Terms::new();
    let mut s = Solver::new();
    let (mut prune_steps, mut witness_steps) = (Vec::new(), Vec::new());
    let (mut prune_answers, mut witness_answers) = ([0u64; 3], [0u64; 3]);
    let (mut prune_time, mut witness_time) = (Duration::ZERO, Duration::ZERO);
    let mut peak = 0;
    for _function in 0..2_000 {
        t.clear();
        s.clear();
        let branches = 10 + rng.below(50);
        let conditions: Vec<TermId> = (0..branches).map(|_| condition(&mut t, &mut rng)).collect();
        let derefs: Vec<TermId> = (0..6)
            .map(|k| {
                let p = t.var(Sort::Ref, 100 + k);
                let null = t.null();
                t.eq(p, null)
            })
            .collect();
        for (i, &c) in conditions.iter().enumerate() {
            if s.depth() > 0 && rng.chance(1, 4) {
                s.pop();
            }
            s.push(c);
            let start = cpu();
            let a = s.refute(&t, Budget::QUERY);
            prune_time += since(start);
            prune_steps.push(s.last_steps());
            tally(&mut prune_answers, &a);
            if a.is_unsat() {
                s.pop();
            }
            if i % 3 == 0 {
                let d = derefs[rng.index(derefs.len())];
                let start = cpu();
                let a = s.check_with(&t, d, Budget::QUERY);
                witness_time += since(start);
                witness_steps.push(s.last_steps());
                tally(&mut witness_answers, &a);
                if a == Check::Unknown {
                    let mut atoms = s.atoms().to_vec();
                    atoms.push(d);
                    dump(&t, &atoms, witness_steps.len());
                }
            }
        }
        peak = peak.max(s.reserved_bytes());
    }
    report("solver, path pruning (refute)", prune_steps, prune_answers, prune_time);
    report("solver, dereference witness (check_with)", witness_steps, witness_answers, witness_time);
    println!("solver: peak tables {} KiB", peak / 1024);
}

/// Every SMT-LIB file in `dir` as one query.
fn replay(dir: &str) {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("a readable directory")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "smt2"))
        .collect();
    paths.sort();
    let mut steps = Vec::new();
    let mut answers = [0u64; 3];
    let mut elapsed = Duration::ZERO;
    for p in paths {
        let text = std::fs::read_to_string(&p).expect("a readable file");
        let mut t = Terms::new();
        let atoms = match smtlib::parse(&text, &mut t) {
            Ok(atoms) => atoms,
            Err(e) => {
                eprintln!("{}: {e}", p.display());
                continue;
            }
        };
        let mut s = Solver::new();
        let start = cpu();
        for a in atoms {
            s.push(a);
        }
        let a = s.check(&t, Budget::QUERY);
        elapsed += since(start);
        steps.push(s.last_steps());
        tally(&mut answers, &a);
    }
    report("solver (recorded queries)", steps, answers, elapsed);
}
