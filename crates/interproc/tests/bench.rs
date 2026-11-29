//! Scheduler overhead and wave sizes on a real call graph, on request:
//!
//! ```text
//! TX0_INTERPROC_GRAPH=k8s.tsv cargo test --release -p tx0-interproc --test bench -- --ignored --nocapture
//! ```
//!
//! The graph file has one line per function: `key \t file \t sites`, sites separated by
//! `;`, the targets of a site by `|`, an empty site being unknown. The domain is a mock
//! whose cost is close to nothing, so times are the scheduler's own. Its output changes
//! with probability `p` on an edit, and a caller's output depends on a callee's output
//! with probability `p` per edge. `TX0_INTERPROC_P` lists the probabilities (default
//! `0.1,0.2,0.5`), `TX0_INTERPROC_EDITS` the number of edits (default 2000),
//! `TX0_INTERPROC_THREADS` the thread counts for the cold solve (default `1,8`).

#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_interproc::{
    Bodies, CallGraph, CallTargets, CalleeSummaries, Components, Domain, FuncNode, Store, Targets,
    solve_cold, update,
};
use tx0_ir::{Body, BodyKind, Builder, Callee, Constant, FuncKey, Inst, Span};
use tx0_summary::Component;
use tx0_testkit::Rng;

fn cpu() -> f64 {
    let stat = std::fs::read_to_string("/proc/thread-self/stat").unwrap_or_default();
    let fields: Vec<&str> = stat.rsplit(')').next().unwrap_or("").split_whitespace().collect();
    let tick = |i: usize| fields.get(i).and_then(|f| f.parse::<f64>().ok()).unwrap_or(0.0);
    (tick(11) + tick(12)) / 100.0
}

fn peak_rss_mb() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
        .unwrap_or(0.0)
        / 1024.0
}

fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[derive(Clone, PartialEq, Debug)]
struct Out(u64);

impl Components for Out {
    fn fingerprint(&self, c: Component) -> Fingerprint {
        static TEMPLATE: std::sync::OnceLock<StableHasher> = std::sync::OnceLock::new();
        let mut h = TEMPLATE.get_or_init(|| StableHasher::new("bench")).clone();
        if c == Component::Nullness {
            h.write(&self.0);
        }
        h.finish()
    }
}

struct Mock {
    /// Per mille.
    p: u64,
}

fn seed_of(body: &Body) -> u64 {
    body.insts
        .iter()
        .find_map(|i| match i {
            Inst::Const { value: Constant::Int(v), .. } => Some(v.cast_unsigned()),
            _ => None,
        })
        .unwrap_or(0)
}

impl Domain for Mock {
    type Out = Out;

    type Input = Body;
    fn analyze(&self, body: &Body, callees: &dyn CalleeSummaries<Out>) -> Out {
        let seed = seed_of(body);
        let mut out = mix(seed);
        let me = mix(seed ^ 0x55);
        for i in &body.insts {
            let Inst::Call(call) = i else { continue };
            if let Some(Targets::Known(keys)) = callees.targets(call.site) {
                for k in keys {
                    if let Some(v) = callees.summary(k, Component::Nullness)
                        && mix(v.0 ^ me) % 1000 < self.p
                    {
                        out ^= mix(v.0);
                    }
                }
            }
        }
        Out(out)
    }

    fn initial(&self, _: &FuncKey) -> Out {
        Out(0)
    }

    fn widen(&self, _: &FuncKey, previous: &Out, next: Out) -> Out {
        if *previous == next { next } else { Out(u64::MAX) }
    }

    fn top(&self, _: &FuncKey) -> Out {
        Out(u64::MAX)
    }
}

/// Bodies built on demand: the seed, then one static call per site.
struct Lazy {
    sites: HashMap<FuncKey, u32>,
    seeds: HashMap<FuncKey, (i64, i64)>,
}

