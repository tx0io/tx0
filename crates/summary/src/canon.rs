//! Canonical form and limits.
//!
//! [`canonical`] first tidies (normalises leaves, sorts and deduplicates every list), then
//! applies the limits of the crate in a fixed order, each of which leaves a tidy summary:
//!
//! 1. per post: lists of types, heap edits, resource edits and locks;
//! 2. per spec: latent issues by level, condition size and count; precondition atoms,
//!    deepest access paths dropped first and moved into the conditions of the spec's latent
//!    issues, so that dropping never reports an issue in more contexts;
//! 3. specs above [`K_SPECS`], merged pairwise, most shared precondition atoms first;
//! 4. effects lists;
//! 5. the encoded size: specs merged until it fits [`TYPICAL_BYTES`] or one is left, and
//!    the whole summary replaced by [`Summary::unknown`] above [`HARD_BYTES`].
//!
//! Every choice depends only on the tidy value, never on input order, so the result is
//! independent of the order facts were added in, and applying it twice changes nothing.

use crate::{
    AccessPath, Atom, Completeness, Conj, Effects, HARD_BYTES, HeapEdit, IssueKind, K_SPECS, LATENT_LEVELS,
    Latent, LockEffect, MAX_HEAP_EDITS, MAX_LATENT, MAX_LIST, MAX_PATH_DEPTH, MAX_PRE_ATOMS, MAX_RES_EDITS,
    MAX_WHEN_ATOMS, Nullness, Post, ResEdit, ResOp, Root, Spec, Summary, TYPICAL_BYTES, ValFact, WriteVal,
};

pub(crate) fn canonical(mut s: Summary) -> Summary {
    let mut flags = s.completeness.flags;
    tidy(&mut s);
    for spec in &mut s.specs {
        limit_spec(spec, &mut flags);
    }
    sort_specs(&mut s.specs);
    while s.specs.len() > K_SPECS {
        merge_most_similar(&mut s.specs, &mut flags);
    }
    limit_effects(&mut s.effects, &mut flags);
    s.completeness.flags = flags;
    let mut size = behaviour_size(&s);
    if size > TYPICAL_BYTES && s.specs.len() > 1 {
        s.completeness.flags |= Completeness::VIA_MERGE;
        while size > TYPICAL_BYTES && s.specs.len() > 1 {
            let mut f = s.completeness.flags;
            merge_most_similar(&mut s.specs, &mut f);
            s.completeness.flags = f;
            size = behaviour_size(&s);
        }
    }
    if size > HARD_BYTES {
        let mut unknown = Summary::unknown();
        unknown.completeness.unknown_calls = s.completeness.unknown_calls;
        unknown.completeness.flags |= s.completeness.flags | Completeness::VIA_LIMIT;
        return unknown;
    }
    s
}

/// The encoded size as if every trace key were 0, so that traces never decide how a
/// summary is coarsened.
fn behaviour_size(s: &Summary) -> usize {
    let varint = |n: u64| (64 - n.leading_zeros() as usize).div_ceil(7).max(1);
    let traces: usize = s.specs.iter().flat_map(|spec| &spec.latent).map(|l| varint(l.trace.0) - 1).sum();
    s.encode().len() - traces
}

// ---------------------------------------------------------------------------------------
// Tidy: leaves normalised, lists sorted and deduplicated. Never loses information.

pub(crate) fn tidy(s: &mut Summary) {
    for spec in &mut s.specs {
        tidy_spec(spec);
    }
    sort_specs(&mut s.specs);
    tidy_effects(&mut s.effects);
}

fn tidy_path(p: &mut AccessPath) {
    if p.fields.len() > MAX_PATH_DEPTH {
        p.fields.truncate(MAX_PATH_DEPTH);
        p.star = true;
    }
}

/// Orders specs by behaviour first and by trace keys last, so that traces never decide
/// which specs are merged.
pub(crate) fn spec_cmp(a: &Spec, b: &Spec) -> std::cmp::Ordering {
    fn behaviour(l: &Latent) -> (&IssueKind, &Conj, u8) {
        (&l.kind, &l.when, l.level)
    }
    a.pre
        .cmp(&b.pre)
        .then_with(|| a.post.cmp(&b.post))
        .then_with(|| a.exn.cmp(&b.exn))
        .then_with(|| a.latent.iter().map(behaviour).cmp(b.latent.iter().map(behaviour)))
        .then_with(|| a.latent.iter().map(|l| l.trace).cmp(b.latent.iter().map(|l| l.trace)))
}

