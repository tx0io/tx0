//! Properties of the encoding, the canonical form and the component fingerprints.

mod support;

use tx0_summary::{
    AccessPath, Atom, Completeness, Component, Conj, DecodeError, HARD_BYTES, HeapEdit, IssueKind, K_SPECS,
    LATENT_LEVELS, Latent, MAX_HEAP_EDITS, MAX_LATENT, MAX_PRE_ATOMS, Nullness, Post, Root, Spec, Summary,
    TYPICAL_BYTES, TraceKey, ValFact, WriteVal,
};
use tx0_testkit::{Gen, check};

fn shuffle<T>(g: &mut Gen, v: &mut [T]) {
    for i in (1..v.len()).rev() {
        let j = g.index(i + 1);
        v.swap(i, j);
    }
}

/// The same summary with every list in another order.
fn permuted(g: &mut Gen, mut s: Summary) -> Summary {
    for spec in &mut s.specs {
        shuffle(g, &mut spec.pre.atoms);
        shuffle(g, &mut spec.latent);
        for l in &mut spec.latent {
            shuffle(g, &mut l.when.atoms);
        }
        for post in std::iter::once(&mut spec.post).chain(spec.exn.as_mut()) {
            shuffle(g, &mut post.ret);
            shuffle(g, &mut post.heap);
            shuffle(g, &mut post.res);
            shuffle(g, &mut post.locks.order);
            for v in &mut post.ret {
                shuffle(g, &mut v.types);
            }
        }
    }
    shuffle(g, &mut s.specs);
    shuffle(g, &mut s.effects.taint.transfers);
    shuffle(g, &mut s.effects.calls_param);
    shuffle(g, &mut s.effects.throws.types);
    shuffle(g, &mut s.effects.reads_globals.names);
    shuffle(g, &mut s.effects.writes_globals.names);
    s
}

#[test]
fn encoding_round_trips() {
    check("encoding_round_trips", 2000, |g| {
        let s = support::summary(g);
        let bytes = s.encode();
        assert_eq!(Summary::decode(&bytes).as_ref(), Ok(&s));
        let c = s.canonical();
        assert_eq!(Summary::decode(&c.encode()), Ok(c));
    });
}

#[test]
fn decoding_rejects_damaged_bytes() {
    check("decoding_rejects_damaged_bytes", 500, |g| {
        let s = support::summary(g).canonical();
        let bytes = s.encode();
        // Every proper prefix fails, and nothing panics on flipped bytes.
        let cut = g.index(bytes.len());
        assert!(Summary::decode(&bytes[..cut]).is_err());
        let mut flipped = bytes.clone();
        let at = g.index(flipped.len());
        flipped[at] ^= 1 << g.below(8);
        let _ = Summary::decode(&flipped);
        let mut longer = bytes;
        longer.push(0);
        assert_eq!(Summary::decode(&longer), Err(DecodeError::Trailing));
    });
    assert_eq!(Summary::decode(&[1]), Err(DecodeError::Version(1)));
    assert_eq!(Summary::decode(&[]), Err(DecodeError::Truncated));
}

#[test]
fn canonical_form_is_idempotent() {
    check("canonical_form_is_idempotent", 2000, |g| {
        let once = support::summary(g).canonical();
        let twice = once.clone().canonical();
        assert_eq!(once, twice);
    });
}

#[test]
fn canonical_form_does_not_depend_on_order() {
    check("canonical_form_does_not_depend_on_order", 2000, |g| {
        let s = support::summary(g);
        let p = permuted(g, s.clone());
        let (a, b) = (s.canonical(), p.canonical());
        assert_eq!(a.encode(), b.encode());
    });
}

#[test]
fn canonical_form_keeps_the_limits() {
    check("canonical_form_keeps_the_limits", 2000, |g| {
        let s = support::summary(g).canonical();
        assert!(s.specs.len() <= K_SPECS);
        assert!(s.encode().len() <= HARD_BYTES);
        if s.encode().len() > TYPICAL_BYTES {
            assert!(s.specs.len() <= 1, "merged until it fits or one spec is left");
        }
        for spec in &s.specs {
            assert!(spec.pre.atoms.len() <= MAX_PRE_ATOMS);
            assert!(spec.latent.len() <= MAX_LATENT);
            assert!(spec.latent.iter().all(|l| l.level <= LATENT_LEVELS));
            assert!(spec.pre.atoms.windows(2).all(|w| w[0] < w[1]), "sorted, without duplicates");
        }
    });
}

