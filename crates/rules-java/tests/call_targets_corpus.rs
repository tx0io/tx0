//! Share of resolved call sites and fan-in on a real tree, for measurements by hand:
//! `TX0_CALLS_TREE=<dir> [TX0_CALLS_NO_TESTS=1] cargo test --release -p tx0-java-rules --test call_targets_corpus -- --ignored --nocapture`.

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    reason = "a measurement printed by hand: percentages of counts"
)]

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tx0_ir::{Callee, FuncKey, Inst, Terminator};
use tx0_java_rules::calls::{JavaFile, JavaView, func_key, targets};
use tx0_java_rules::lower::Lowered;
use tx0_project::calls::Targets;
use tx0_project::rule::with_context;
use tx0_project::{Family, Project, ProjectFile};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if name == ".git" || name == "build" || name == "node_modules" {
                continue;
            }
            walk(&p, out);
        } else if p.extension().is_some_and(|e| e == "java") {
            if std::env::var_os("TX0_CALLS_NO_TESTS").is_some() && p.to_string_lossy().contains("/src/test/")
            {
                continue;
            }
            out.push(p);
        }
    }
}

fn parallel<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let queue = Mutex::new(items.into_iter().enumerate().collect::<Vec<_>>());
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let Some((i, item)) = queue.lock().unwrap().pop() else { break };
                    let r = f(item);
                    out.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap();
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

fn pct(sorted: &[usize], p: f64) -> usize {
    if sorted.is_empty() {
        return 0;
    }
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i]
}

#[derive(Default)]
struct Counts {
    sites: usize,
    known: usize,
    by_kind: HashMap<&'static str, (usize, usize)>,
    edges: Vec<(FuncKey, FuncKey)>,
    bodies: Vec<FuncKey>,
}

#[test]
#[ignore = "measures a tree named by TX0_CALLS_TREE"]
fn corpus() {
    let Ok(root) = std::env::var("TX0_CALLS_TREE") else { return };
    let root = PathBuf::from(root);
    let mut paths = Vec::new();
    walk(&root, &mut paths);
    paths.sort();
    let pack = tx0_java_rules::pack();
    let rel = |p: &Path| p.strip_prefix(&root).unwrap().to_string_lossy().into_owned();
    let summaries: Vec<Option<ProjectFile>> = parallel(paths.clone(), |p| {
        let text = std::fs::read_to_string(&p).ok()?;
        let path = rel(&p);
        let summary = tx0_rule::summarize(&pack, &path, &text, true)?;
        Some(ProjectFile { path: path.into(), summary: Arc::new(summary) })
    });
    let files: Vec<ProjectFile> = summaries.into_iter().flatten().collect();
    let in_project: HashSet<String> = files.iter().map(|f| f.path.to_string()).collect();
    eprintln!("files {} (summaries {})", paths.len(), files.len());
    let project = Project::new(Family::Java, files);
    let results: Vec<Counts> = parallel(paths, |p| {
        let mut c = Counts::default();
        let path = rel(&p);
        if !in_project.contains(&path) {
            return c;
        }
        let Ok(text) = std::fs::read_to_string(&p) else { return c };
        let tree = tx0_java::parse(text.as_bytes());
        let file = JavaFile::new(&tree);
        let index = project.file_of(&path).unwrap();
        for lb in Lowered::new(&tree).bodies {
            let body = &lb.body;
            let key = func_key(body);
            c.bodies.push(key.clone());
            let (sites, _) =
                with_context(&project, index, |cx| targets(body, &mut JavaView { cx, file: &file }));
            let mut kinds = HashMap::new();
            for id in body.block_ids() {
                let mut visit = |call: &tx0_ir::Call<tx0_ir::Pooled>| {
                    let k = match call.callee {
                        Callee::Static(sym) => {
                            let t = body.symbol(sym);
                            if t.ends_with(".<init>") {
                                "static new"
                            } else if t.starts_with("super.") {
                                "static super"
                            } else if t.contains('.') {
                                "static qualified"
                            } else {
                                "static unqualified"
                            }
                        }
                        Callee::Virtual { .. } => "method",
                        Callee::Value(_) => "value",
                        Callee::Unknown(_) => "unknown",
                    };
                    kinds.insert(call.site, k);
                };
                for inst in body.insts_of(id) {
                    if let Inst::Call(call) = inst {
                        visit(call);
                    }
                }
                if let Terminator::Call { call, .. } = &body.block(id).term {
                    visit(call);
                }
            }
            for s in sites {
                let kind = kinds.get(&s.site).copied().unwrap_or("unknown");
                let e = c.by_kind.entry(kind).or_default();
                c.sites += 1;
                e.0 += 1;
                if let Targets::Known(keys) = &s.targets {
                    c.known += 1;
                    e.1 += 1;
                    for t in keys {
                        c.edges.push((key.clone(), t.clone()));
                    }
                }
            }
        }
        c
    });
    let mut total = Counts::default();
    for r in results {
        total.sites += r.sites;
        total.known += r.known;
        for (k, (a, b)) in r.by_kind {
            let e = total.by_kind.entry(k).or_default();
            e.0 += a;
            e.1 += b;
        }
        total.edges.extend(r.edges);
        total.bodies.extend(r.bodies);
    }
    let bodies: HashSet<&FuncKey> = total.bodies.iter().collect();
    let mut fan_in: HashMap<&FuncKey, usize> = total.bodies.iter().map(|b| (b, 0)).collect();
    let mut project_edges = 0;
    let mut seen = HashSet::new();
    for (from, to) in &total.edges {
        if bodies.contains(to) && seen.insert((from, to)) {
            project_edges += 1;
            *fan_in.get_mut(to).unwrap() += 1;
        }
    }
    let mut fi: Vec<usize> = fan_in.values().copied().collect();
    fi.sort_unstable();
    eprintln!("bodies {}", total.bodies.len());
    eprintln!(
        "sites {} known {} ({:.1} %)",
        total.sites,
        total.known,
        100.0 * total.known as f64 / total.sites.max(1) as f64
    );
    let mut kinds: Vec<_> = total.by_kind.iter().collect();
    kinds.sort();
    for (k, (a, b)) in kinds {
        eprintln!("  {k}: {a} sites, {b} known ({:.1} %)", 100.0 * *b as f64 / (*a).max(1) as f64);
    }
    eprintln!("edges to project bodies {project_edges}");
    eprintln!(
        "fan-in p50 {} p90 {} p99 {} p99.9 {} max {}",
        pct(&fi, 0.5),
        pct(&fi, 0.9),
        pct(&fi, 0.99),
        pct(&fi, 0.999),
        fi.last().copied().unwrap_or(0)
    );
}
