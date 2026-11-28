//! Per-function summaries, version 2: what callers can observe of a function, as a bounded
//! set of specs.
//!
//! A [`Summary`] holds up to [`K_SPECS`] [`Spec`]s. Each spec describes the function on a
//! class of calling contexts: a precondition ([`Conj`], a conjunction of [`Atom`]s over
//! [`AccessPath`]s rooted at parameters, the receiver, globals or results), what holds at
//! normal exit ([`Post`]), what holds at exceptional exit, and [`Latent`] issues that
//! happen when the caller satisfies a further condition. [`Effects`] are path-insensitive
//! facts joined over all specs: taint transfers, calls through parameters, thrown types,
//! globals read and written, purity.
//!
//! Three properties make summaries fit for caching and early cutoff:
//!
//! - **Canonical.** [`Summary::canonical`] sorts and deduplicates every list and applies
//!   the limits of this module in a fixed order, so equal behaviour gives equal values and
//!   [`Summary::encode`] gives equal bytes, whatever order an analysis produced facts in.
//! - **Bounded.** Every list has a limit. On overflow the summary is coarsened
//!   deterministically (specs merged, atoms dropped, heap edits collapsed), never by
//!   history, and the [`Completeness`] flags say what was lost.
//! - **Split by component.** [`Summary::fingerprint`] hashes only the part of a summary a
//!   [`Component`] covers, so a caller that reads only nullness is not invalidated when the
//!   taint behaviour of its callee changes. Traces ([`TraceKey`]), source positions, call
//!   sites and the count of unknown calls are never part of a fingerprint: only behaviour
//!   a caller can observe is.
//!
//! Names (fields, types, states, labels, globals) are stable text, never interned ids, so
//! summaries can be stored and compared across processes.

mod canon;
mod encode;
mod project;

use tx0_fingerprint::Fingerprint;

pub use encode::DecodeError;

/// The domain of summary fingerprints.
pub const SUMMARY_DOMAIN: &str = "tx0 summary v2";

/// The version of the binary encoding, its first byte.
pub const SUMMARY_VERSION: u8 = 2;

/// Specs per summary. More are merged, most similar preconditions first.
pub const K_SPECS: usize = 8;
/// Atoms per precondition. More are dropped, deepest access paths first.
pub const MAX_PRE_ATOMS: usize = 16;
/// Atoms in the condition of a latent issue. A latent issue with more is dropped, since
/// dropping atoms of its condition would report it in more contexts.
pub const MAX_WHEN_ATOMS: usize = 16;
/// Latent issues per spec. More are dropped, by kind priority and then in canonical order.
pub const MAX_LATENT: usize = 4;
/// How many callers a latent issue travels up. At a higher level it is dropped.
pub const LATENT_LEVELS: u8 = 3;
/// Heap edits per post. More collapse to one write of unknown value per root.
pub const MAX_HEAP_EDITS: usize = 16;
/// Resource edits per post. More collapse to an unknown transition per path.
pub const MAX_RES_EDITS: usize = 16;
/// Fields of an access path. Longer paths end in [`AccessPath::star`].
pub const MAX_PATH_DEPTH: usize = 4;
/// Entries of the other lists (types, labels, globals, lock pairs, transfers, calls
/// through parameters). More widen the list to "any".
pub const MAX_LIST: usize = 32;
/// The size of an encoded summary above which specs are merged until it fits or one spec
/// is left.
pub const TYPICAL_BYTES: usize = 4 * 1024;
/// The size of an encoded summary above which, after coarsening, it becomes
/// [`Summary::unknown`].
pub const HARD_BYTES: usize = 16 * 1024;

/// Stable text: a field, type, state, label, global or resource kind.
pub type Name = Box<str>;

/// What callers can observe of a function.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Summary {
    /// At most [`K_SPECS`], sorted canonically. Empty means nothing is known of the
    /// function's behaviour per context; [`Completeness`] says why.
    pub specs: Vec<Spec>,
    pub effects: Effects,
    pub completeness: Completeness,
}

/// The behaviour of a function on the calling contexts that satisfy `pre`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Spec {
    pub pre: Conj,
    /// What holds at normal exit.
    pub post: Post,
    /// What holds at exceptional exit, if the function can throw in this context.
    pub exn: Option<Post>,
    /// Issues that happen if the caller satisfies their condition. At most [`MAX_LATENT`].
    pub latent: Vec<Latent>,
}