#[test]
fn fingerprints_ignore_traces() {
    check("fingerprints_ignore_traces", 1000, |g| {
        let s = support::summary(g).canonical();
        let mut t = s.clone();
        for spec in &mut t.specs {
            for l in &mut spec.latent {
                l.trace = TraceKey(l.trace.0 + 1 + g.below(1000));
            }
        }
        let t = t.canonical();
        assert_eq!(s.fingerprints(), t.fingerprints());
    });
}

#[test]
fn fingerprints_agree_with_canonical_equality() {
    check("fingerprints_agree_with_canonical_equality", 1000, |g| {
        let s = support::summary(g);
        let p = permuted(g, s.clone());
        assert_eq!(s.canonical().fingerprints(), p.canonical().fingerprints());
    });
}

fn param(i: u16) -> AccessPath {
    AccessPath::root(Root::Param(i))
}

fn ret_null(null: Nullness) -> Post {
    Post { ret: vec![ValFact { index: 0, null, ..ValFact::default() }], ..Post::default() }
}

#[test]
fn components_are_independent() {
    let base = Summary {
        specs: vec![Spec {
            pre: Conj { atoms: vec![Atom::Null(param(0))] },
            post: ret_null(Nullness::Null),
            ..Spec::default()
        }],
        ..Summary::default()
    }
    .canonical();
    let mut taint = base.clone();
    taint.effects.taint.any = true;
    let taint = taint.canonical();
    for c in Component::ALL {
        assert_eq!(base.fingerprint(c) == taint.fingerprint(c), c != Component::Taint, "{c:?}");
    }
    let mut calls = base.clone();
    calls.completeness.unknown_calls += 3;
    assert_eq!(base.fingerprints(), calls.canonical().fingerprints(), "unknown calls are not behaviour");
    let mut ranges = base.clone();
    ranges.specs[0].post.ret[0].range = Some((0, 9));
    let ranges = ranges.canonical();
    for c in Component::ALL {
        assert_eq!(base.fingerprint(c) == ranges.fingerprint(c), c != Component::Ranges, "{c:?}");
    }
    let mut null = base.clone();
    null.specs[0].post.ret[0].null = Nullness::NonNull;
    let null = null.canonical();
    for c in Component::ALL {
        assert_eq!(base.fingerprint(c) == null.fingerprint(c), c != Component::Nullness, "{c:?}");
    }
}

fn latent(kind: IssueKind, when: Vec<Atom>, trace: u64) -> Latent {
    Latent { kind, when: Conj { atoms: when }, level: 0, trace: TraceKey(trace) }
}

#[test]
fn too_many_specs_merge_deterministically() {
    // Ten specs, each for one value of param0's range; they merge to K_SPECS.
    let specs: Vec<Spec> = (0..10)
        .map(|i| Spec {
            pre: Conj { atoms: vec![Atom::NonNull(param(1)), Atom::Range { path: param(0), lo: i, hi: i }] },
            post: ret_null(if i % 2 == 0 { Nullness::Null } else { Nullness::NonNull }),
            exn: None,
            latent: vec![latent(IssueKind::NullDeref, vec![Atom::Null(param(2))], 7)],
        })
        .collect();
    let s = Summary { specs, ..Summary::default() }.canonical();
    assert_eq!(s.specs.len(), K_SPECS);
    assert!(s.completeness.has(Completeness::VIA_MERGE));
    // Merged specs keep the shared atom and join their results; their latent issues get
    // the lost range atom back into their condition.
    let merged = s.specs.iter().find(|spec| spec.pre.atoms.len() == 1).expect("a merged spec");
    assert_eq!(merged.pre.atoms, vec![Atom::NonNull(param(1))]);
    assert_eq!(merged.post.ret[0].null, Nullness::MaybeNull);
    assert!(merged.latent.iter().all(|l| l.when.atoms.iter().any(|a| matches!(a, Atom::Range { .. }))));
}