pub(crate) fn same_behaviour(a: &Spec, b: &Spec) -> bool {
    a.pre == b.pre
        && a.post == b.post
        && a.exn == b.exn
        && a.latent.len() == b.latent.len()
        && a.latent
            .iter()
            .zip(&b.latent)
            .all(|(x, y)| x.kind == y.kind && x.when == y.when && x.level == y.level)
}

/// Sorts specs and keeps one of those with equal behaviour, the one with the smallest
/// traces.
pub(crate) fn sort_specs(specs: &mut Vec<Spec>) {
    specs.sort_unstable_by(spec_cmp);
    specs.dedup_by(|b, a| same_behaviour(a, b));
}

fn sort_dedup<T: Ord>(v: &mut Vec<T>) {
    v.sort_unstable();
    v.dedup();
}

/// Normalises an atom; `false` if it is trivially true and can be dropped.
fn tidy_atom(a: &mut Atom) -> bool {
    match a {
        Atom::Null(p) | Atom::NonNull(p) | Atom::State { path: p, .. } => tidy_path(p),
        Atom::Range { path, lo, hi } | Atom::Len { path, lo, hi } => {
            tidy_path(path);
            if *lo == i64::MIN && *hi == i64::MAX {
                return false;
            }
        }
        Atom::Congruent { path, rem, modulus } => {
            tidy_path(path);
            if *modulus < 2 {
                return false;
            }
            *rem %= *modulus;
        }
        Atom::Bits { path, mask, value } => {
            tidy_path(path);
            *value &= *mask;
            if *mask == 0 {
                return false;
            }
        }
        Atom::DiffLe { a, b, .. } => {
            tidy_path(a);
            tidy_path(b);
        }
        Atom::Eq(a, b) => {
            tidy_path(a);
            tidy_path(b);
            if a == b {
                return false;
            }
            if a > b {
                std::mem::swap(a, b);
            }
        }
        Atom::Tainted { path, labels } => {
            tidy_path(path);
            sort_dedup(labels);
            if labels.is_empty() {
                return false;
            }
        }
    }
    true
}

pub(crate) fn tidy_conj(c: &mut Conj) {
    c.atoms.retain_mut(tidy_atom);
    sort_dedup(&mut c.atoms);
}

fn tidy_val(v: &mut ValFact) {
    if let Some((rem, m)) = &mut v.congruence {
        if *m < 2 {
            v.congruence = None;
        } else {
            *rem %= *m;
        }
    }
    if let Some((mask, value)) = &mut v.bits {
        *value &= *mask;
        if *mask == 0 {
            v.bits = None;
        }
    }
    if v.range == Some((i64::MIN, i64::MAX)) {
        v.range = None;
    }
    if let Some(p) = &mut v.equals {
        tidy_path(p);
    }
    sort_dedup(&mut v.types);
}

fn tidy_heap(h: &mut HeapEdit) {
    match h {
        HeapEdit::Write { dst, src } => {
            tidy_path(dst);
            if let WriteVal::Path(p) = src {
                tidy_path(p);
            }
        }
        HeapEdit::Free(p) | HeapEdit::Escape(p) | HeapEdit::Transfer(p) => tidy_path(p),
    }
}

fn tidy_locks(l: &mut LockEffect) {
    l.acquired.iter_mut().for_each(tidy_path);
    l.released.iter_mut().for_each(tidy_path);
    for (a, b) in &mut l.order {
        tidy_path(a);
        tidy_path(b);
    }
    sort_dedup(&mut l.acquired);
    sort_dedup(&mut l.released);
    sort_dedup(&mut l.order);
}

pub(crate) fn tidy_post(p: &mut Post) {
    p.ret.iter_mut().for_each(tidy_val);
    sort_dedup(&mut p.ret);
    p.heap.iter_mut().for_each(tidy_heap);
    sort_dedup(&mut p.heap);
    p.res.iter_mut().for_each(|r| tidy_path(&mut r.path));
    sort_dedup(&mut p.res);
    tidy_locks(&mut p.locks);
}

