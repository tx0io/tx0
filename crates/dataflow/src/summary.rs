//! Function summaries: what callers can observe of a function, without positions.
//!
//! A summary describes each result of a function: the constants it can be, whether it can
//! be null, and whether it is always one of the parameters, as for identity functions and
//! builders that return their receiver. It also says how complete it is. A summary has a
//! fixed binary encoding, so it can be stored and compared, and its fingerprint changes
//! only when what callers can observe changes, which is what lets callers be reused after
//! an edit inside the function.
//!
//! Summaries are computed per body from the intraprocedural analyses. Calls are not yet
//! resolved to the summaries of their targets: a call result is unknown, and the number of
//! such calls is recorded in [`Completeness`].

use tx0_fingerprint::{Fingerprint, StableHash, StableHasher};
use tx0_ir::{BlockId, Body, Callee, Def, EdgeKind, Inst, Terminator};

use crate::constants::{Constants, MAX_STRINGS, Value};
use crate::nullness::{Nullness, Nullnesses};
use crate::solver::Lattice;

/// The domain of summary fingerprints.
pub const SUMMARY_DOMAIN: &str = "tx0 summary v1";

/// The version of the binary encoding, its first byte.
pub const SUMMARY_VERSION: u8 = 1;

/// What callers can observe of a function.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Summary {
    /// One entry per result, in order. Empty if the function returns nothing or never
    /// returns normally.
    pub returns: Vec<ReturnFact>,
    pub completeness: Completeness,
}

/// What is known of one result over every normal return.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReturnFact {
    pub value: Value,
    pub nullness: Nullness,
    /// The result is always this parameter, by position.
    pub param: Option<u16>,
}

/// How much of the function the summary covers.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Completeness {
    /// Calls whose target is not known statically, saturating.
    pub unknown_calls: u8,
    /// The body contains constructs that were not understood.
    pub opaque: bool,
    /// An analysis stopped at its step limit.
    pub limited: bool,
}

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

/// Summarizes a body from its constant and nullness facts.
#[must_use]
pub fn summarize(body: &Body, constants: &Constants, nullness: &Nullnesses) -> Summary {
    let origins = origins(body);
    let mut values: Vec<Value> = Vec::new();
    let mut nulls: Vec<Option<Nullness>> = Vec::new();
    let mut params: Vec<Origin> = Vec::new();
    let mut unknown_calls = 0u8;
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
    let returns = values
        .into_iter()
        .zip(nulls)
        .zip(params)
        .map(|((value, nullness), param)| ReturnFact {
            value,
            nullness: nullness.unwrap_or(Nullness::Unknown),
            param: match param {
                Origin::Param(i) => Some(i),
                Origin::Unreached | Origin::Other => None,
            },
        })
        .collect();
    Summary {
        returns,
        completeness: Completeness {
            unknown_calls,
            opaque: body.flags.contains(tx0_ir::BodyFlags::OPAQUE),
            limited: !constants.is_complete() || !nullness.results.complete,
        },
    }
}

impl Summary {
    /// The binary encoding: the version, then the completeness, then each result.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![SUMMARY_VERSION, self.completeness.unknown_calls];
        out.push(u8::from(self.completeness.opaque) | (u8::from(self.completeness.limited) << 1));
        out.extend(u16::try_from(self.returns.len()).unwrap_or(u16::MAX).to_le_bytes());
        for fact in self.returns.iter().take(usize::from(u16::MAX)) {
            match &fact.value {
                Value::Unreached => out.push(0),
                Value::Null => out.push(1),
                Value::Bool(b) => out.extend([2, u8::from(*b)]),
                Value::Int(i) => {
                    out.push(3);
                    out.extend(i.to_le_bytes());
                }
                Value::Strings(strings) => {
                    out.extend([4, u8::try_from(strings.len()).unwrap_or(u8::MAX)]);
                    for s in strings {
                        out.extend(u32::try_from(s.len()).unwrap_or(u32::MAX).to_le_bytes());
                        out.extend_from_slice(s);
                    }
                }
                Value::Unknown => out.push(5),
            }
            out.push(match fact.nullness {
                Nullness::Null => 0,
                Nullness::NonNull => 1,
                Nullness::MaybeNull => 2,
                Nullness::Unknown => 3,
            });
            match fact.param {
                None => out.push(0),
                Some(i) => {
                    out.push(1);
                    out.extend(i.to_le_bytes());
                }
            }
        }
        out
    }

    /// Reads the output of [`Summary::encode`]. `None` if the bytes are not a summary of
    /// this version.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader(bytes);
        if r.byte()? != SUMMARY_VERSION {
            return None;
        }
        let unknown_calls = r.byte()?;
        let flags = r.byte()?;
        if flags > 3 {
            return None;
        }
        let count = u16::from_le_bytes(r.array()?);
        let mut returns = Vec::with_capacity(usize::from(count).min(bytes.len()));
        for _ in 0..count {
            let value = match r.byte()? {
                0 => Value::Unreached,
                1 => Value::Null,
                2 => Value::Bool(match r.byte()? {
                    0 => false,
                    1 => true,
                    _ => return None,
                }),
                3 => Value::Int(i64::from_le_bytes(r.array()?)),
                4 => {
                    let n = usize::from(r.byte()?);
                    if n == 0 || n > MAX_STRINGS {
                        return None;
                    }
                    let mut strings = Vec::with_capacity(n);
                    for _ in 0..n {
                        let len = u32::from_le_bytes(r.array()?) as usize;
                        strings.push(r.take(len)?.into());
                    }
                    if !strings.is_sorted() || strings.windows(2).any(|w| w[0] == w[1]) {
                        return None;
                    }
                    Value::Strings(strings)
                }
                5 => Value::Unknown,
                _ => return None,
            };
            let nullness = match r.byte()? {
                0 => Nullness::Null,
                1 => Nullness::NonNull,
                2 => Nullness::MaybeNull,
                3 => Nullness::Unknown,
                _ => return None,
            };
            let param = match r.byte()? {
                0 => None,
                1 => Some(u16::from_le_bytes(r.array()?)),
                _ => return None,
            };
            returns.push(ReturnFact { value, nullness, param });
        }
        if !r.0.is_empty() {
            return None;
        }
        Some(Self {
            returns,
            completeness: Completeness { unknown_calls, opaque: flags & 1 != 0, limited: flags & 2 != 0 },
        })
    }

    #[must_use]
    pub fn fingerprint(&self) -> Fingerprint {
        Fingerprint::of(SUMMARY_DOMAIN, self)
    }
}

impl StableHash for Summary {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        self.encode().stable_hash(hasher);
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Some(head)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
}
