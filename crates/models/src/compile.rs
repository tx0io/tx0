//! From rows to summaries.

use std::collections::BTreeMap;

use tx0_summary::{
    AccessPath, Conj, Latent, Nullness, Post, Purity, ResEdit, ResOp, Root, Spec, Summary, TaintFrom,
    TaintTo, TraceKey, Transfer, ValFact,
};

use crate::atom::negate;
use crate::rows::{PostItem, Provenance, ResourceOp, Row, Rule, Selector};
use crate::taint::{Action, Kinds, Line, Pos};

/// What compiling rows of one selector gives.
#[derive(Debug)]
pub(crate) struct Compiled {
    pub(crate) summary: Summary,
    /// The lowest provenance among the rows used.
    pub(crate) provenance: Provenance,
    /// Applies to overriding methods of subtypes too.
    pub(crate) subtypes: bool,
    /// For patterns: method names left out.
    pub(crate) except: Vec<String>,
}

/// Groups rows by selector, applies precedence and compiles each group. Returns the groups
/// in selector order, the exact ones first.
pub(crate) fn compile_rows(rows: &[Row]) -> Vec<(Selector, Compiled)> {
    let mut groups: BTreeMap<(bool, Selector), Vec<&Row>> = BTreeMap::new();
    for row in rows {
        if let Some(sel) = row.rule.selector() {
            groups.entry((!sel.is_exact(), sel)).or_default().push(row);
        }
    }
    groups
        .into_iter()
        .map(|((_, sel), rows)| {
            // Hand-written rows replace generated ones of the same group.
            let written: Vec<u8> = rows
                .iter()
                .filter(|r| r.provenance > Provenance::Generated)
                .map(|r| r.rule.group())
                .collect();
            let kept: Vec<&Row> = rows
                .into_iter()
                .filter(|r| r.provenance > Provenance::Generated || !written.contains(&r.rule.group()))
                .collect();
            let compiled = compile_group(&kept);
            (sel, compiled)
        })
        .collect()
}

fn ret() -> AccessPath {
    AccessPath::root(Root::Return(0))
}

fn merge_post(base: &Post, extra: Post) -> Post {
    let mut out = base.clone();
    for f in extra.ret {
        match out.ret.iter_mut().find(|r| r.index == f.index) {
            Some(r) => {
                if f.null != Nullness::Unknown {
                    r.null = f.null;
                }
                r.range = f.range.or(r.range);
                r.equals = f.equals.or(r.equals.take());
                r.fresh |= f.fresh;
                if !f.types.is_empty() {
                    r.types = f.types;
                }
            }
            None => out.ret.push(f),
        }
    }
    out.heap.extend(extra.heap);
    out.res.extend(extra.res);
    out.locks.acquired.extend(extra.locks.acquired);
    out.locks.released.extend(extra.locks.released);
    out.locks.order.extend(extra.locks.order);
    out
}

fn ret_fact(post: &mut Post) -> &mut ValFact {
    if !post.ret.iter().any(|r| r.index == 0) {
        post.ret.push(ValFact::default());
    }
    post.ret.iter_mut().find(|r| r.index == 0).expect("just added")
}

fn kind_names(kinds: Kinds) -> Vec<Box<str>> {
    let text = kinds.to_string();
    text.split(',').filter(|s| !s.is_empty()).map(Into::into).collect()
}

fn positions(pos: Pos, arity: Option<usize>) -> Vec<AccessPath> {
    match pos {
        Pos::Arg(n) => vec![AccessPath::root(Root::Param(n))],
        Pos::ArgsFrom(n) => match arity {
            Some(a) => (usize::from(n)..a)
                .filter_map(|i| u16::try_from(i).ok())
                .map(|i| AccessPath::root(Root::Param(i)))
                .collect(),
            None => Vec::new(),
        },
        Pos::Receiver => vec![AccessPath::root(Root::Receiver)],
        Pos::Return => vec![ret()],
    }
}

