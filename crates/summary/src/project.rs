//! Component projections and their fingerprints.
//!
//! The projection of a summary on a component keeps every precondition whole (it selects
//! the calling context) and, of posts, effects and latent issues, only what the component
//! covers. Traces are cleared. Specs that become equal are one. The fingerprint is the hash
//! of the projection's encoding in a domain per component.

use tx0_fingerprint::Fingerprint;

use crate::canon::{tidy_effects, tidy_spec};
use crate::{
    Completeness, Component, Effects, HeapEdit, IssueKind, Latent, Post, SUMMARY_DOMAIN, Spec, Summary,
    TraceKey, ValFact,
};

const DOMAINS: [&str; 6] = [
    "tx0 summary v2 nullness",
    "tx0 summary v2 ranges",
    "tx0 summary v2 resources",
    "tx0 summary v2 locks",
    "tx0 summary v2 taint",
    "tx0 summary v2 effects",
];

pub(crate) fn fingerprint(summary: &Summary, component: Component) -> Fingerprint {
    debug_assert!(DOMAINS[component.index()].starts_with(SUMMARY_DOMAIN));
    let projected = project(summary, component);
    Fingerprint::of_bytes(DOMAINS[component.index()], &projected.encode())
}

fn covers(kind: &IssueKind, c: Component) -> bool {
    match kind {
        IssueKind::NullDeref => c == Component::Nullness,
        IssueKind::DivZero | IssueKind::OutOfBounds | IssueKind::Overflow => c == Component::Ranges,
        IssueKind::UseAfterFree | IssueKind::DoubleFree | IssueKind::Leak | IssueKind::TypestateViolation => {
            c == Component::Resources
        }
        IssueKind::TaintedSink(_) => c == Component::Taint,
        IssueKind::Other(_) => c == Component::Effects,
    }
}

fn project_val(v: &ValFact, c: Component) -> Option<ValFact> {
    let mut out = ValFact { index: v.index, ..ValFact::default() };
    match c {
        Component::Nullness => {
            out.null = v.null;
            out.equals.clone_from(&v.equals);
            out.fresh = v.fresh;
            out.types.clone_from(&v.types);
        }
        Component::Ranges => {
            out.range = v.range;
            out.congruence = v.congruence;
            out.bits = v.bits;
        }
        _ => return None,
    }
    Some(out)
}

fn project_post(p: &Post, c: Component) -> Post {
    let mut out = Post { ret: p.ret.iter().filter_map(|v| project_val(v, c)).collect(), ..Post::default() };
    match c {
        Component::Nullness => {
            out.heap = p.heap.iter().filter(|h| matches!(h, HeapEdit::Write { .. })).cloned().collect();
        }
        Component::Resources => {
            out.heap = p.heap.iter().filter(|h| !matches!(h, HeapEdit::Write { .. })).cloned().collect();
            out.res.clone_from(&p.res);
        }
        Component::Locks => out.locks.clone_from(&p.locks),
        _ => {}
    }
    out
}

fn project_spec(s: &Spec, c: Component) -> Spec {
    let latent = s
        .latent
        .iter()
        .filter(|l| covers(&l.kind, c))
        .map(|l| Latent { kind: l.kind.clone(), when: l.when.clone(), level: l.level, trace: TraceKey(0) })
        .collect();
    let mut out = Spec {
        pre: s.pre.clone(),
        post: project_post(&s.post, c),
        exn: s.exn.as_ref().map(|e| project_post(e, c)),
        latent,
    };
    tidy_spec(&mut out);
    out
}

fn project(s: &Summary, c: Component) -> Summary {
    let mut specs: Vec<Spec> = s.specs.iter().map(|spec| project_spec(spec, c)).collect();
    crate::canon::sort_specs(&mut specs);
    let mut effects = Effects::default();
    // The number of unknown calls is left out: it changes whenever a library call is added,
    // which callers cannot observe, and would defeat early cutoff.
    let completeness = Completeness { unknown_calls: 0, flags: s.completeness.flags };
    match c {
        Component::Taint => effects.taint.clone_from(&s.effects.taint),
        Component::Effects => {
            effects = Effects { taint: crate::TaintSummary::default(), ..s.effects.clone() }
        }
        _ => {}
    }
    tidy_effects(&mut effects);
    Summary { specs, effects, completeness }
}