fn tidy_latents(latent: &mut Vec<Latent>) {
    for l in latent.iter_mut() {
        tidy_conj(&mut l.when);
    }
    // Equal issues with different traces are one issue; the smallest trace stays.
    latent.sort_unstable();
    latent.dedup_by(|b, a| a.kind == b.kind && a.when == b.when && a.level == b.level);
}

pub(crate) fn tidy_spec(s: &mut Spec) {
    tidy_conj(&mut s.pre);
    tidy_post(&mut s.post);
    if let Some(e) = &mut s.exn {
        tidy_post(e);
    }
    tidy_latents(&mut s.latent);
}

pub(crate) fn tidy_effects(e: &mut Effects) {
    for t in &mut e.taint.transfers {
        if let crate::TaintFrom::Path(p) = &mut t.from {
            tidy_path(p);
        }
        if let crate::TaintTo::Path(p) = &mut t.to {
            tidy_path(p);
        }
        sort_dedup(&mut t.kill);
    }
    sort_dedup(&mut e.taint.transfers);
    if e.taint.any {
        e.taint.transfers.clear();
    }
    for h in &mut e.calls_param {
        tidy_path(&mut h.target);
        h.args.iter_mut().flatten().for_each(tidy_path);
    }
    sort_dedup(&mut e.calls_param);
    sort_dedup(&mut e.throws.types);
    if e.throws.any {
        e.throws.types.clear();
    }
    for g in [&mut e.reads_globals, &mut e.writes_globals] {
        sort_dedup(&mut g.names);
        if g.all {
            g.names.clear();
        }
    }
}

// ---------------------------------------------------------------------------------------
// Limits.

fn limit_post(p: &mut Post, flags: &mut u16) {
    for v in &mut p.ret {
        if v.types.len() > MAX_LIST {
            v.types.clear();
            *flags |= Completeness::VIA_WIDEN;
        }
    }
    if p.heap.len() > MAX_HEAP_EDITS {
        // One write of unknown value below each root edited.
        let mut roots: Vec<Root> = p.heap.iter().map(|h| heap_path(h).root.clone()).collect();
        sort_dedup(&mut roots);
        p.heap = roots
            .into_iter()
            .map(|root| HeapEdit::Write {
                dst: AccessPath { root, fields: Vec::new(), star: true },
                src: WriteVal::Unknown,
            })
            .collect();
        *flags |= Completeness::VIA_COLLAPSE;
    }
    if p.res.len() > MAX_RES_EDITS {
        let mut keys: Vec<(AccessPath, crate::Name)> =
            p.res.iter().map(|r| (r.path.clone(), r.kind.clone())).collect();
        sort_dedup(&mut keys);
        p.res = keys.into_iter().map(|(path, kind)| ResEdit { path, kind, op: ResOp::Unknown }).collect();
        if p.res.len() > MAX_RES_EDITS {
            let mut roots: Vec<(Root, crate::Name)> =
                p.res.iter().map(|r| (r.path.root.clone(), r.kind.clone())).collect();
            sort_dedup(&mut roots);
            p.res = roots
                .into_iter()
                .map(|(root, kind)| ResEdit {
                    path: AccessPath { root, fields: Vec::new(), star: true },
                    kind,
                    op: ResOp::Unknown,
                })
                .collect();
        }
        *flags |= Completeness::VIA_COLLAPSE;
    }
    for list_len in [p.locks.acquired.len(), p.locks.released.len(), p.locks.order.len()] {
        if list_len > MAX_LIST {
            *flags |= Completeness::VIA_WIDEN;
        }
    }
    p.locks.acquired.truncate(MAX_LIST);
    p.locks.released.truncate(MAX_LIST);
    p.locks.order.truncate(MAX_LIST);
}

pub(crate) fn heap_path(h: &HeapEdit) -> &AccessPath {
    match h {
        HeapEdit::Write { dst, .. } => dst,
        HeapEdit::Free(p) | HeapEdit::Escape(p) | HeapEdit::Transfer(p) => p,
    }
}

fn atom_depth(a: &Atom) -> usize {
    match a {
        Atom::Null(p)
        | Atom::NonNull(p)
        | Atom::Range { path: p, .. }
        | Atom::Congruent { path: p, .. }
        | Atom::Bits { path: p, .. }
        | Atom::Len { path: p, .. }
        | Atom::State { path: p, .. }
        | Atom::Tainted { path: p, .. } => p.depth(),
        Atom::DiffLe { a, b, .. } | Atom::Eq(a, b) => a.depth().max(b.depth()),
    }
}

