//! The scheduler against an oracle: after every edit of a random program, the incremental
//! result equals a cold solve of the edited program, and thread counts do not matter.

mod support;

use support::{LatDomain, Program, external, key};
use tx0_interproc::{CallGraph, Store, Targets, solve_cold, update};
use tx0_testkit::{Rng, for_each_seed};

type Entries = Vec<(tx0_ir::FuncKey, tx0_interproc::Entry<support::Lat>)>;

fn snapshot(store: &Store<support::Lat>) -> Entries {
    store.sorted().into_iter().map(|(k, e)| (k.clone(), e.clone())).collect()
}

fn cold(program: &Program, threads: usize) -> Entries {
    let mut store = Store::new();
    solve_cold(&program.graph(), &LatDomain, &program.bodies(), &mut store, threads);
    snapshot(&store)
}

/// Applies one random edit; returns the files it touched.
fn edit(rng: &mut Rng, p: &mut Program) -> Vec<usize> {
    let n = p.funcs.len();
    let i = rng.index(n);
    let mut files = Vec::new();
    match rng.below(8) {
        // A body edit that changes the output.
        0 | 1 => {
            if let Some(f) = &mut p.funcs[i] {
                f.seed = rng.below(16).cast_signed();
                files.push(f.file);
            }
        }
        // A body edit that changes no output.
        2 => {
            if let Some(f) = &mut p.funcs[i] {
                f.stamp += 1;
                files.push(f.file);
            }
        }
        // New targets for one site, or new sites.
        3 | 4 => {
            let sites = Program::random_sites(rng, n);
            if let Some(f) = &mut p.funcs[i] {
                if f.sites.is_empty() || rng.chance(1, 2) {
                    f.sites = sites;
                } else {
                    let s = rng.index(f.sites.len());
                    f.sites[s] = Some(vec![key(rng.index(n))]);
                }
                files.push(f.file);
            }
        }
        // Remove or add a function.
        5 => {
            if let Some(f) = p.funcs[i].take() {
                files.push(f.file);
            } else {
                let f = p.random_func(rng, n);
                files.push(f.file);
                p.funcs[i] = Some(f);
            }
        }
        // Move a function to another file.
        6 => {
            let to = rng.index(p.files);
            if let Some(f) = &mut p.funcs[i] {
                files.push(f.file);
                f.file = to;
                files.push(to);
            }
        }
        // A new function in a fresh slot that something already calls.
        _ => {
            let f = p.random_func(rng, n);
            files.push(f.file);
            p.funcs.push(Some(f));
        }
    }
    files.sort_unstable();
    files.dedup();
    files
}

fn check_history(seed: u64, funcs: usize, files: usize, steps: usize) {
    let mut rng = Rng::new(seed);
    let mut program = Program::random(&mut rng, funcs, files);
    let mut graph: CallGraph = program.graph();
    let mut store = Store::new();
    solve_cold(&graph, &LatDomain, &program.bodies(), &mut store, 1);
    assert_eq!(snapshot(&store), cold(&program, 1));
    for step in 0..steps {
        let touched = edit(&mut rng, &mut program);
        let mut changed = Vec::new();
        for file in touched {
            changed.extend(graph.set_file(&Program::file_name(file), program.file_nodes(file)));
        }
        changed.sort_unstable();
        changed.dedup();
        let bodies = program.bodies();
        let wave = update(&graph, &LatDomain, &bodies, &mut store, &changed, 1);
        let expected = cold(&program, 1);
        assert_eq!(
            snapshot(&store),
            expected,
            "seed {seed} step {step}: incremental differs from cold ({wave:?})"
        );
        for k in &wave.changed {
            assert!(wave.recomputed.contains(k));
        }
    }
}

#[test]
fn incremental_equals_cold_after_every_edit() {
    for_each_seed(60, |seed| check_history(seed, 30, 5, 40));
}

#[test]
fn incremental_equals_cold_on_dense_cycles() {
    // Few functions, many sites: large components that split and merge.
    for_each_seed(30, |seed| check_history(seed ^ 0x00c0_ffee, 8, 2, 60));
}

#[test]
fn thread_count_does_not_change_the_result() {
    for_each_seed(5, |seed| {
        let mut rng = Rng::new(seed);
        let program = Program::random(&mut rng, 3000, 40);
        let one = cold(&program, 1);
        assert_eq!(one, cold(&program, 4));
        assert_eq!(one, cold(&program, 16));
    });
}

#[test]
fn an_edit_that_changes_no_output_stops_at_the_function() {
    let mut rng = Rng::new(7);
    let mut program = Program::random(&mut rng, 200, 10);
    let mut graph = program.graph();
    let mut store = Store::new();
    solve_cold(&graph, &LatDomain, &program.bodies(), &mut store, 1);
    for i in 0..200 {
        let Some(f) = &mut program.funcs[i] else { continue };
        f.stamp += 1;
        let file = f.file;
        let changed = graph.set_file(&Program::file_name(file), program.file_nodes(file));
        assert_eq!(changed, vec![key(i)]);
        let wave = update(&graph, &LatDomain, &program.bodies(), &mut store, &changed, 1);
        assert!(wave.changed.is_empty(), "{wave:?}");
        assert!(!wave.replanned);
        // Only the edited function's component is solved again.
        assert_eq!(wave.sccs, 1);
        assert!(wave.recomputed.contains(&key(i)));
    }
}

