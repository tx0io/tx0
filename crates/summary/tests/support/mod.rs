//! Random summaries for property tests and benchmarks.
//!
//! Most generated summaries are small, as real ones are (one or two specs, a few atoms),
//! with a tail that exceeds every limit, so the limits are exercised too.

#![allow(dead_code, clippy::bool_to_int_with_if)]

use tx0_summary::{
    AccessPath, Atom, Completeness, Conj, Effects, ExnSet, Field, GlobalSet, HeapEdit, HigherOrder,
    IssueKind, Latent, LockEffect, Name, Nullness, Post, Purity, ResEdit, ResOp, Root, Spec, Summary,
    TaintFrom, TaintSummary, TaintTo, TraceKey, Transfer, ValFact, WriteVal,
};
use tx0_testkit::Gen;

const NAMES: &[&str] = &["next", "buf", "len", "data", "conn", "file", "user", "items", "head", "tail", "mu"];
const TYPES: &[&str] = &["java.lang.String", "java.util.List", "io.Reader", "*os.File", "Foo", "Bar"];
const LABELS: &[&str] = &["input", "env", "file", "network", "secret"];

fn name(g: &mut Gen, from: &[&str]) -> Name {
    (*g.pick(from)).into()
}

/// A size class: 0 small, 1 medium, 2 above the limits.
fn size(g: &mut Gen) -> u64 {
    if g.ratio(1, 50) {
        2
    } else if g.ratio(1, 6) {
        1
    } else {
        0
    }
}

pub(crate) fn path(g: &mut Gen) -> AccessPath {
    let root = match g.below(10) {
        0 => Root::Receiver,
        1 => Root::Return(g.int_in(0..=1)),
        2 => Root::Global(name(g, &["os.Args", "config", "DefaultClient"])),
        _ => Root::Param(g.int_in(0..=3)),
    };
    let fields = g.vec(0..=6, |g| match g.below(4) {
        0 => Field::Elem,
        1 => Field::Deref,
        _ => Field::Name(name(g, NAMES)),
    });
    let mut p = AccessPath::root(root);
    for f in fields {
        p = p.with(f);
    }
    p
}

fn bound(g: &mut Gen) -> i64 {
    match g.below(6) {
        0 => i64::MIN,
        1 => i64::MAX,
        _ => g.int_in(-100..=1000),
    }
}

pub(crate) fn atom(g: &mut Gen) -> Atom {
    match g.below(10) {
        0 => Atom::NonNull(path(g)),
        1 => {
            let (lo, hi) = (bound(g), bound(g));
            Atom::Range { path: path(g), lo: lo.min(hi), hi: lo.max(hi) }
        }
        2 => {
            let modulus = g.int_in(0..=16);
            Atom::Congruent { path: path(g), rem: g.int_in(0..=20), modulus }
        }
        3 => Atom::DiffLe { a: path(g), b: path(g), c: g.int_in(-4..=4) },
        4 => Atom::Bits { path: path(g), mask: g.int(), value: g.int() },
        5 => Atom::Len { path: path(g), lo: g.int_in(0..=4), hi: bound(g) },
        6 => Atom::State { path: path(g), state: name(g, &["New", "Init", "Done", "Closed"]) },
        7 => Atom::Eq(path(g), path(g)),
        8 => Atom::Tainted { path: path(g), labels: g.vec(0..=3, |g| name(g, LABELS)) },
        _ => Atom::Null(path(g)),
    }
}

fn conj(g: &mut Gen, big: bool) -> Conj {
    Conj { atoms: g.vec(0..=if big { 24 } else { 3 }, atom) }
}

fn nullness(g: &mut Gen) -> Nullness {
    *g.pick(&[Nullness::Unknown, Nullness::NonNull, Nullness::Null, Nullness::MaybeNull])
}

fn val(g: &mut Gen) -> ValFact {
    ValFact {
        index: g.int_in(0..=1),
        null: nullness(g),
        range: g.bool().then(|| {
            let (a, b) = (bound(g), bound(g));
            (a.min(b), a.max(b))
        }),
        congruence: g.ratio(1, 4).then(|| (g.int_in(0..=10), g.int_in(0..=8))),
        bits: g.ratio(1, 4).then(|| (g.int(), g.int())),
        equals: g.ratio(1, 4).then(|| path(g)),
        fresh: g.ratio(1, 4),
        types: {
            let n = if g.ratio(1, 30) { 40 } else { 2 };
            g.vec(0..=n, |g| name(g, TYPES))
        },
    }
}