fn limit_latents(latent: &mut Vec<Latent>, flags: &mut u16) {
    let before = latent.len();
    latent.retain(|l| l.level <= LATENT_LEVELS && l.when.atoms.len() <= MAX_WHEN_ATOMS);
    // Sorted by kind first, so the kinds of highest priority stay.
    latent.truncate(MAX_LATENT);
    if latent.len() != before {
        *flags |= Completeness::VIA_LATENT;
    }
}

fn limit_spec(s: &mut Spec, flags: &mut u16) {
    limit_post(&mut s.post, flags);
    if let Some(e) = &mut s.exn {
        limit_post(e, flags);
    }
    if s.pre.atoms.len() > MAX_PRE_ATOMS {
        // Keep the shallowest atoms; ties in canonical order.
        let mut order: Vec<usize> = (0..s.pre.atoms.len()).collect();
        order.sort_by_key(|&i| (atom_depth(&s.pre.atoms[i]), i));
        let mut keep = vec![false; s.pre.atoms.len()];
        for &i in &order[..MAX_PRE_ATOMS] {
            keep[i] = true;
        }
        let mut kept = Vec::with_capacity(MAX_PRE_ATOMS);
        let mut dropped = Vec::new();
        for (atom, k) in std::mem::take(&mut s.pre.atoms).into_iter().zip(keep) {
            if k { kept.push(atom) } else { dropped.push(atom) }
        }
        s.pre.atoms = kept;
        for l in &mut s.latent {
            l.when.atoms.extend(dropped.iter().cloned());
            sort_dedup(&mut l.when.atoms);
        }
        tidy_latents(&mut s.latent);
        *flags |= Completeness::VIA_DROP;
    }
    limit_latents(&mut s.latent, flags);
}

fn limit_effects(e: &mut Effects, flags: &mut u16) {
    if e.taint.transfers.len() > MAX_LIST {
        e.taint.transfers.clear();
        e.taint.any = true;
        *flags |= Completeness::VIA_WIDEN;
    }
    if e.calls_param.len() > MAX_LIST {
        e.calls_param.truncate(MAX_LIST);
        *flags |= Completeness::VIA_WIDEN;
    }
    if e.throws.types.len() > MAX_LIST {
        e.throws.types.clear();
        e.throws.any = true;
        *flags |= Completeness::VIA_WIDEN;
    }
    for g in [&mut e.reads_globals, &mut e.writes_globals] {
        if g.names.len() > MAX_LIST {
            g.names.clear();
            g.all = true;
            *flags |= Completeness::VIA_WIDEN;
        }
    }
}

// ---------------------------------------------------------------------------------------
// Merging specs.

fn shared(left: &[Atom], right: &[Atom]) -> usize {
    let (mut i, mut j, mut count) = (0, 0, 0);
    while i < left.len() && j < right.len() {
        match left[i].cmp(&right[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                count += 1;
                i += 1;
                j += 1;
            }
        }
    }
    count
}

/// Merges the pair of specs with the most shared precondition atoms, the first such pair
/// in canonical order on ties. `specs` is sorted and stays sorted.
fn merge_most_similar(specs: &mut Vec<Spec>, flags: &mut u16) {
    debug_assert!(specs.len() >= 2);
    let mut best = (0, 1);
    let mut best_score = None;
    for i in 0..specs.len() {
        for j in i + 1..specs.len() {
            let score = shared(&specs[i].pre.atoms, &specs[j].pre.atoms);
            if best_score.is_none_or(|b| score > b) {
                best_score = Some(score);
                best = (i, j);
            }
        }
    }
    let b = specs.remove(best.1);
    let a = specs.remove(best.0);
    let mut merged = merge(&a, &b);
    tidy_spec(&mut merged);
    limit_spec(&mut merged, flags);
    let at = specs.binary_search_by(|x| spec_cmp(x, &merged)).unwrap_or_else(|at| at);
    if !specs.get(at).is_some_and(|x| same_behaviour(x, &merged)) {
        specs.insert(at, merged);
    }
    *flags |= Completeness::VIA_MERGE;
}

fn intersect<T: Ord + Clone>(a: &[T], b: &[T]) -> Vec<T> {
    a.iter().filter(|x| b.binary_search(x).is_ok()).cloned().collect()
}