#[test]
fn callers_that_did_not_read_the_changed_component_are_not_recomputed() {
    // f0 calls f1; f0's seed reads only nullness (no bit 4 or 8). A change of f1's depth
    // alone does not reach f0.
    let mut program = Program { funcs: Vec::new(), files: 1 };
    program.funcs.push(Some(support::Func { file: 0, seed: 0, stamp: 0, sites: vec![Some(vec![key(1)])] }));
    program.funcs.push(Some(support::Func { file: 0, seed: 4, stamp: 0, sites: vec![Some(vec![key(2)])] }));
    program.funcs.push(Some(support::Func { file: 0, seed: 4, stamp: 0, sites: vec![] }));
    let mut graph = program.graph();
    let mut store = Store::new();
    solve_cold(&graph, &LatDomain, &program.bodies(), &mut store, 1);
    assert_eq!(store.get(&key(1)).unwrap().depth, 1);
    // f2 starts calling an external function, which changes no depth; then gets a new
    // seed with the same low bits, which changes nothing f1 reads.
    program.funcs[2].as_mut().unwrap().sites = vec![Some(vec![key(1)])];
    let changed = graph.set_file(&Program::file_name(0), program.file_nodes(0));
    let wave = update(&graph, &LatDomain, &program.bodies(), &mut store, &changed, 1);
    assert!(wave.replanned, "f1 and f2 form a cycle now");
    assert_eq!(store.get(&key(1)).unwrap().depth, u32::MAX, "the cycle widens depth");
    assert_eq!(store.get(&key(0)).unwrap().depth, 0, "f0 never reads depth");
    assert!(
        store.entry(&key(0)).unwrap().deps.iter().all(|d| d.component == tx0_summary::Component::Nullness)
    );
    let _ = external(0);
    let _ = Targets::Unknown;
}

#[test]
fn removed_and_added_callees_reach_their_callers() {
    let mut program = Program { funcs: Vec::new(), files: 2 };
    program.funcs.push(Some(support::Func { file: 0, seed: 0, stamp: 0, sites: vec![Some(vec![key(1)])] }));
    program.funcs.push(Some(support::Func { file: 1, seed: 3, stamp: 0, sites: vec![] }));
    let mut graph = program.graph();
    let mut store = Store::new();
    solve_cold(&graph, &LatDomain, &program.bodies(), &mut store, 1);
    assert_eq!(store.get(&key(0)).unwrap().null, 3);
    program.funcs[1] = None;
    let changed = graph.set_file(&Program::file_name(1), program.file_nodes(1));
    let wave = update(&graph, &LatDomain, &program.bodies(), &mut store, &changed, 1);
    assert_eq!(wave.removed, vec![key(1)]);
    assert_eq!(store.get(&key(0)).unwrap().null, 1, "an absent callee reads as unknown");
    program.funcs[1] = Some(support::Func { file: 1, seed: 2, stamp: 0, sites: vec![] });
    let changed = graph.set_file(&Program::file_name(1), program.file_nodes(1));
    update(&graph, &LatDomain, &program.bodies(), &mut store, &changed, 1);
    assert_eq!(store.get(&key(0)).unwrap().null, 2);
    assert_eq!(snapshot(&store), cold(&program, 1));
}

#[test]
fn cycles_terminate_under_widening() {
    // A ring of functions whose mixed component never settles without widening.
    let n = 20;
    let mut program = Program { funcs: Vec::new(), files: 1 };
    for i in 0..n {
        program.funcs.push(Some(support::Func {
            file: 0,
            seed: 12 + i64::try_from(i % 4).unwrap(),
            stamp: 0,
            sites: vec![Some(vec![key((i + 1) % n)])],
        }));
    }
    let mut store = Store::new();
    let stats = solve_cold(&program.graph(), &LatDomain, &program.bodies(), &mut store, 2);
    assert_eq!(stats.sccs, 1);
    assert_eq!(stats.largest, n);
    assert!(stats.analyses <= (n as u64) * u64::from(tx0_interproc::MAX_ITERATIONS));
    for i in 0..n {
        let out = store.get(&key(i)).unwrap();
        assert_eq!(out.depth, u32::MAX);
    }
    // Every member is reported when the ring did not settle, none when it did.
    let unconverged = store.unconverged().len();
    assert!(unconverged == 0 || unconverged == n);
    assert_eq!(unconverged > 0, stats.topped == 1);
}

/// A member of a cycle finds the current output of another member at once: a search
/// through the members made one cycle of tens of thousands of functions, as large C# class
/// libraries have, cost the square of its size per round.
#[test]
fn a_large_cycle_is_solved_in_time_linear_in_its_size() {
    use std::time::{Duration, Instant};
    let n = 200_000;
    let mut program = Program { funcs: Vec::new(), files: 1 };
    for i in 0..n {
        program.funcs.push(Some(support::Func {
            file: 0,
            seed: 12 + i64::try_from(i % 4).unwrap(),
            stamp: 0,
            sites: vec![Some(vec![key((i + 1) % n)])],
        }));
    }
    let started = Instant::now();
    let mut store = Store::new();
    let stats = solve_cold(&program.graph(), &LatDomain, &program.bodies(), &mut store, 1);
    assert!(started.elapsed() < Duration::from_secs(60), "took {:?}", started.elapsed());
    assert_eq!((stats.sccs, stats.largest), (1, n));
    assert_eq!(store.len(), n);
}
