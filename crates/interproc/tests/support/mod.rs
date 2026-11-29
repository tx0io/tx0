//! Random programs, their bodies and mock domains for the scheduler tests.

#![allow(dead_code)]

use std::collections::HashMap;

use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_interproc::{Bodies, CallGraph, CallTargets, CalleeSummaries, Components, Domain, FuncNode, Targets};
use tx0_ir::{Body, BodyKind, Builder, Callee, Constant, FuncKey, Inst, Span, Terminator};
use tx0_summary::Component;
use tx0_testkit::Rng;

pub(crate) fn key(i: usize) -> FuncKey {
    FuncKey { package: "p".into(), path: format!("f{i:04}").into() }
}

/// A function that is called but never defined, like a library function.
pub(crate) fn external(i: usize) -> FuncKey {
    FuncKey { package: "ext".into(), path: format!("g{i}").into() }
}

/// A function of a random program.
#[derive(Clone, Debug)]
pub(crate) struct Func {
    pub(crate) file: usize,
    /// What the mock domains compute from; an edit of it usually changes the output.
    pub(crate) seed: i64,
    /// Changes the body but no output.
    pub(crate) stamp: i64,
    /// Per call site: its targets, or `None` for unknown.
    pub(crate) sites: Vec<Option<Vec<FuncKey>>>,
}

/// A program: functions by index, some slots empty.
#[derive(Clone, Debug, Default)]
pub(crate) struct Program {
    pub(crate) funcs: Vec<Option<Func>>,
    pub(crate) files: usize,
}

impl Program {
    pub(crate) fn random(rng: &mut Rng, funcs: usize, files: usize) -> Self {
        let mut p = Self { funcs: Vec::new(), files };
        for _ in 0..funcs {
            let f = p.random_func(rng, funcs);
            p.funcs.push(Some(f));
        }
        p
    }

    fn random_target(rng: &mut Rng, n: usize) -> FuncKey {
        if rng.chance(1, 12) { external(rng.index(4)) } else { key(rng.index(n.max(1))) }
    }

    pub(crate) fn random_sites(rng: &mut Rng, n: usize) -> Vec<Option<Vec<FuncKey>>> {
        let count = rng.index(4);
        (0..count)
            .map(|_| {
                if rng.chance(1, 10) {
                    None
                } else {
                    let k = 1 + rng.index(2);
                    Some((0..k).map(|_| Self::random_target(rng, n)).collect())
                }
            })
            .collect()
    }

    pub(crate) fn random_func(&self, rng: &mut Rng, n: usize) -> Func {
        Func {
            file: rng.index(self.files),
            seed: rng.below(16).cast_signed(),
            stamp: 0,
            sites: Self::random_sites(rng, n),
        }
    }

    pub(crate) fn node(&self, i: usize) -> Option<FuncNode> {
        let f = self.funcs[i].as_ref()?;
        Some(FuncNode {
            key: key(i),
            body: body(i, f).fingerprint(),
            sites: f
                .sites
                .iter()
                .enumerate()
                .map(|(s, t)| CallTargets {
                    site: u32::try_from(s).unwrap(),
                    targets: t.clone().map_or(Targets::Unknown, Targets::known),
                })
                .collect(),
        })
    }

    pub(crate) fn file_nodes(&self, file: usize) -> Vec<FuncNode> {
        (0..self.funcs.len())
            .filter(|&i| self.funcs[i].as_ref().is_some_and(|f| f.file == file))
            .filter_map(|i| self.node(i))
            .collect()
    }

    pub(crate) fn file_name(file: usize) -> String {
        format!("file{file}.go")
    }

    pub(crate) fn graph(&self) -> CallGraph {
        let mut g = CallGraph::new();
        for file in 0..self.files {
            g.set_file(&Self::file_name(file), self.file_nodes(file));
        }
        g
    }

    pub(crate) fn bodies(&self) -> MapBodies {
        MapBodies(
            self.funcs
                .iter()
                .enumerate()
                .filter_map(|(i, f)| f.as_ref().map(|f| (key(i), body(i, f))))
                .collect(),
        )
    }
}