/// A conjunction of atoms, sorted and without duplicates in canonical form. Empty is true.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Conj {
    pub atoms: Vec<Atom>,
}

/// A fact over access paths. The set is small and closed.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Atom {
    /// `path == null` (nil, None, undefined, a null pointer).
    Null(AccessPath),
    /// `path != null`.
    NonNull(AccessPath),
    /// `lo <= path <= hi`. `i64::MIN` and `i64::MAX` stand for no bound.
    Range { path: AccessPath, lo: i64, hi: i64 },
    /// `path ≡ rem (mod modulus)`, with `modulus >= 2` and `rem < modulus`.
    Congruent { path: AccessPath, rem: u64, modulus: u64 },
    /// `a - b <= c`.
    DiffLe { a: AccessPath, b: AccessPath, c: i64 },
    /// The bits of `path` set in `mask` equal those of `value`; `value & !mask == 0`.
    Bits { path: AccessPath, mask: u64, value: u64 },
    /// `lo <= len(path) <= hi`.
    Len { path: AccessPath, lo: i64, hi: i64 },
    /// `path` is in typestate `state` of its protocol.
    State { path: AccessPath, state: Name },
    /// `a == b`, with `a < b` in canonical form.
    Eq(AccessPath, AccessPath),
    /// `path` carries the taint labels, sorted, without duplicates.
    Tainted { path: AccessPath, labels: Vec<Name> },
}

/// What an access path starts at.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Root {
    /// The receiver of a method.
    Receiver,
    /// A parameter by position, the receiver not counted.
    Param(u16),
    /// A result by position.
    Return(u16),
    /// A global, static field or package variable, by stable name.
    Global(Name),
}

/// One step of an access path.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Field {
    /// A named field.
    Name(Name),
    /// Some element of an array, slice, map or collection.
    Elem,
    /// What a pointer points to.
    Deref,
}

/// A root and up to [`MAX_PATH_DEPTH`] fields. `star` means "or anything reached from
/// here", which is where longer paths are cut.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AccessPath {
    pub root: Root,
    pub fields: Vec<Field>,
    pub star: bool,
}

/// Nullness of a value.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Nullness {
    /// Nothing known.
    #[default]
    Unknown,
    /// Never null.
    NonNull,
    /// Always null.
    Null,
    /// Null on some path, with evidence.
    MaybeNull,
}

/// What holds at an exit.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Post {
    /// Facts per result, sorted by result index.
    pub ret: Vec<ValFact>,
    /// Writes to parameter-rooted paths, frees, escapes, ownership transfers. At most
    /// [`MAX_HEAP_EDITS`].
    pub heap: Vec<HeapEdit>,
    /// Resource and typestate transitions. At most [`MAX_RES_EDITS`].
    pub res: Vec<ResEdit>,
    pub locks: LockEffect,
}

/// What is known of one result.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct ValFact {
    /// The result, by position.
    pub index: u16,
    pub null: Nullness,
    /// `lo <= value <= hi`, if known.
    pub range: Option<(i64, i64)>,
    /// `value ≡ rem (mod modulus)`, if known.
    pub congruence: Option<(u64, u64)>,
    /// Known bits, `(mask, value)`, if any.
    pub bits: Option<(u64, u64)>,
    /// The result always equals this path.
    pub equals: Option<AccessPath>,
    /// The result is a fresh allocation.
    pub fresh: bool,
    /// The dynamic types the result can have, sorted. Empty means unknown.
    pub types: Vec<Name>,
}

/// An effect on the heap reachable from parameters, the receiver or globals.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum HeapEdit {
    /// `dst` is written.
    Write { dst: AccessPath, src: WriteVal },
    /// The object at the path is freed.
    Free(AccessPath),
    /// The object at the path escapes into a place the function does not own.
    Escape(AccessPath),
    /// Ownership of the object at the path passes to the callee.
    Transfer(AccessPath),
}

/// What a heap write stores.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum WriteVal {
    /// Unknown, which also stands for "may or may not be written".
    Unknown,
    Null,
    NonNull,
    Fresh,
    /// The value at a path at entry.
    Path(AccessPath),
}