fn post(g: &mut Gen, big: bool) -> Post {
    let n = if big { 24 } else { 3 };
    Post {
        ret: g.vec(0..=2, val),
        heap: g.vec(0..=n, |g| match g.below(4) {
            0 => HeapEdit::Free(path(g)),
            1 => HeapEdit::Escape(path(g)),
            2 => HeapEdit::Transfer(path(g)),
            _ => HeapEdit::Write {
                dst: path(g),
                src: match g.below(5) {
                    0 => WriteVal::Null,
                    1 => WriteVal::NonNull,
                    2 => WriteVal::Fresh,
                    3 => WriteVal::Path(path(g)),
                    _ => WriteVal::Unknown,
                },
            },
        }),
        res: g.vec(0..=n, |g| ResEdit {
            path: path(g),
            kind: name(g, &["file", "socket", "lock", "javax.crypto.Cipher"]),
            op: match g.below(5) {
                0 => ResOp::Acquire,
                1 => ResOp::Release,
                2 => ResOp::TakeOwnership,
                3 => ResOp::ToState(name(g, &["Init", "Done"])),
                _ => ResOp::Unknown,
            },
        }),
        locks: LockEffect {
            acquired: g.vec(0..=1, path),
            released: g.vec(0..=1, path),
            order: g.vec(0..=if big { 40 } else { 1 }, |g| (path(g), path(g))),
        },
    }
}

fn issue(g: &mut Gen) -> IssueKind {
    match g.below(10) {
        0 => IssueKind::UseAfterFree,
        1 => IssueKind::DoubleFree,
        2 => IssueKind::DivZero,
        3 => IssueKind::OutOfBounds,
        4 => IssueKind::Overflow,
        5 => IssueKind::Leak,
        6 => IssueKind::TypestateViolation,
        7 => IssueKind::TaintedSink(name(g, &["sql", "command", "path"])),
        8 => IssueKind::Other(name(g, &["custom"])),
        _ => IssueKind::NullDeref,
    }
}

fn latent(g: &mut Gen, big: bool) -> Latent {
    Latent { kind: issue(g), when: conj(g, big), level: g.int_in(0..=4), trace: TraceKey(g.int_in(0..=3)) }
}

pub(crate) fn spec(g: &mut Gen, big: bool) -> Spec {
    Spec {
        pre: conj(g, big),
        post: post(g, big),
        exn: g.ratio(1, 4).then(|| post(g, false)),
        latent: g.vec(0..=if big { 8 } else { 2 }, |g| latent(g, big)),
    }
}

fn effects(g: &mut Gen, big: bool) -> Effects {
    let n = if big { 40 } else { 2 };
    Effects {
        taint: TaintSummary {
            transfers: g.vec(0..=n, |g| Transfer {
                from: if g.bool() { TaintFrom::Path(path(g)) } else { TaintFrom::Source(name(g, LABELS)) },
                to: if g.bool() {
                    TaintTo::Path(path(g))
                } else {
                    TaintTo::Sink(name(g, &["sql", "command"]))
                },
                kill: g.vec(0..=2, |g| name(g, LABELS)),
            }),
            any: g.ratio(1, 20),
        },
        calls_param: g.vec(0..=if big { 40 } else { 1 }, |g| HigherOrder {
            target: path(g),
            selector: g.bool().then(|| name(g, &["run", "apply", "close"])),
            args: g.vec(0..=2, |g| g.bool().then(|| path(g))),
        }),
        throws: ExnSet { types: g.vec(0..=n, |g| name(g, TYPES)), any: g.ratio(1, 10) },
        reads_globals: GlobalSet { names: g.vec(0..=n, |g| name(g, NAMES)), all: g.ratio(1, 20) },
        writes_globals: GlobalSet { names: g.vec(0..=n, |g| name(g, NAMES)), all: g.ratio(1, 20) },
        purity: *g.pick(&[Purity::Unknown, Purity::Pure, Purity::ReadOnly, Purity::Writes]),
    }
}

/// A random summary, not canonical.
pub(crate) fn summary(g: &mut Gen) -> Summary {
    let class = size(g);
    let big = class == 2;
    let specs = match class {
        0 => g.vec(0..=2, |g| spec(g, false)),
        1 => g.vec(1..=6, |g| spec(g, false)),
        _ => g.vec(4..=20, |g| spec(g, true)),
    };
    Summary {
        specs,
        effects: effects(g, big),
        completeness: Completeness { unknown_calls: g.int_in(0..=20), flags: g.int_in(0..=3) },
    }
}