/// The body of a function: two constants, one static call per site, a return.
pub(crate) fn body(i: usize, f: &Func) -> Body {
    let mut b = Builder::new(key(i), BodyKind::Function, Span::default());
    let entry = b.entry();
    b.constant(entry, Constant::Int(f.seed), Span::default());
    b.constant(entry, Constant::Int(f.stamp), Span::default());
    for s in 0..f.sites.len() {
        let sym = b.intern(&format!("site{s}"));
        b.call(entry, Callee::Static(sym), Vec::new(), 0, None, Span::default());
    }
    b.terminate_return(entry, &[], Span::default());
    b.finish().expect("a valid body")
}

/// Bodies from a map.
#[derive(Debug, Default)]
pub(crate) struct MapBodies(pub HashMap<FuncKey, Body>);

impl Bodies for MapBodies {
    fn with_body(&self, func: &FuncKey, f: &mut dyn FnMut(&Body)) -> bool {
        match self.0.get(func) {
            Some(b) => {
                f(b);
                true
            }
            None => false,
        }
    }
}

/// The first constant of a body, the seed.
pub(crate) fn seed(body: &Body) -> i64 {
    body.insts
        .iter()
        .find_map(|i| match i {
            Inst::Const { value: Constant::Int(v), .. } => Some(*v),
            _ => None,
        })
        .unwrap_or(0)
}

/// The call sites of a body, in order.
pub(crate) fn sites(body: &Body) -> Vec<u32> {
    let mut out: Vec<u32> = body
        .insts
        .iter()
        .filter_map(|i| match i {
            Inst::Call(c) => Some(c.site),
            _ => None,
        })
        .collect();
    out.extend(body.blocks.iter().filter_map(|b| match &b.term {
        Terminator::Call { call, .. } => Some(call.site),
        _ => None,
    }));
    out.sort_unstable();
    out
}

/// Output of the lattice domain: three components with different laws.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Lat {
    /// Bounded join, 0 to 3.
    pub(crate) null: u8,
    /// Grows through cycles; needs widening.
    pub(crate) depth: u32,
    /// Not monotone at all; needs widening to settle.
    pub(crate) mixed: u64,
}

fn fp(domain: &str, v: u64) -> Fingerprint {
    let mut h = StableHasher::new(domain);
    h.write(&v);
    h.finish()
}

impl Components for Lat {
    fn fingerprint(&self, c: Component) -> Fingerprint {
        match c {
            Component::Nullness => fp("null", u64::from(self.null)),
            Component::Ranges => fp("depth", u64::from(self.depth)),
            Component::Effects => fp("mixed", self.mixed),
            _ => fp("none", 0),
        }
    }
}

/// A domain whose reads depend on the seed, so dependencies differ per function.
#[derive(Debug, Default)]
pub(crate) struct LatDomain;

fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl Domain for LatDomain {
    type Out = Lat;

    type Input = Body;
    fn analyze(&self, body: &Body, callees: &dyn CalleeSummaries<Lat>) -> Lat {
        let s = seed(body).cast_unsigned();
        let mut out = Lat { null: (s & 3) as u8, depth: 0, mixed: mix(s) };
        for site in sites(body) {
            match callees.targets(site) {
                Some(Targets::Known(keys)) => {
                    for k in keys {
                        if let Some(n) = callees.summary(k, Component::Nullness) {
                            out.null = out.null.max(n.null);
                        } else {
                            out.null = out.null.max(1);
                        }
                        if s & 4 != 0
                            && let Some(d) = callees.summary(k, Component::Ranges)
                        {
                            out.depth = out.depth.max(d.depth.saturating_add(1));
                        }
                        if s & 8 != 0
                            && let Some(m) = callees.summary(k, Component::Effects)
                        {
                            out.mixed ^= mix(m.mixed);
                        }
                    }
                }
                Some(Targets::Unknown) | None => out.null = out.null.max(2),
            }
        }
        out
    }

    fn initial(&self, _: &FuncKey) -> Lat {
        Lat::default()
    }

    fn widen(&self, _: &FuncKey, previous: &Lat, next: Lat) -> Lat {
        Lat {
            null: next.null.max(previous.null),
            depth: if next.depth > previous.depth { u32::MAX } else { next.depth },
            mixed: if next.mixed == previous.mixed { next.mixed } else { u64::MAX },
        }
    }

    fn top(&self, _: &FuncKey) -> Lat {
        Lat { null: 3, depth: u32::MAX, mixed: u64::MAX }
    }
}