/// A resource or typestate transition on an access path.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ResEdit {
    pub path: AccessPath,
    /// The resource kind or protocol, such as `file` or `javax.crypto.Cipher`.
    pub kind: Name,
    pub op: ResOp,
}

/// What happens to a resource.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ResOp {
    /// Opened; the caller owns it.
    Acquire,
    /// Closed or released.
    Release,
    /// The callee keeps it (stored in a field or collection, returned wrapped).
    TakeOwnership,
    /// Moved to a typestate.
    ToState(Name),
    /// May or may not have changed.
    Unknown,
}

/// Locks taken and released, with the order pairs observed.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct LockEffect {
    /// Held at exit, acquired by the function. Sorted.
    pub acquired: Vec<AccessPath>,
    /// Released by the function, held at entry. Sorted.
    pub released: Vec<AccessPath>,
    /// `(held, then acquired)` pairs. Sorted.
    pub order: Vec<(AccessPath, AccessPath)>,
}

/// An issue that happens when the caller satisfies `when`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Latent {
    pub kind: IssueKind,
    /// Condition on the caller's values. Empty means manifest: the issue happens on every
    /// call that reaches it.
    pub when: Conj,
    /// How many calls the issue has travelled up, 0 in the function where it happens.
    pub level: u8,
    /// Where the explanation is; not part of fingerprints, ignored by equality of
    /// behaviour.
    pub trace: TraceKey,
}

/// The kind of a latent issue. The order is the priority when issues are dropped.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IssueKind {
    NullDeref,
    UseAfterFree,
    DoubleFree,
    DivZero,
    OutOfBounds,
    Overflow,
    Leak,
    TypestateViolation,
    TaintedSink(Name),
    Other(Name),
}

/// A key into the trace artifact of a summary.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct TraceKey(pub u64);

/// Path-insensitive facts, joined over all specs.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Effects {
    pub taint: TaintSummary,
    /// Calls through parameters, resolved by callers that know the receiver.
    pub calls_param: Vec<HigherOrder>,
    pub throws: ExnSet,
    pub reads_globals: GlobalSet,
    pub writes_globals: GlobalSet,
    pub purity: Purity,
}

/// Taint transfers of a function: from where to where taint flows, and which labels a
/// flow removes.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct TaintSummary {
    /// Sorted. More than [`MAX_LIST`] sets `any`.
    pub transfers: Vec<Transfer>,
    /// Too many transfers to list: every parameter may flow to every result.
    pub any: bool,
}

/// One taint flow.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Transfer {
    pub from: TaintFrom,
    pub to: TaintTo,
    /// Labels removed on the way (sanitizers), sorted.
    pub kill: Vec<Name>,
}

/// Where a taint flow starts.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TaintFrom {
    /// The value at a path at entry.
    Path(AccessPath),
    /// A source inside the function, with its label.
    Source(Name),
}

/// Where a taint flow ends.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TaintTo {
    /// A result or a parameter-rooted path at exit.
    Path(AccessPath),
    /// A sink inside the function, with its kind.
    Sink(Name),
}

/// A call through a parameter: `param0.run(...)` or `callback(x)`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HigherOrder {
    /// The receiver or function value.
    pub target: AccessPath,
    /// The method name, or `None` for a call of a function value.
    pub selector: Option<Name>,
    /// What is passed, per argument; `None` where it is not a path at entry.
    pub args: Vec<Option<AccessPath>>,
}

/// Exception types a function can throw.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct ExnSet {
    /// Sorted.
    pub types: Vec<Name>,
    /// Can throw types not listed.
    pub any: bool,
}

/// A set of globals by stable name.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct GlobalSet {
    /// Sorted.
    pub names: Vec<Name>,
    /// Possibly every global.
    pub all: bool,
}

/// What a function does to state outside itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Purity {
    /// Nothing known.
    #[default]
    Unknown,
    /// No side effects, result depends only on arguments.
    Pure,
    /// Reads state outside, writes none.
    ReadOnly,
    /// Writes state outside.
    Writes,
}

/// How complete a summary is, and what limits were hit.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Completeness {
    /// Call sites without known targets, saturating. Informational: no component
    /// fingerprint covers it, since callers cannot observe it.
    pub unknown_calls: u16,
    /// [`Completeness::OPAQUE`] and the `VIA_*` flags.
    pub flags: u16,
}

