//! Summaries of bodies: what callers can observe of a function's results, in the format of
//! [`tx0_summary`].
//!
//! For each result, a summary says the constant it always is, whether it can be null, and
//! whether it is always one of the parameters, as for identity functions and builders that
//! return their receiver. It also says how complete it is.
//!
//! Summaries are computed per body from the intraprocedural analyses. Calls are not yet
//! resolved to the summaries of their targets: a call result is unknown, and the number of
//! such calls is recorded in the completeness. Effects other than the results are not
//! looked at, so they are those of [`Summary::unknown`].

use tx0_ir::{BlockId, Body, Callee, Def, EdgeKind, Inst, Terminator};
use tx0_summary::{AccessPath, Completeness, Post, Root, Spec, Summary, ValFact};

use crate::constants::{Constants, Value};
use crate::nullness::{Nullness, Nullnesses};
use crate::solver::Lattice;

/// Whether a value is always a parameter, and which.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Origin {
    Unreached,
    Param(u16),
    Other,
}

impl Origin {
    fn join(&mut self, other: Self) {
        *self = match (*self, other) {
            (a, Self::Unreached) => a,
            (Self::Unreached, b) => b,
            (a, b) if a == b => a,
            _ => Self::Other,
        };
    }
}

/// Which parameter each value always is, if any.
fn origins(body: &Body) -> Vec<Origin> {
    let mut origins = vec![Origin::Unreached; body.values.len()];
    let params = body.params.len();
    for (i, info) in body.values.iter().enumerate() {
        origins[i] = match info.def {
            Def::Param { block: BlockId::ENTRY, index } if (index as usize) < params => {
                u16::try_from(index).map_or(Origin::Other, Origin::Param)
            }
            Def::Param { .. } => Origin::Unreached,
            _ => Origin::Other,
        };
    }
    // Parameters of other blocks join their arguments; repeat until nothing changes. Each
    // value changes at most twice, so this ends.
    let mut changed = true;
    while changed {
        changed = false;
        for block in &body.blocks {
            for (edge, kind) in block.term.edges() {
                let offset = usize::from(kind == EdgeKind::Unwind);
                let target = body.params_of(edge.block);
                if offset == 1 && origins[target[0].index()] != Origin::Other {
                    origins[target[0].index()] = Origin::Other;
                    changed = true;
                }
                for (j, arg) in body.list(edge.args).iter().enumerate() {
                    let param = target[j + offset].index();
                    let before = origins[param];
                    let incoming = origins[arg.index()];
                    origins[param].join(incoming);
                    changed |= origins[param] != before;
                }
            }
        }
    }
    origins
}

fn join_nullness(a: Option<Nullness>, b: Nullness) -> Nullness {
    let Some(a) = a else { return b };
    match (a, b) {
        (a, b) if a == b => a,
        (Nullness::MaybeNull | Nullness::Null, _) | (_, Nullness::MaybeNull | Nullness::Null) => {
            Nullness::MaybeNull
        }
        _ => Nullness::Unknown,
    }
}

/// Summarizes a body from its constant and nullness facts, in canonical form. A body that
/// never returns normally has no spec.
#[must_use]
pub fn summarize(body: &Body, constants: &Constants, nullness: &Nullnesses) -> Summary {
    let origins = origins(body);
    let mut values: Vec<Value> = Vec::new();
    let mut nulls: Vec<Option<Nullness>> = Vec::new();
    let mut params: Vec<Origin> = Vec::new();
    let mut returns = false;
    let mut unknown_calls = 0u16;
    for id in body.block_ids() {
        let block = body.block(id);
        for inst in body.insts_of(id) {
            if let Inst::Call(call) = inst
                && !matches!(call.callee, Callee::Static(_))
            {
                unknown_calls = unknown_calls.saturating_add(1);
            }
        }
        match &block.term {
            Terminator::Call { call, .. } if !matches!(call.callee, Callee::Static(_)) => {
                unknown_calls = unknown_calls.saturating_add(1);
            }
            Terminator::Return(results)
                if constants.is_reachable(id) && nullness.results.end[id.index()].is_reached() =>
            {
                returns = true;
                let results = body.list(*results);
                if values.len() < results.len() {
                    values.resize(results.len(), Value::Unreached);
                    nulls.resize(results.len(), None);
                    params.resize(results.len(), Origin::Unreached);
                }
                for (i, &result) in results.iter().enumerate() {
                    values[i].join(constants.value(result));
                    nulls[i] = Some(join_nullness(nulls[i], nullness.at_end(body, id, result)));
                    params[i].join(origins[result.index()]);
                }
            }
            _ => {}
        }
    }
    let ret = (0u16..)
        .zip(values.into_iter().zip(nulls).zip(params))
        .map(|(index, ((value, null), param))| ValFact {
            index,
            null: match (&value, null.unwrap_or(Nullness::Unknown)) {
                // A result that is always the null constant is null, whatever the paths say.
                (Value::Null, _) | (_, Nullness::Null) => tx0_summary::Nullness::Null,
                (_, Nullness::NonNull) => tx0_summary::Nullness::NonNull,
                (_, Nullness::MaybeNull) => tx0_summary::Nullness::MaybeNull,
                (_, Nullness::Unknown) => tx0_summary::Nullness::Unknown,
            },
            range: match value {
                Value::Int(c) => Some((c, c)),
                _ => None,
            },
            equals: match param {
                Origin::Param(i) => Some(AccessPath::root(Root::Param(i))),
                Origin::Unreached | Origin::Other => None,
            },
            ..ValFact::default()
        })
        .collect();
    let mut flags = 0;
    if body.flags.contains(tx0_ir::BodyFlags::OPAQUE) {
        flags |= Completeness::OPAQUE;
    }
    if !constants.is_complete() || !nullness.results.complete {
        flags |= Completeness::VIA_LIMIT;
    }
    let mut summary = Summary::unknown();
    if returns {
        summary.specs.push(Spec { post: Post { ret, ..Post::default() }, ..Spec::default() });
    }
    summary.completeness = Completeness { unknown_calls, flags };
    summary.canonical()
}