/// The taint transfers of a row, for rows without conditions. A conditional row has none:
/// a transfer that holds only sometimes would be a finding where there may be none.
fn transfers(row: &crate::taint::Row, out: &mut Vec<Transfer>) {
    if !row.conditions.is_empty() {
        return;
    }
    let path = TaintFrom::Path;
    match &row.action {
        Action::Source => out.push(Transfer {
            from: TaintFrom::Source("input".into()),
            to: TaintTo::Path(ret()),
            kill: vec![],
        }),
        Action::Sink(pos, kinds) => {
            for p in positions(*pos, row.arity) {
                for k in kind_names(*kinds) {
                    out.push(Transfer { from: path(p.clone()), to: TaintTo::Sink(k), kill: vec![] });
                }
            }
        }
        Action::Propagate(from, to) => {
            for t in positions(*to, row.arity) {
                for f in from {
                    for p in positions(*f, row.arity) {
                        out.push(Transfer { from: path(p), to: TaintTo::Path(t.clone()), kill: vec![] });
                    }
                }
            }
        }
        Action::Sanitize(kinds, when) if when.is_empty() => {
            let mut from = vec![AccessPath::root(Root::Receiver)];
            from.extend(positions(Pos::ArgsFrom(0), row.arity));
            for p in from {
                out.push(Transfer { from: path(p), to: TaintTo::Path(ret()), kill: kind_names(*kinds) });
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_lines)] // One arm per kind of row.
fn compile_group(rows: &[&Row]) -> Compiled {
    let mut base = Post::default();
    let mut splits: Vec<Spec> = Vec::new();
    let mut summary = Summary::default();
    let mut subtypes = false;
    let mut except = Vec::new();
    let provenance = rows.iter().map(|r| r.provenance).min().unwrap_or_default();
    for row in rows {
        match &row.rule {
            Rule::Nullable { unless: None, .. } => ret_fact(&mut base).null = Nullness::MaybeNull,
            Rule::Nullable { unless: Some(a), .. } => {
                splits.push(Spec { pre: Conj { atoms: vec![a.clone()] }, ..Spec::default() });
                let mut post = Post::default();
                ret_fact(&mut post).null = Nullness::MaybeNull;
                let negated = negate(a).expect("checked when read");
                splits.push(Spec { pre: Conj { atoms: vec![negated] }, post, ..Spec::default() });
            }
            Rule::NonNull { ensures, throws_if, .. } => {
                let mut post = Post::default();
                ret_fact(&mut post).null = Nullness::NonNull;
                let mut pre = ensures.clone();
                if let Some(t) = throws_if {
                    pre.push(negate(t).expect("checked when read"));
                    splits.push(Spec {
                        pre: Conj { atoms: vec![t.clone()] },
                        exn: Some(Post::default()),
                        ..Spec::default()
                    });
                }
                if pre.is_empty() {
                    base = merge_post(&base, post);
                } else {
                    splits.push(Spec { pre: Conj { atoms: pre }, post, ..Spec::default() });
                }
            }
            Rule::Resource { pos, op, subtypes: s, .. } => {
                subtypes |= *s;
                let (kind, op) = match op {
                    ResourceOp::Acquire(k) => (k, ResOp::Acquire),
                    ResourceOp::Release(k) => (k, ResOp::Release),
                    ResourceOp::Takes(k) => (k, ResOp::TakeOwnership),
                };
                let fresh = op == ResOp::Acquire && *pos == ret();
                base.res.push(ResEdit { path: pos.clone(), kind: kind.as_str().into(), op });
                if fresh {
                    let r = ret_fact(&mut base);
                    r.fresh = true;
                    r.null = Nullness::NonNull;
                }
            }
            Rule::Range { lo, hi, .. } => ret_fact(&mut base).range = Some((*lo, *hi)),
            Rule::Pure { except: e, .. } => {
                summary.effects.purity = Purity::Pure;
                except.extend(e.iter().map(|m| m.split('(').next().unwrap_or("").to_owned()));
            }
            Rule::Lock { pos, acquire, .. } => {
                if *acquire {
                    base.locks.acquired.push(pos.clone());
                } else {
                    base.locks.released.push(pos.clone());
                }
            }
            Rule::Spec { pre, post, latent, .. } => {
                let mut p = Post::default();
                for item in post {
                    let r = ret_fact(&mut p);
                    match item {
                        PostItem::RetEquals(path) => r.equals = Some(path.clone()),
                        PostItem::RetNull => r.null = Nullness::Null,
                        PostItem::RetNonNull => r.null = Nullness::NonNull,
                        PostItem::RetRange(lo, hi) => r.range = Some((*lo, *hi)),
                        PostItem::Fresh => r.fresh = true,
                    }
                }
                let latent = latent
                    .iter()
                    .flat_map(|(kind, when)| {
                        when.iter().map(move |c| Latent {
                            kind: kind.clone(),
                            when: Conj { atoms: c.clone() },
                            level: 0,
                            trace: TraceKey::default(),
                        })
                    })
                    .collect();
                splits.push(Spec { pre: Conj { atoms: pre.clone() }, post: p, exn: None, latent });
            }
            Rule::Taint(Line::Row(r)) => {
                if let Action::Returns(ty) = &r.action
                    && r.conditions.is_empty()
                {
                    ret_fact(&mut base).types = vec![ty.as_str().into()];
                }
                transfers(r, &mut summary.effects.taint.transfers);
            }
            Rule::Transition { protocol, from, to, .. } => {
                let pre = Conj {
                    atoms: vec![tx0_summary::Atom::State {
                        path: AccessPath::root(Root::Receiver),
                        state: from.as_str().into(),
                    }],
                };
                match to {
                    Some(to) => {
                        let mut post = Post::default();
                        post.res.push(ResEdit {
                            path: AccessPath::root(Root::Receiver),
                            kind: protocol.as_str().into(),
                            op: ResOp::ToState(to.as_str().into()),
                        });
                        splits.push(Spec { pre, post, ..Spec::default() });
                    }
                    None => splits.push(Spec {
                        pre,
                        latent: vec![Latent {
                            kind: tx0_summary::IssueKind::TypestateViolation,
                            when: Conj::default(),
                            level: 0,
                            trace: TraceKey::default(),
                        }],
                        ..Spec::default()
                    }),
                }
            }
            Rule::Taint(_) | Rule::Protocol(_) => {}
        }
    }
    let base_empty = base == Post::default();
    summary.specs = if splits.is_empty() {
        if base_empty { Vec::new() } else { vec![Spec { post: base, ..Spec::default() }] }
    } else {
        splits
            .into_iter()
            .map(|mut s| {
                // A spec that only throws keeps nothing of normal exit.
                if s.exn.is_none() || s.post != Post::default() {
                    s.post = merge_post(&base, s.post);
                }
                s
            })
            .collect()
    };
    Compiled { summary: summary.canonical(), provenance, subtypes, except }
}