impl Completeness {
    /// The body contains constructs that were not understood, or the summary is
    /// [`Summary::unknown`].
    pub const OPAQUE: u16 = 1;
    /// An analysis stopped at its step limit.
    pub const VIA_LIMIT: u16 = 2;
    /// Heap or resource edits were collapsed.
    pub const VIA_COLLAPSE: u16 = 4;
    /// Specs were merged at [`K_SPECS`] or by size.
    pub const VIA_MERGE: u16 = 8;
    /// Precondition atoms were dropped at [`MAX_PRE_ATOMS`].
    pub const VIA_DROP: u16 = 16;
    /// Latent issues were dropped by count, level or condition size.
    pub const VIA_LATENT: u16 = 32;
    /// Some list was widened to "any" at [`MAX_LIST`].
    pub const VIA_WIDEN: u16 = 64;

    #[must_use]
    pub const fn has(self, flag: u16) -> bool {
        self.flags & flag == flag
    }
}

/// A part of a summary that callers depend on separately.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Component {
    /// Specs as nullness sees them: null atoms and equalities, result nullness, equality
    /// and freshness, heap writes, null dereferences.
    Nullness,
    /// Specs as value ranges see them: intervals, congruences, known bits, differences,
    /// lengths; division, bounds and overflow issues.
    Ranges,
    /// Resources, typestate, frees, escapes and ownership; leaks and memory issues.
    Resources,
    /// Locks.
    Locks,
    /// Taint transfers, taint atoms and tainted sinks.
    Taint,
    /// Calls through parameters, exceptions, globals, purity.
    Effects,
}

impl Component {
    pub const ALL: [Self; 6] =
        [Self::Nullness, Self::Ranges, Self::Resources, Self::Locks, Self::Taint, Self::Effects];

    /// The position in [`Component::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

impl AccessPath {
    /// A path of just a root.
    #[must_use]
    pub fn root(root: Root) -> Self {
        Self { root, fields: Vec::new(), star: false }
    }

    /// The path extended by a field, cut to [`MAX_PATH_DEPTH`].
    #[must_use]
    pub fn with(mut self, field: Field) -> Self {
        if self.star {
            return self;
        }
        if self.fields.len() >= MAX_PATH_DEPTH {
            self.star = true;
        } else {
            self.fields.push(field);
        }
        self
    }

    /// The number of fields, counting a star as one more.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.fields.len() + usize::from(self.star)
    }
}

impl Summary {
    /// The summary of a function nothing is known about: no specs, every effect possible.
    #[must_use]
    pub fn unknown() -> Self {
        Self {
            specs: Vec::new(),
            effects: Effects {
                taint: TaintSummary { transfers: Vec::new(), any: true },
                calls_param: Vec::new(),
                throws: ExnSet { types: Vec::new(), any: true },
                reads_globals: GlobalSet { names: Vec::new(), all: true },
                writes_globals: GlobalSet { names: Vec::new(), all: true },
                purity: Purity::Unknown,
            },
            completeness: Completeness { unknown_calls: 0, flags: Completeness::OPAQUE },
        }
    }

    /// The canonical form: every list sorted and deduplicated, limits applied in a fixed
    /// order. Idempotent, and independent of the order facts were added in.
    #[must_use]
    pub fn canonical(self) -> Self {
        canon::canonical(self)
    }

    /// The binary encoding. Callers that need equal bytes for equal behaviour encode the
    /// [canonical](Self::canonical) form.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        encode::encode(self)
    }

    /// Decodes the output of [`Summary::encode`].
    ///
    /// # Errors
    ///
    /// When the bytes are not an encoding of this version.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        encode::decode(bytes)
    }

    /// The fingerprint of one component, over the canonical form, without traces.
    #[must_use]
    pub fn fingerprint(&self, component: Component) -> Fingerprint {
        project::fingerprint(self, component)
    }

    /// The fingerprints of all components, in the order of [`Component::ALL`].
    #[must_use]
    pub fn fingerprints(&self) -> [Fingerprint; 6] {
        Component::ALL.map(|c| self.fingerprint(c))
    }
}

#[cfg(test)]
mod tests;