impl Lazy {
    fn build(&self, func: &FuncKey) -> Option<Body> {
        let &n = self.sites.get(func)?;
        let (seed, stamp) = self.seeds.get(func).copied().unwrap_or((0, 0));
        let mut b = Builder::new(func.clone(), BodyKind::Function, Span::default());
        let entry = b.entry();
        b.constant(entry, Constant::Int(seed), Span::default());
        b.constant(entry, Constant::Int(stamp), Span::default());
        let sym = b.intern("callee");
        for _ in 0..n {
            b.call(entry, Callee::Static(sym), Vec::new(), 0, None, Span::default());
        }
        b.terminate_return(entry, &[], Span::default());
        b.finish().ok()
    }
}

impl Bodies for Lazy {
    fn with_body(&self, func: &FuncKey, f: &mut dyn FnMut(&Body)) -> bool {
        match self.build(func) {
            Some(b) => {
                f(&b);
                true
            }
            None => false,
        }
    }
}

fn key(text: &str) -> FuncKey {
    FuncKey { package: "".into(), path: text.into() }
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

fn env_list<T: std::str::FromStr>(name: &str, default: &str) -> Vec<T> {
    std::env::var(name)
        .unwrap_or_else(|_| default.into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

#[test]
#[ignore = "benchmark"]
#[allow(clippy::too_many_lines)]
fn scheduler_on_a_real_graph() {
    let Ok(path) = std::env::var("TX0_INTERPROC_GRAPH") else {
        println!("TX0_INTERPROC_GRAPH is not set");
        return;
    };
    let text = std::fs::read_to_string(&path).expect("graph file");
    let mut files: BTreeMap<String, Vec<(FuncKey, Vec<CallTargets>)>> = BTreeMap::new();
    let mut lazy = Lazy { sites: HashMap::new(), seeds: HashMap::new() };
    for line in text.lines() {
        let mut parts = line.split('\t');
        let (Some(k), Some(file), sites) = (parts.next(), parts.next(), parts.next().unwrap_or("")) else {
            continue;
        };
        let sites: Vec<CallTargets> = if sites.is_empty() {
            Vec::new()
        } else {
            sites
                .split(';')
                .enumerate()
                .map(|(i, s)| CallTargets {
                    site: i as u32,
                    targets: if s.is_empty() {
                        Targets::Unknown
                    } else {
                        Targets::known(s.split('|').map(key).collect())
                    },
                })
                .collect()
        };
        lazy.sites.insert(key(k), sites.len() as u32);
        files.entry(file.to_string()).or_default().push((key(k), sites));
    }
    let node = |lazy: &Lazy, k: &FuncKey, sites: &[CallTargets]| FuncNode {
        key: k.clone(),
        body: lazy.build(k).expect("a body").fingerprint(),
        sites: sites.to_vec(),
    };
    let t = cpu();
    let wall = Instant::now();
    let mut graph = CallGraph::new();
    for (file, funcs) in &files {
        graph.set_file(file, funcs.iter().map(|(k, s)| node(&lazy, k, s)).collect());
    }
    println!(
        "graph: {} functions, {} files, {} edges; built in {:.2} s CPU ({:.2} s wall, incl. body fingerprints)",
        graph.len(),
        files.len(),
        graph.reverse().edges(),
        cpu() - t,
        wall.elapsed().as_secs_f64()
    );
    // Body construction alone, to subtract from the solve.
    let t = cpu();
    for k in lazy.sites.keys() {
        std::hint::black_box(lazy.build(k));
    }
    let body_cost = cpu() - t;
    // The mock's own output fingerprints, which a real domain pays for its summaries.
    let t = cpu();
    for i in 0..graph.len() as u64 {
        for c in Component::ALL {
            std::hint::black_box(Out(i).fingerprint(c));
        }
    }
    let fp_cost = cpu() - t;
    let build = body_cost + fp_cost;
    println!(
        "mock body construction {:.0} ns, mock output fingerprints {:.0} ns per function",
        body_cost * 1e9 / graph.len() as f64,
        fp_cost * 1e9 / graph.len() as f64
    );

    for threads in env_list::<usize>("TX0_INTERPROC_THREADS", "1,8") {
        let mut store = Store::new();
        let t = cpu();
        let wall = Instant::now();
        let stats = solve_cold(&graph, &Mock { p: 200 }, &lazy, &mut store, threads);
        let (c, w) = (cpu() - t, wall.elapsed().as_secs_f64());
        println!(
            "cold, {threads} thread(s): {:.2} s wall, {:.2} s CPU of the calling thread; {} components, {} cyclic, largest {}, {} unconverged; analyses {}",
            w,
            c,
            stats.sccs,
            stats.cyclic,
            stats.largest,
            store.unconverged().len(),
            stats.analyses
        );
        if threads == 1 {
            println!(
                "  scheduler overhead per function (1 thread, mock bodies and fingerprints subtracted): {:.0} ns",
                (c - build) * 1e9 / graph.len() as f64
            );
        }
    }
    println!("peak RSS so far {:.0} MB", peak_rss_mb());

    let edits: usize = env_list::<usize>("TX0_INTERPROC_EDITS", "2000").first().copied().unwrap_or(2000);
    let all: Vec<(String, FuncKey)> =
        files.iter().flat_map(|(f, fs)| fs.iter().map(move |(k, _)| (f.clone(), k.clone()))).collect();
    for p in env_list::<f64>("TX0_INTERPROC_P", "0.1,0.2,0.5") {
        let domain = Mock { p: (p * 1000.0) as u64 };
        let mut store = Store::new();
        solve_cold(&graph, &domain, &lazy, &mut store, 8);
        let mut rng = Rng::new(42);
        let (mut beyond, mut secs, mut changed_out) = (Vec::new(), Vec::new(), 0usize);
        let mut set_secs = Vec::new();
        let mut unconverged = 0usize;
        for _ in 0..edits {
            let (file, k) = &all[rng.index(all.len())];
            let entry = lazy.seeds.entry(k.clone()).or_insert((0, 0));
            entry.1 += 1;
            if rng.chance((p * 1000.0) as u64, 1000) {
                entry.0 += 1;
            }
            let nodes: Vec<FuncNode> = files[file].iter().map(|(k, s)| node(&lazy, k, s)).collect();
            let t = Instant::now();
            let changed = graph.set_file(file, nodes);
            set_secs.push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            let wave = update(&graph, &domain, &lazy, &mut store, &changed, 1);
            secs.push(t.elapsed().as_secs_f64() * 1e3);
            beyond.push((wave.recomputed.len() - changed.len().min(wave.recomputed.len())) as f64);
            changed_out += usize::from(!wave.changed.is_empty());
            unconverged += wave.unconverged.len();
        }
        beyond.sort_by(f64::total_cmp);
        secs.sort_by(f64::total_cmp);
        set_secs.sort_by(f64::total_cmp);
        let empty = beyond.iter().filter(|&&b| b == 0.0).count();
        println!(
            "p = {p}: {edits} edits, {:.1} % changed an output, {:.1} % with an empty wave; bodies beyond the edit p50 {:.0} p90 {:.0} p99 {:.0} max {:.0}; update wall ms p50 {:.3} p90 {:.3} p99 {:.3} max {:.1}; set_file of the edited file wall ms p50 {:.3} p90 {:.3} p99 {:.3}; unconverged {unconverged}",
            changed_out as f64 * 100.0 / edits as f64,
            empty as f64 * 100.0 / edits as f64,
            pct(&beyond, 0.5),
            pct(&beyond, 0.9),
            pct(&beyond, 0.99),
            pct(&beyond, 1.0),
            pct(&secs, 0.5),
            pct(&secs, 0.9),
            pct(&secs, 0.99),
            pct(&secs, 1.0),
            pct(&set_secs, 0.5),
            pct(&set_secs, 0.9),
            pct(&set_secs, 0.99),
        );
    }
    println!("peak RSS {:.0} MB", peak_rss_mb());
}