/// One spec that covers both: the shared precondition, the facts both posts share, and
/// every latent issue with the part of its own precondition that was lost added to its
/// condition.
pub(crate) fn merge(a: &Spec, b: &Spec) -> Spec {
    let pre = Conj { atoms: intersect(&a.pre.atoms, &b.pre.atoms) };
    let exn = match (&a.exn, &b.exn) {
        (Some(x), Some(y)) => Some(join_post(x, y)),
        (Some(x), None) | (None, Some(x)) => Some(x.clone()),
        (None, None) => None,
    };
    let mut latent = Vec::with_capacity(a.latent.len() + b.latent.len());
    for (spec, issues) in [(a, &a.latent), (b, &b.latent)] {
        let lost: Vec<Atom> =
            spec.pre.atoms.iter().filter(|x| pre.atoms.binary_search(x).is_err()).cloned().collect();
        for l in issues {
            let mut l = l.clone();
            l.when.atoms.extend(lost.iter().cloned());
            latent.push(l);
        }
    }
    Spec { pre, post: join_post(&a.post, &b.post), exn, latent }
}

fn join_null(a: Nullness, b: Nullness) -> Nullness {
    match (a, b) {
        (a, b) if a == b => a,
        (Nullness::MaybeNull | Nullness::Null, _) | (_, Nullness::MaybeNull | Nullness::Null) => {
            Nullness::MaybeNull
        }
        _ => Nullness::Unknown,
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn join_val(a: &ValFact, b: &ValFact) -> ValFact {
    let range = match (a.range, b.range) {
        (Some((l1, h1)), Some((l2, h2))) => Some((l1.min(l2), h1.max(h2))),
        _ => None,
    };
    let congruence = match (a.congruence, b.congruence) {
        (Some((r1, m1)), Some((r2, m2))) => {
            let m = gcd(gcd(m1, m2), r1.abs_diff(r2));
            (m >= 2).then(|| (r1 % m, m))
        }
        _ => None,
    };
    let bits = match (a.bits, b.bits) {
        (Some((m1, v1)), Some((m2, v2))) => {
            let mask = m1 & m2 & !(v1 ^ v2);
            (mask != 0).then_some((mask, v1 & mask))
        }
        _ => None,
    };
    let types = if a.types.is_empty() || b.types.is_empty() {
        Vec::new()
    } else {
        let mut t: Vec<_> = a.types.iter().chain(&b.types).cloned().collect();
        sort_dedup(&mut t);
        if t.len() > MAX_LIST { Vec::new() } else { t }
    };
    ValFact {
        index: a.index,
        null: join_null(a.null, b.null),
        range,
        congruence,
        bits,
        equals: if a.equals == b.equals { a.equals.clone() } else { None },
        fresh: a.fresh && b.fresh,
        types,
    }
}

/// The facts both posts share. Edits only one side makes become "may": a write of unknown
/// value, an unknown resource transition.
pub(crate) fn join_post(a: &Post, b: &Post) -> Post {
    let mut ret = Vec::new();
    for x in &a.ret {
        if let Some(y) = b.ret.iter().find(|y| y.index == x.index) {
            ret.push(join_val(x, y));
        }
    }
    let mut heap = Vec::new();
    for (mine, theirs) in [(&a.heap, &b.heap), (&b.heap, &a.heap)] {
        for h in mine {
            if theirs.binary_search(h).is_ok() {
                heap.push(h.clone());
            } else {
                heap.push(HeapEdit::Write { dst: heap_path(h).clone(), src: WriteVal::Unknown });
            }
        }
    }
    let mut res = Vec::new();
    for (mine, theirs) in [(&a.res, &b.res), (&b.res, &a.res)] {
        for r in mine {
            if theirs.binary_search(r).is_ok() {
                res.push(r.clone());
            } else {
                res.push(ResEdit { path: r.path.clone(), kind: r.kind.clone(), op: ResOp::Unknown });
            }
        }
    }
    let locks = LockEffect {
        acquired: intersect(&a.locks.acquired, &b.locks.acquired),
        released: intersect(&a.locks.released, &b.locks.released),
        order: intersect(&a.locks.order, &b.locks.order),
    };
    let mut post = Post { ret, heap, res, locks };
    tidy_post(&mut post);
    post
}