#[test]
fn many_heap_edits_collapse_to_the_roots() {
    let heap: Vec<HeapEdit> = (0..u16::try_from(MAX_HEAP_EDITS + 4).unwrap())
        .map(|i| HeapEdit::Write {
            dst: param(i % 2).with(tx0_summary::Field::Name(format!("f{i}").into())),
            src: WriteVal::Null,
        })
        .collect();
    let s = Summary {
        specs: vec![Spec { post: Post { heap, ..Post::default() }, ..Spec::default() }],
        ..Summary::default()
    }
    .canonical();
    let heap = &s.specs[0].post.heap;
    assert_eq!(heap.len(), 2);
    assert!(heap.iter().all(
        |h| matches!(h, HeapEdit::Write { dst, src: WriteVal::Unknown } if dst.star && dst.fields.is_empty())
    ));
    assert!(s.completeness.has(Completeness::VIA_COLLAPSE));
}

#[test]
fn dropped_precondition_atoms_move_into_latent_conditions() {
    let mut atoms: Vec<Atom> = (0..i64::try_from(MAX_PRE_ATOMS).unwrap())
        .map(|i| Atom::Range { path: param(0), lo: i, hi: i + 100 })
        .collect();
    let deep = param(1).with(tx0_summary::Field::Elem).with(tx0_summary::Field::Elem);
    atoms.push(Atom::NonNull(deep.clone()));
    let s = Summary {
        specs: vec![Spec {
            pre: Conj { atoms },
            latent: vec![latent(IssueKind::DivZero, vec![], 0)],
            ..Spec::default()
        }],
        ..Summary::default()
    }
    .canonical();
    let spec = &s.specs[0];
    assert_eq!(spec.pre.atoms.len(), MAX_PRE_ATOMS);
    assert!(!spec.pre.atoms.contains(&Atom::NonNull(deep.clone())), "the deepest atom goes first");
    assert_eq!(spec.latent[0].when.atoms, vec![Atom::NonNull(deep)]);
    assert!(s.completeness.has(Completeness::VIA_DROP));
}

#[test]
fn latent_issues_are_limited_by_level_and_priority() {
    let mut issues: Vec<Latent> = [
        IssueKind::Leak,
        IssueKind::Overflow,
        IssueKind::NullDeref,
        IssueKind::DivZero,
        IssueKind::OutOfBounds,
        IssueKind::DoubleFree,
    ]
    .into_iter()
    .map(|k| latent(k, vec![], 0))
    .collect();
    issues.push(Latent {
        level: LATENT_LEVELS + 1,
        ..latent(IssueKind::NullDeref, vec![Atom::Null(param(0))], 0)
    });
    let s =
        Summary { specs: vec![Spec { latent: issues, ..Spec::default() }], ..Summary::default() }.canonical();
    let kinds: Vec<_> = s.specs[0].latent.iter().map(|l| l.kind.clone()).collect();
    assert_eq!(
        kinds,
        [IssueKind::NullDeref, IssueKind::DoubleFree, IssueKind::DivZero, IssueKind::OutOfBounds]
    );
    assert!(s.completeness.has(Completeness::VIA_LATENT));
}

#[test]
fn oversized_summaries_become_unknown() {
    let long = |i: usize| -> tx0_summary::Name { format!("{i:0>200}").into() };
    let mut s = Summary::default();
    s.effects.calls_param = (0..32)
        .map(|i| tx0_summary::HigherOrder {
            target: param(0).with(tx0_summary::Field::Name(long(i))),
            selector: Some(long(i + 1000)),
            args: vec![],
        })
        .collect();
    s.effects.throws.types = (0..32).map(|i| long(i + 2000)).collect();
    s.effects.reads_globals.names = (0..32).map(|i| long(i + 3000)).collect();
    let c = s.canonical();
    assert!(c.completeness.has(Completeness::OPAQUE | Completeness::VIA_LIMIT));
    assert!(c.specs.is_empty());
    assert_eq!(c.clone().canonical(), c);
}

#[test]
fn trivial_atoms_are_dropped_and_equalities_ordered() {
    let s = Summary {
        specs: vec![Spec {
            pre: Conj {
                atoms: vec![
                    Atom::Eq(param(1), param(0)),
                    Atom::Eq(param(2), param(2)),
                    Atom::Range { path: param(0), lo: i64::MIN, hi: i64::MAX },
                    Atom::Congruent { path: param(0), rem: 5, modulus: 1 },
                    Atom::Bits { path: param(0), mask: 0, value: 3 },
                ],
            },
            ..Spec::default()
        }],
        ..Summary::default()
    }
    .canonical();
    assert_eq!(s.specs[0].pre.atoms, vec![Atom::Eq(param(0), param(1))]);
}
