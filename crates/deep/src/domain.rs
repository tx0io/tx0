//! The value analysis as a domain of the interprocedural scheduler.
//!
//! [`ValueDomain`] analyses a body with [`values::analyze`] and turns its latent issues,
//! and those of the callees it calls on every path with its own parameters, into the
//! latent issues of a `tx0-summary` [`Summary`] with one spec. The second phase of a check
//! does the same with records ([`crate::eval`]); this form is for the scheduler of the deep
//! engine, which gives each body the summaries of its callees directly.
//!
//! Conditions become atoms over parameter paths:
//!
//! | Condition | Atom |
//! |---|---|
//! | the parameter is zero | `Range { param, 0, 0 }` |
//! | the parameter is negative | `Range { param, MIN, -1 }` |
//! | the index is at least the length | `DiffLe { a: array.len, b: index, c: 0 }`, that is `len(array) - index <= 0` |
//!
//! where `array.len` is the array parameter's path with a field named `len`.

use tx0_interproc::{CalleeSummaries, Domain, Targets};
use tx0_ir::{Body, Callee, FuncKey};
use tx0_summary::{
    AccessPath, Atom, Component, Conj, Field, IssueKind, Latent, Root, Spec, Summary, TraceKey,
};

use crate::draft::Draft;
use crate::eval::{Lifted, lift};
use crate::record::Cond;
use crate::values::{self, ValueLang, arity};

/// What [`ValueDomain`] needs of a language: [`ValueLang`] without naming targets, which
/// the scheduler resolves.
pub trait DomainLang: Sync {
    fn int_param(&self, body: &Body, index: usize) -> bool;
    fn int_return(&self, body: &Body) -> bool;
    fn indexes_sequence(&self, body: &Body, base: tx0_ir::ValueId) -> bool;
}

/// See the [module documentation](self).
pub struct ValueDomain<'l> {
    pub lang: &'l dyn DomainLang,
}

impl std::fmt::Debug for ValueDomain<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValueDomain").finish_non_exhaustive()
    }
}

/// The language of one body, naming every call by its site so that the scheduler's
/// targets can be found again.
struct Sites<'a> {
    lang: &'a dyn DomainLang,
    body: &'a Body,
}

impl ValueLang for Sites<'_> {
    fn int_param(&self, index: usize) -> bool {
        self.lang.int_param(self.body, index)
    }

    fn int_return(&self) -> bool {
        self.lang.int_return(self.body)
    }

    fn indexes_sequence(&self, body: &Body, base: tx0_ir::ValueId) -> bool {
        self.lang.indexes_sequence(body, base)
    }

    fn target(&self, _: &Body, callee: &Callee, _: usize) -> Option<String> {
        matches!(callee, Callee::Static(_) | Callee::Virtual { .. }).then(String::new)
    }
}

fn param(p: u16) -> AccessPath {
    AccessPath::root(Root::Param(p))
}

/// The atom of a condition.
#[must_use]
pub fn atom(when: Cond) -> Atom {
    match when {
        Cond::Zero(p) => Atom::Range { path: param(p), lo: 0, hi: 0 },
        Cond::Negative(p) => Atom::Range { path: param(p), lo: i64::MIN, hi: -1 },
        Cond::PastEnd { index, array } => {
            Atom::DiffLe { a: param(array).with(Field::Name("len".into())), b: param(index), c: 0 }
        }
    }
}

/// The condition of an atom, if it is one of those of [`atom`].
#[must_use]
pub fn cond(atom: &Atom) -> Option<Cond> {
    let plain = |p: &AccessPath| match (&p.root, p.fields.as_slice(), p.star) {
        (Root::Param(n), [], false) => Some(*n),
        _ => None,
    };
    match atom {
        Atom::Range { path, lo: 0, hi: 0 } => Some(Cond::Zero(plain(path)?)),
        Atom::Range { path, lo: i64::MIN, hi: -1 } => Some(Cond::Negative(plain(path)?)),
        Atom::DiffLe { a, b, c: 0 } => {
            let index = plain(b)?;
            let array = match (&a.root, a.fields.as_slice(), a.star) {
                (Root::Param(n), [Field::Name(f)], false) if &**f == "len" => *n,
                _ => return None,
            };
            Some(Cond::PastEnd { index, array })
        }
        _ => None,
    }
}

/// The latent issues of a summary that this domain writes, with their levels.
fn latent_of(summary: &Summary) -> Vec<(IssueKind, Cond, u8)> {
    let mut out = Vec::new();
    for spec in &summary.specs {
        if !spec.pre.atoms.is_empty() {
            continue;
        }
        for l in &spec.latent {
            if let [a] = l.when.atoms.as_slice()
                && let Some(c) = cond(a)
                && matches!(l.kind, IssueKind::DivZero | IssueKind::OutOfBounds)
            {
                out.push((l.kind.clone(), c, l.level));
            }
        }
    }
    out
}

impl Domain for ValueDomain<'_> {
    type Out = Summary;

    fn analyze(&self, body: &Body, callees: &dyn CalleeSummaries<Summary>) -> Summary {
        let mut draft = Draft::new(String::new(), arity(body));
        values::analyze(body, &Sites { lang: self.lang, body }, &mut draft);
        let mut latent: Vec<Latent> = draft
            .record
            .latent
            .iter()
            .map(|l| Latent {
                kind: l.kind.clone(),
                when: Conj { atoms: vec![atom(l.when)] },
                level: 0,
                trace: TraceKey::default(),
            })
            .collect();
        for (site, index) in draft.sites() {
            let call = &draft.record.calls[usize::from(index)];
            if !call.must {
                continue;
            }
            let Some(Targets::Known(keys)) = callees.targets(site) else { continue };
            let mut common: Option<Vec<(IssueKind, Cond, u8)>> = None;
            for key in keys {
                let found = callees.summary(key, Component::Ranges).map(latent_of).unwrap_or_default();
                common = Some(match common {
                    None => found,
                    Some(c) => {
                        c.into_iter().filter(|x| found.iter().any(|y| y.0 == x.0 && y.1 == x.1)).collect()
                    }
                });
            }
            for (kind, when, level) in common.unwrap_or_default() {
                if level + 1 > tx0_summary::LATENT_LEVELS {
                    continue;
                }
                if let Lifted::Over(c) = lift(when, &call.args) {
                    let l = Latent {
                        kind,
                        when: Conj { atoms: vec![atom(c)] },
                        level: level + 1,
                        trace: TraceKey::default(),
                    };
                    if !latent.iter().any(|x| x.kind == l.kind && x.when == l.when) {
                        latent.push(l);
                    }
                }
            }
        }
        latent.sort();
        latent.truncate(tx0_summary::MAX_LATENT);
        if latent.is_empty() {
            return Summary::default();
        }
        Summary { specs: vec![Spec { latent, ..Spec::default() }], ..Summary::default() }
    }

    fn initial(&self, _: &FuncKey) -> Summary {
        Summary::default()
    }

    fn widen(&self, _: &FuncKey, _: &Summary, next: Summary) -> Summary {
        next
    }

    fn top(&self, _: &FuncKey) -> Summary {
        Summary::unknown()
    }
}

#[cfg(test)]
mod tests {
    use tx0_summary::{IssueKind, Latent, Spec, Summary, TraceKey};

    use super::{atom, cond, latent_of};
    use crate::record::Cond;

    #[test]
    fn conditions_round_trip_through_atoms() {
        for c in [Cond::Zero(0), Cond::Negative(3), Cond::PastEnd { index: 1, array: 0 }] {
            assert_eq!(cond(&atom(c)), Some(c));
        }
    }

    #[test]
    fn only_unconditional_specs_give_latent_issues() {
        let latent = |c: Cond| Latent {
            kind: IssueKind::DivZero,
            when: tx0_summary::Conj { atoms: vec![atom(c)] },
            level: 1,
            trace: TraceKey::default(),
        };
        let open = Spec { latent: vec![latent(Cond::Zero(1))], ..Spec::default() };
        let guarded = Spec {
            pre: tx0_summary::Conj { atoms: vec![atom(Cond::Zero(0))] },
            latent: vec![latent(Cond::Zero(2))],
            ..Spec::default()
        };
        let summary = Summary { specs: vec![open, guarded], ..Summary::default() };
        assert_eq!(latent_of(&summary), vec![(IssueKind::DivZero, Cond::Zero(1), 1)]);
    }
}
