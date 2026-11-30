//! What holds of the values of a C function on its paths: which may be null, which are
//! undefined, which point to memory or files that were released, and which hold the only
//! reference to an allocation.
//!
//! The analysis runs forward over a body of the shared IR (see [`crate::lower`]) with the
//! solver of `tx0-dataflow`. A state is a set of at most [`MAX_DISJUNCTS`](tx0_dataflow::MAX_DISJUNCTS) disjuncts, each
//! the facts that hold together on some of the paths to a point, as in the nullness
//! analysis of that crate; keeping paths apart is what tells
//! `if (err) free(p); ... if (!err) use(p);` from a real problem. Conditions count as
//! facts too, so a second test of the same condition follows the first. Two comparisons
//! of the same values with the same operator are the same condition, and `a != b`,
//! `a >= b` and `!(a < b)` are the negations of `a == b` and `a < b`.
//!
//! The analysis serves the C++ pack too, whose lowering gives `delete` the name
//! `operator delete`.
//!
//! Facts:
//!
//! - **Null.** A value is null by a null constant, the literal `0`, or the test that
//!   took the path: `p == NULL`, `!p`, `p` alone as a condition. Dereferencing a value,
//!   through `*p`, `p->f` or `p[i]`, makes it not null afterwards.
//! - **Undefined.** A local read before any assignment is the undefined constant, and a
//!   block parameter is undefined on the paths that pass it an undefined value.
//! - **Released.** After `free(p)`, `p` is released memory; after `fclose(f)`, a closed
//!   file; `pclose` and `closedir` close pipes and directories.
//! - **Owned.** The result of an allocation (`malloc`, `calloc`, `realloc`, `strdup`,
//!   `strndup`) or of opening a file, pipe or directory is owned until it is released or
//!   escapes. A value escapes when it is stored anywhere, returned, given to a function
//!   that is not known to leave its argument alone, or used to compute another value, such
//!   as `p + 1` or `&p->field`. Comparing it, dereferencing it and passing it on to block
//!   parameters do not let it escape.
//!
//! A value without a fact is unknown, and unknown is never a reason to report anything.
//! Calls of functions the analysis does not know have unknown results and change nothing
//! else; only the arguments they get escape.

use std::collections::HashMap;

use tx0_dataflow::{Analysis, Conjunction, Direction, Disjunctive, Limits, Results, solve};
use tx0_ir::{
    BlockId, Body, Callee, Constant, EdgeKind, Inst, OpKind, Place, Pooled, Span, Terminator, ValueId,
};

/// What a released or owned value is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Resource {
    Memory,
    File,
    Pipe,
    Directory,
    /// The result of a call of a function of the project, which owns an allocation if the
    /// function returns one: only in the analysis of [`Facts::hypothetical`].
    Returned,
}

impl Resource {
    fn code(self) -> u32 {
        match self {
            Self::Memory => 0,
            Self::File => 1,
            Self::Pipe => 2,
            Self::Directory => 3,
            Self::Returned => 4,
        }
    }

    fn of(code: u32) -> Self {
        match code {
            1 => Self::File,
            2 => Self::Pipe,
            3 => Self::Directory,
            4 => Self::Returned,
            _ => Self::Memory,
        }
    }
}

/// The kinds of facts, in the order they sort for a value.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Tag {
    /// 1 for null, 0 for not null.
    Null,
    /// 1 for true, 0 for false.
    Truth,
    Undefined,
    /// The call site of the release, with the resource in the top bits.
    Released,
    /// The call site of the allocation, with the resource in the top bits.
    Owned,
    /// The last call of a function of the project that the value was given to, with the
    /// argument position in the low 8 bits: only in the analysis of
    /// [`Facts::hypothetical`], where it stands for "released, if that function releases
    /// its argument".
    Handed,
}

/// The payload of [`Tag::Handed`].
fn hand(site: u32, arg: usize) -> u32 {
    (site << 8) | u32::try_from(arg.min(255)).unwrap_or(255)
}

fn unhand(payload: u32) -> (u32, u16) {
    (payload >> 8, u16::try_from(payload & 0xff).unwrap_or(0))
}

const SITE_BITS: u32 = 28;

fn pack(site: u32, resource: Resource) -> u32 {
    (resource.code() << SITE_BITS) | (site & ((1 << SITE_BITS) - 1))
}

fn unpack(payload: u32) -> (u32, Resource) {
    (payload & ((1 << SITE_BITS) - 1), Resource::of(payload >> SITE_BITS))
}

/// The facts that hold together on some paths.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Disjunct(Vec<(ValueId, Tag, u32)>);

impl Disjunct {
    fn get(&self, value: ValueId, tag: Tag) -> Option<u32> {
        self.0.binary_search_by_key(&(value, tag), |&(v, t, _)| (v, t)).ok().map(|i| self.0[i].2)
    }

    fn set(&mut self, value: ValueId, tag: Tag, payload: u32) {
        match self.0.binary_search_by_key(&(value, tag), |&(v, t, _)| (v, t)) {
            Ok(i) => self.0[i].2 = payload,
            Err(i) => self.0.insert(i, (value, tag, payload)),
        }
    }

    fn remove(&mut self, value: ValueId) {
        let start = self.0.partition_point(|&(v, _, _)| v < value);
        let end = start + self.0[start..].iter().take_while(|&&(v, _, _)| v == value).count();
        self.0.drain(start..end);
    }

    fn remove_tag(&mut self, value: ValueId, tag: Tag) {
        if let Ok(i) = self.0.binary_search_by_key(&(value, tag), |&(v, t, _)| (v, t)) {
            self.0.remove(i);
        }
    }

    /// The values that own the allocation of a site.
    fn owners(&self, payload: u32) -> Vec<ValueId> {
        self.0.iter().filter(|&&(_, t, p)| t == Tag::Owned && p == payload).map(|&(v, _, _)| v).collect()
    }

    /// The allocations still owned, with a value that owns each, in a fixed order.
    pub(crate) fn owned(&self) -> Vec<(ValueId, u32, Resource)> {
        let mut out: Vec<(ValueId, u32, Resource)> = Vec::new();
        // A set only pays for itself on paths with many facts.
        let mut seen = (self.0.len() > SMALL).then(std::collections::HashSet::new);
        for &(v, t, p) in &self.0 {
            if t != Tag::Owned {
                continue;
            }
            let new = match &mut seen {
                Some(seen) => seen.insert(p),
                None => !out.iter().any(|o| pack(o.1, o.2) == p),
            };
            if new {
                let (site, resource) = unpack(p);
                out.push((v, site, resource));
            }
        }
        out
    }
}

impl Conjunction for Disjunct {
    fn size(&self) -> usize {
        self.0.len()
    }

    /// The facts of both. Both lists are sorted by value and tag, with each pair once, so
    /// one pass over them finds the shared facts.
    fn common(&self, other: &Self) -> Self {
        let mut out = Vec::with_capacity(self.0.len().min(other.0.len()));
        let mut theirs = other.0.iter().peekable();
        for &(v, t, p) in &self.0 {
            while theirs.next_if(|&&(ov, ot, _)| (ov, ot) < (v, t)).is_some() {}
            if theirs.peek().is_some_and(|&&(ov, ot, op)| (ov, ot, op) == (v, t, p)) {
                out.push((v, t, p));
            }
        }
        Self(out)
    }

    /// Whether every fact of this disjunct holds in `other`, in one pass as in
    /// [`Conjunction::common`].
    fn subsumes(&self, other: &Self) -> bool {
        if self.0.len() > other.0.len() {
            return false;
        }
        let mut theirs = other.0.iter();
        self.0.iter().all(|&(v, t, p)| {
            theirs
                .by_ref()
                .find(|&&(ov, ot, _)| (ov, ot) >= (v, t))
                .is_some_and(|&(ov, ot, op)| (ov, ot, op) == (v, t, p))
        })
    }
}

/// The disjuncts at a point; none means the point is not reached.
pub type State = Disjunctive<Disjunct>;

/// Functions that allocate what they return.
const ALLOCATORS: &[(&str, Resource)] = &[
    ("malloc", Resource::Memory),
    ("calloc", Resource::Memory),
    ("realloc", Resource::Memory),
    ("reallocarray", Resource::Memory),
    ("strdup", Resource::Memory),
    ("strndup", Resource::Memory),
    ("aligned_alloc", Resource::Memory),
    ("fopen", Resource::File),
    ("fdopen", Resource::File),
    ("tmpfile", Resource::File),
    ("popen", Resource::Pipe),
    ("opendir", Resource::Directory),
    ("fdopendir", Resource::Directory),
];

/// Functions that release their first argument. The C++ pack lowers `delete p` and
/// `delete[] p` as calls of `operator delete` and `operator delete[]`.
const RELEASERS: &[(&str, Resource)] = &[
    ("free", Resource::Memory),
    ("operator delete", Resource::Memory),
    ("operator delete[]", Resource::Memory),
    ("fclose", Resource::File),
    ("pclose", Resource::Pipe),
    ("closedir", Resource::Directory),
];

/// Allocators and deallocators that projects and libraries name by convention, as redis's
/// `zmalloc`, glib's `g_free` or the kernel's `kfree`. Only the analysis of
/// [`Facts::hypothetical`] knows them: there they stand at the bottom of the wrappers a
/// project builds on them, whose own definitions are often hidden behind conditional
/// directives.
const CONVENTION_ALLOCATORS: &[&str] = &[
    "zmalloc",
    "zcalloc",
    "ztrymalloc",
    "zstrdup",
    "sdsnew",
    "sdsnewlen",
    "sdsempty",
    "sdsdup",
    "xmalloc",
    "xcalloc",
    "xzalloc",
    "xstrdup",
    "xstrndup",
    "xmemdupz",
    "g_malloc",
    "g_malloc0",
    "g_strdup",
    "g_strndup",
    "av_malloc",
    "av_mallocz",
    "av_strdup",
    "CRYPTO_malloc",
    "CRYPTO_zalloc",
    "CRYPTO_strdup",
    "sqlite3_malloc",
    "sqlite3_malloc64",
    "sqlite3_mprintf",
    "kmalloc",
    "kzalloc",
    "kcalloc",
    "kstrdup",
    "vmalloc",
    "vzalloc",
    "kvmalloc",
    "kvzalloc",
    "PyMem_Malloc",
    "PyMem_RawMalloc",
];

/// Deallocators by convention, see [`CONVENTION_ALLOCATORS`].
const CONVENTION_RELEASERS: &[&str] = &[
    "zfree",
    "sdsfree",
    "xfree",
    "g_free",
    "av_free",
    "CRYPTO_free",
    "curl_free",
    "sqlite3_free",
    "kfree",
    "kvfree",
    "vfree",
    "kfree_sensitive",
    "PyMem_Free",
    "PyMem_RawFree",
];

/// Functions of the C library that return their first argument.
const RETURN_FIRST: &[&str] = &["memset", "memcpy", "memmove", "strcpy", "strncpy", "strcat", "strncat"];

/// Functions known to neither keep nor release their pointer arguments.
const LEAVE_ALONE: &[&str] = &[
    "memset",
    "memcpy",
    "memmove",
    "memcmp",
    "memchr",
    "strcpy",
    "strncpy",
    "strcat",
    "strncat",
    "strcmp",
    "strncmp",
    "strcasecmp",
    "strncasecmp",
    "strlen",
    "strnlen",
    "strchr",
    "strrchr",
    "strstr",
    "strspn",
    "strcspn",
    "sprintf",
    "snprintf",
    "vsnprintf",
    "printf",
    "fprintf",
    "puts",
    "fputs",
    "fputc",
    "putc",
    "fgets",
    "fgetc",
    "getc",
    "fread",
    "fwrite",
    "fflush",
    "fseek",
    "ftell",
    "rewind",
    "feof",
    "ferror",
    "fileno",
    "sscanf",
    "fscanf",
    "readdir",
    "atoi",
    "atol",
    "strtol",
    "strtoul",
    "strtoll",
    "strtoull",
    "strtod",
];

/// Functions that read the memory or the stream their pointer arguments point to.
pub(crate) const READERS: &[&str] = &[
    "memcpy",
    "memmove",
    "memcmp",
    "memchr",
    "memset",
    "strcpy",
    "strncpy",
    "strcat",
    "strncat",
    "strcmp",
    "strncmp",
    "strcasecmp",
    "strlen",
    "strnlen",
    "strchr",
    "strrchr",
    "strstr",
    "strdup",
    "strndup",
    "puts",
    "fputs",
    "fgets",
    "fgetc",
    "getc",
    "fputc",
    "putc",
    "fread",
    "fwrite",
    "fprintf",
    "fscanf",
    "fflush",
    "fseek",
    "ftell",
    "feof",
    "ferror",
    "fileno",
    "readdir",
    "atoi",
    "atol",
    "strtol",
    "strtoul",
    "strtod",
];

/// Whether the analysis knows what a function of the C library does with its arguments.
pub fn models(name: &str) -> bool {
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let mut all: Vec<&'static str> = ALLOCATORS.iter().chain(RELEASERS).map(|(n, _)| *n).collect();
        all.extend(LEAVE_ALONE.iter().chain(READERS));
        all.sort_unstable();
        all.dedup();
        all
    });
    names.binary_search(&name).is_ok()
}

/// What the analysis knows of one call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Model {
    Release(Resource),
    Allocate(Resource),
    /// Neither keeps nor releases its arguments.
    Alone,
    /// A function of the project, by name: only in the analysis of [`Facts::hypothetical`].
    Project,
    Other,
}

/// What the analysis needs to know of a body besides the body itself.
#[derive(Debug)]
pub(crate) struct Facts<'b> {
    body: &'b Body,
    /// What the analysis knows of each call, by site.
    models: Vec<Model>,
    /// The canonical condition of each value, with whether it is negated.
    canon: Vec<(ValueId, bool)>,
    hypothetical: bool,
}

impl<'b> Facts<'b> {
    /// The facts of the analysis that also follows what is given to functions of the
    /// project and what they return, as [`Tag::Handed`] and [`Resource::Returned`], for
    /// the checks across calls. The plain analysis never has these facts, so what it finds
    /// does not change.
    pub(crate) fn hypothetical(body: &'b Body) -> Self {
        let mut facts = Self::new(body);
        facts.hypothetical = true;
        for block in &body.blocks {
            for inst in &body.insts[block.range()] {
                if let Inst::Call(call) = inst
                    && let Callee::Static(sym) = call.callee
                    && facts.models.get(call.site as usize) == Some(&Model::Other)
                {
                    let name = body.symbol(sym);
                    facts.models[call.site as usize] = if CONVENTION_RELEASERS.contains(&name) {
                        Model::Release(Resource::Memory)
                    } else if CONVENTION_ALLOCATORS.contains(&name) {
                        Model::Allocate(Resource::Memory)
                    } else {
                        Model::Project
                    };
                }
            }
        }
        facts
    }

    pub(crate) fn new(body: &'b Body) -> Self {
        let mut canon: Vec<(ValueId, bool)> =
            (0..body.values.len()).map(|i| (ValueId(u32::try_from(i).unwrap_or(u32::MAX)), false)).collect();
        // Equal constants are one value, so that `k > 2` twice is one condition.
        let mut constants: HashMap<&Constant, ValueId> = HashMap::new();
        let mut same: Vec<ValueId> = canon.iter().map(|c| c.0).collect();
        for inst in &body.insts {
            if let Inst::Const { dst, value } = inst
                && *value != Constant::Undef
            {
                same[dst.index()] = *constants.entry(value).or_insert(*dst);
            }
        }
        let mut seen: HashMap<(u8, ValueId, ValueId), ValueId> = HashMap::new();
        for block in &body.blocks {
            for inst in &body.insts[block.range()] {
                let Inst::Op { dst, op, args } = inst else { continue };
                let args: Vec<ValueId> = body.list(*args).iter().map(|a| same[a.index()]).collect();
                let key = match (*op, args.as_slice()) {
                    (OpKind::Not, [a]) => {
                        let (c, n) = canon[a.index()];
                        canon[dst.index()] = (c, !n);
                        continue;
                    }
                    (OpKind::Eq, [a, b]) => (0, *a.min(b), *a.max(b), false),
                    (OpKind::Ne, [a, b]) => (0, *a.min(b), *a.max(b), true),
                    (OpKind::Lt, [a, b]) => (1, *a, *b, false),
                    (OpKind::Ge, [a, b]) => (1, *a, *b, true),
                    (OpKind::Gt, [a, b]) => (1, *b, *a, false),
                    (OpKind::Le, [a, b]) => (1, *b, *a, true),
                    _ => continue,
                };
                let first = *seen.entry((key.0, key.1, key.2)).or_insert(*dst);
                canon[dst.index()] = (first, key.3);
            }
        }
        let mut models = Vec::new();
        for block in &body.blocks {
            for inst in &body.insts[block.range()] {
                let Inst::Call(call) = inst else { continue };
                let site = call.site as usize;
                if models.len() <= site {
                    models.resize(site + 1, Model::Other);
                }
                let Callee::Static(sym) = call.callee else { continue };
                let name = body.symbol(sym);
                models[site] = if let Some((_, r)) = RELEASERS.iter().find(|(n, _)| *n == name) {
                    Model::Release(*r)
                } else if let Some((_, r)) = ALLOCATORS.iter().find(|(n, _)| *n == name) {
                    Model::Allocate(*r)
                } else if LEAVE_ALONE.contains(&name) {
                    Model::Alone
                } else {
                    Model::Other
                };
            }
        }
        Self { body, models, canon, hypothetical: false }
    }

    fn canonical(&self, value: ValueId) -> (ValueId, bool) {
        self.canon[value.index()]
    }

    /// The comparison a canonical condition makes, if it compares two values for
    /// equality: the two values.
    fn equality(&self, value: ValueId) -> Option<(ValueId, ValueId)> {
        match self.body.def_inst(value)? {
            Inst::Op { op: OpKind::Eq | OpKind::Ne, args, .. } => match self.body.list(*args) {
                [a, b] => Some((*a, *b)),
                _ => None,
            },
            _ => None,
        }
    }

    fn is_comparison(&self, value: ValueId) -> bool {
        matches!(
            self.body.def_inst(value),
            Some(Inst::Op {
                op: OpKind::Eq | OpKind::Ne | OpKind::Lt | OpKind::Le | OpKind::Gt | OpKind::Ge,
                ..
            })
        )
    }

    /// Whether a value is null, by its definition or the disjunct.
    pub(crate) fn null(&self, d: &Disjunct, value: ValueId) -> Option<bool> {
        if let Some(p) = d.get(value, Tag::Null) {
            return Some(p == 1);
        }
        match self.body.def_inst(value)? {
            Inst::Const { value: constant, .. } => match constant {
                Constant::Null | Constant::Int(0) | Constant::Bool(false) => Some(true),
                Constant::Undef | Constant::Zero => None,
                _ => Some(false),
            },
            Inst::Alloc { .. } => Some(false),
            Inst::Op { op: OpKind::Neg, .. } => self.negated(value).map(|v| v == 0),
            _ => None,
        }
    }

    /// The value of `-c` for an integer constant `c`, which C writes for negative numbers.
    fn negated(&self, value: ValueId) -> Option<i64> {
        match self.body.def_inst(value)? {
            Inst::Op { op: OpKind::Neg, args, .. } => match self.body.list(*args) {
                [a] => match self.body.constant(*a) {
                    Some(&Constant::Int(x)) => x.checked_neg(),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a value is undefined on the paths of the disjunct, and if so the undefined
    /// constant it comes from, which names the variable that was never assigned.
    pub(crate) fn undefined(&self, d: &Disjunct, value: ValueId) -> Option<ValueId> {
        if let Some(origin) = d.get(value, Tag::Undefined) {
            return Some(ValueId(origin));
        }
        matches!(self.body.def_inst(value), Some(Inst::Const { value: Constant::Undef, .. })).then_some(value)
    }

    /// The release a value went through on the paths of the disjunct: its call site and
    /// resource.
    pub(crate) fn released(d: &Disjunct, value: ValueId) -> Option<(u32, Resource)> {
        d.get(value, Tag::Released).map(unpack)
    }

    fn truth(&self, d: &Disjunct, value: ValueId) -> Option<bool> {
        let (c, negated) = self.canonical(value);
        if let Some(p) = d.get(c, Tag::Truth) {
            return Some((p == 1) != negated);
        }
        if let Some((a, b)) = self.equality(c) {
            let equal = match (self.null(d, a), self.null(d, b)) {
                (Some(true), Some(true)) => Some(true),
                (Some(true), Some(false)) | (Some(false), Some(true)) => Some(false),
                // Two tests compared with each other, as in `(a == NULL) != (b == NULL)`.
                _ if self.is_comparison(a) && self.is_comparison(b) => {
                    self.truth(d, a).zip(self.truth(d, b)).map(|(x, y)| x == y)
                }
                _ => match (self.body.constant(a), self.body.constant(b)) {
                    (Some(Constant::Int(x)), Some(Constant::Int(y))) => Some(x == y),
                    _ => None,
                },
            };
            return equal.map(|e| e != negated);
        }
        if !self.is_comparison(c) {
            return self.null(d, c).map(|null| null == negated);
        }
        // An ordering of two integers known on the path, as in the first test of
        // `for (i = 0; i < 6;` or in `n = p ? p->n : 0; if (n > 2)` where `p` is null. The
        // canonical condition stands for `a < b` of its operands in the order of `<`, as
        // [`Facts::new`] builds it, whatever its own operator: `a >= b` is its negation.
        if let Some(Inst::Op { op, args, .. }) = self.body.def_inst(c)
            && let [a, b] = self.body.list(*args)
        {
            let (low, high) = match op {
                OpKind::Lt | OpKind::Ge => (*a, *b),
                OpKind::Gt | OpKind::Le => (*b, *a),
                _ => return None,
            };
            let (Some(x), Some(y)) = (self.integer(d, low), self.integer(d, high)) else { return None };
            return Some((x < y) != negated);
        }
        None
    }

    /// The integer a value holds on the paths of a disjunct: an integer constant, its
    /// negation, or 0 for a value the disjunct knows is zero.
    fn integer(&self, d: &Disjunct, value: ValueId) -> Option<i64> {
        match self.body.constant(value) {
            Some(&Constant::Int(x)) => Some(x),
            _ => self.negated(value).or_else(|| (d.get(value, Tag::Null) == Some(1)).then_some(0)),
        }
    }

    fn assume_null(&self, d: &mut Disjunct, value: ValueId, null: bool) -> bool {
        if let Some(known) = self.null(d, value) {
            return known == null;
        }
        d.set(value, Tag::Null, u32::from(null));
        // A null pointer owns nothing: the allocation failed, and no value holds it. Left
        // in place, the ownership would outlive a merge that forgets the null.
        if null && let Some(payload) = d.get(value, Tag::Owned) {
            for owner in d.owners(payload) {
                d.remove_tag(owner, Tag::Owned);
            }
        }
        true
    }

    /// Assumes a condition is true or false; returns whether that can hold.
    fn assume(&self, d: &mut Disjunct, cond: ValueId, truth: bool) -> bool {
        if let Some(known) = self.truth(d, cond) {
            return known == truth;
        }
        let (c, negated) = self.canonical(cond);
        let truth = truth != negated;
        if let Some((a, b)) = self.equality(c) {
            let other = if self.null(d, a) == Some(true) {
                Some(b)
            } else if self.null(d, b) == Some(true) {
                Some(a)
            } else {
                None
            };
            if let Some(other) = other
                && !self.assume_null(d, other, truth)
            {
                return false;
            }
        } else if !self.is_comparison(c) && !self.assume_null(d, c, !truth) {
            return false;
        }
        d.set(c, Tag::Truth, u32::from(truth));
        true
    }

    fn escape(d: &mut Disjunct, value: ValueId) {
        if let Some(payload) = d.get(value, Tag::Owned) {
            for owner in d.owners(payload) {
                d.remove_tag(owner, Tag::Owned);
            }
        }
    }

    /// Makes a value own what another owns, and be null when it is.
    fn alias(&self, d: &mut Disjunct, value: ValueId, of: ValueId) {
        if let Some(payload) = d.get(of, Tag::Owned) {
            d.set(value, Tag::Owned, payload);
        }
        if let Some(null) = self.null(d, of) {
            d.set(value, Tag::Null, u32::from(null));
        }
    }

    /// The value that last gave the variable of a value an allocation that is not null.
    fn holder(&self, d: &Disjunct, value: ValueId) -> Option<ValueId> {
        let named = self.body.value(value).name?;
        d.0.iter()
            .filter(|&&(v, t, _)| {
                t == Tag::Owned && self.body.value(v).name == Some(named) && self.null(d, v) != Some(true)
            })
            .map(|&(v, _, _)| v)
            .max()
    }

    /// The name of a static callee.
    pub(crate) fn callee(&self, callee: &Callee) -> Option<&'b str> {
        match callee {
            Callee::Static(sym) => Some(self.body.symbol(*sym)),
            _ => None,
        }
    }

    /// Applies an instruction to a disjunct. Returns `false` if the disjunct cannot go on
    /// past it.
    fn step(&self, d: &mut Disjunct, inst: &Inst<Pooled>) -> bool {
        let body = self.body;
        if let Some(base) = dereferenced(body, inst)
            && !self.assume_null(d, base, false)
        {
            return false;
        }
        for &dst in body.defs(inst) {
            d.remove(dst);
        }
        match inst {
            Inst::Call(call) => {
                let (release, allocate, alone) = match self.models.get(call.site as usize) {
                    Some(Model::Release(resource)) => (Some(((), resource)), None, false),
                    Some(Model::Allocate(resource)) => (None, Some(((), resource)), false),
                    Some(Model::Alone) => (None, None, true),
                    _ => (None, None, false),
                };
                let project =
                    self.hypothetical && self.models.get(call.site as usize) == Some(&Model::Project);
                for (i, &arg) in body.list(call.args).iter().enumerate() {
                    match release {
                        Some(((), resource)) if i == 0 => {
                            let payload = pack(call.site, *resource);
                            let owners = d.get(arg, Tag::Owned).map(|p| d.owners(p)).unwrap_or_default();
                            for owner in owners {
                                d.remove_tag(owner, Tag::Owned);
                                d.set(owner, Tag::Released, payload);
                            }
                            if self.null(d, arg) != Some(true) {
                                d.set(arg, Tag::Released, payload);
                            }
                            // `free(p - HEADER)` gives back the block `p` points into.
                            if self.hypothetical
                                && let Some(Inst::Op { op: OpKind::Add | OpKind::Sub, args, .. }) =
                                    body.def_inst(arg)
                                && let Some(&base) = body.list(*args).first()
                                && self.null(d, base) != Some(true)
                            {
                                d.set(base, Tag::Released, payload);
                            }
                        }
                        _ if alone => {}
                        _ => {
                            Self::escape(d, arg);
                            if project {
                                d.set(arg, Tag::Handed, hand(call.site, i));
                            }
                        }
                    }
                }
                // `return memcpy(p, src, n);` returns `p` itself, which keeps what `p` owns.
                if alone
                    && self.callee(&call.callee).is_some_and(|n| RETURN_FIRST.contains(&n))
                    && let ([dst], Some(&first)) = (body.list(call.dsts), body.list(call.args).first())
                {
                    self.alias(d, *dst, first);
                }
                if let (Some(((), resource)), [dst]) = (allocate, body.list(call.dsts)) {
                    d.set(*dst, Tag::Owned, pack(call.site, *resource));
                }
                if let (true, [dst]) = (project, body.list(call.dsts)) {
                    d.set(*dst, Tag::Owned, pack(call.site, Resource::Returned));
                }
            }
            Inst::Store { value, .. } => Self::escape(d, *value),
            Inst::Op { op, args, .. } if !matches!(op, OpKind::Eq | OpKind::Ne | OpKind::Not) => {
                for &arg in body.list(*args) {
                    Self::escape(d, arg);
                }
            }
            // The lowering lets a macro of a header, by its name in capitals, assign the
            // variables declared without a value: what such a variable owned, it still
            // owns as far as the analysis can tell.
            Inst::Intrinsic { dst: Some(dst), name, args }
                if body.symbol(*name) == "macro" && body.list(*args).is_empty() =>
            {
                if let Some(owner) = self.holder(d, *dst) {
                    self.alias(d, *dst, owner);
                }
            }
            Inst::Intrinsic { args, .. } | Inst::MakeClosure { captures: args, .. } => {
                for &arg in body.list(*args) {
                    Self::escape(d, arg);
                }
            }
            Inst::Havoc { .. } => d.0.retain(|(_, t, _)| *t == Tag::Undefined || *t == Tag::Truth),
            _ => {}
        }
        true
    }
}

/// The value an instruction dereferences: the base of the place it loads from or stores
/// to, unless that is a global.
pub(crate) fn dereferenced(body: &Body, inst: &Inst<Pooled>) -> Option<ValueId> {
    let (Inst::Load { place, .. } | Inst::Store { place, .. }) = inst else { return None };
    match *body.place(*place) {
        Place::Field { base, .. }
        | Place::Index { base, .. }
        | Place::Deref(base)
        | Place::Dynamic { base, .. } => Some(base),
        Place::Global(_) | Place::Cell(_) => None,
    }
}

struct PathAnalysis<'f, 'b> {
    facts: &'f Facts<'b>,
}

impl Analysis for PathAnalysis<'_, '_> {
    type State = State;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, _: &Body) -> State {
        State::default()
    }

    fn boundary(&self, _: &Body) -> State {
        State { disjuncts: vec![Disjunct::default()] }
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut State) {
        let insts = body.insts_of(block);
        state.disjuncts.retain_mut(|d| insts.iter().all(|inst| self.facts.step(d, inst)));
        state.normalize();
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &State) -> Option<State> {
        let term = &body.block(from).term;
        let (target, kind) = term.edges().nth(edge)?;
        let params = body.params_of(target.block);
        let offset = usize::from(kind == EdgeKind::Unwind);
        let mut out = State::default();
        for d in &state.disjuncts {
            let mut d = d.clone();
            let feasible = match term {
                Terminator::Branch { cond, .. } => self.facts.assume(&mut d, *cond, edge == 0),
                Terminator::Switch { on, arms, .. } => match arms.get(edge) {
                    Some((Constant::Int(0), _)) => self.facts.assume_null(&mut d, *on, true),
                    None if arms.iter().any(|(c, _)| *c == Constant::Int(0)) => {
                        self.facts.assume_null(&mut d, *on, false)
                    }
                    Some(_) | None => true,
                },
                _ => true,
            };
            if !feasible {
                continue;
            }
            let passed: Vec<Vec<(Tag, u32)>> = body
                .list(target.args)
                .iter()
                .map(|&a| {
                    let mut facts: Vec<(Tag, u32)> =
                        d.0.iter().filter(|&&(v, _, _)| v == a).map(|&(_, t, p)| (t, p)).collect();
                    if let Some(null) = self.facts.null(&d, a)
                        && !facts.iter().any(|f| f.0 == Tag::Null)
                    {
                        facts.push((Tag::Null, u32::from(null)));
                    }
                    if let Some(origin) = self.facts.undefined(&d, a)
                        && !facts.iter().any(|f| f.0 == Tag::Undefined)
                    {
                        facts.push((Tag::Undefined, origin.0));
                    }
                    facts
                })
                .collect();
            for &param in params {
                d.remove(param);
            }
            for (i, facts) in passed.into_iter().enumerate() {
                let Some(&param) = params.get(i + offset) else { continue };
                for (tag, payload) in facts {
                    d.set(param, tag, payload);
                }
            }
            out.disjuncts.push(d);
        }
        if out.disjuncts.is_empty() {
            return None;
        }
        out.normalize();
        Some(out)
    }
}

/// The facts of a body at every point, for rules to visit.
#[derive(Debug)]
pub struct Paths<'b> {
    pub(crate) facts: Facts<'b>,
    results: Results<State>,
}

/// What a visitor sees at one point of a body.
#[derive(Debug)]
pub(crate) enum Point<'p> {
    /// Before the `index`th instruction of a block.
    Inst { block: BlockId, index: usize, inst: &'p Inst<Pooled> },
    /// At the end of a block, before its terminator.
    End { block: BlockId, term: &'p Terminator<Pooled> },
}

impl<'b> Paths<'b> {
    /// Solves the analysis for a body; `None` if it does not finish within its limits.
    #[must_use]
    pub fn solve(body: &Body) -> Option<Results<State>> {
        let facts = Facts::new(body);
        let results = solve(&PathAnalysis { facts: &facts }, body, Limits::default());
        results.complete.then_some(results)
    }

    #[must_use]
    pub fn from_parts(body: &'b Body, results: Results<State>) -> Self {
        Self { facts: Facts::new(body), results }
    }

    /// Calls `visit` at every point of the body that some path reaches, in block and
    /// instruction order, with the disjuncts that reach it.
    pub(crate) fn visit(&self, body: &'b Body, mut visit: impl FnMut(Point<'_>, &[Disjunct])) {
        for id in body.block_ids() {
            let mut disjuncts = self.results.start[id.index()].disjuncts.clone();
            let block = body.block(id);
            for (index, inst) in body.insts_of(id).iter().enumerate() {
                if disjuncts.is_empty() {
                    break;
                }
                visit(Point::Inst { block: id, index, inst }, &disjuncts);
                disjuncts.retain_mut(|d| self.facts.step(d, inst));
            }
            if !disjuncts.is_empty() {
                visit(Point::End { block: id, term: &block.term }, &disjuncts);
            }
        }
    }
}

/// The allocations that a disjunct still owns where a function returns `values`, other
/// than those it returns, and those whose value is null on its paths.
pub(crate) fn leaked(facts: &Facts<'_>, d: &Disjunct, values: &[ValueId]) -> Vec<(ValueId, u32, Resource)> {
    let mut d = d.clone();
    for &value in values {
        Facts::escape(&mut d, value);
    }
    // A site held by several values, as across block parameters, is held by none on a
    // path where any of them is null: the allocation failed there.
    let owned = d.owned();
    if owned.len() <= SMALL {
        return owned
            .into_iter()
            .filter(|(_, site, resource)| {
                d.owners(pack(*site, *resource)).iter().all(|v| facts.null(&d, *v) != Some(true))
            })
            .collect();
    }
    // The owners of every site, gathered in one pass rather than one per site.
    let mut owners: std::collections::HashMap<u32, Vec<ValueId>> = std::collections::HashMap::new();
    for &(v, t, p) in &d.0 {
        if t == Tag::Owned {
            owners.entry(p).or_default().push(v);
        }
    }
    owned
        .into_iter()
        .filter(|(_, site, resource)| {
            owners
                .get(&pack(*site, *resource))
                .is_none_or(|of| of.iter().all(|v| facts.null(&d, *v) != Some(true)))
        })
        .collect()
}

/// Facts or allocations up to which a linear search is cheaper than a set or a map.
const SMALL: usize = 32;

/// What the path-sensitive rules report, found in one pass over a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A dereference of a value that is null on some paths, or on all.
    NullDeref { span: Span, name: String, always: bool },
    /// A dereference of released memory or a closed stream, or passing it to a function of
    /// the C library that reads it.
    UseReleased { span: Span, name: String, released: Option<Span>, resource: Resource },
    /// Returning a pointer that was released on some path.
    ReturnReleased { span: Span, name: String, released: Option<Span>, resource: Resource },
    /// Releasing what was released on some path before.
    ReleasedTwice { span: Span, name: String, first: Option<Span>, resource: Resource, callee: String },
    /// A return that loses an allocation, once per allocation.
    Leak { span: Span, name: String, allocated: Option<Span>, resource: Resource, at_end: bool },
    /// A read of a value undefined on some paths, or on all; once per value.
    Undefined { span: Span, name: String, always: bool },
}

/// Whether anything in a body can lead to an event: an undefined constant, a null
/// constant or a comparison with one, a test of a value alone, or a call that allocates or
/// releases.
#[must_use]
pub fn worth_solving(body: &Body) -> bool {
    let zero = |v: ValueId| matches!(body.constant(v), Some(Constant::Null | Constant::Int(0)));
    let modelled = |sym: tx0_ir::Sym| {
        let name = body.symbol(sym);
        ALLOCATORS.iter().any(|(n, _)| *n == name) || RELEASERS.iter().any(|(n, _)| *n == name)
    };
    body.blocks.iter().any(|block| {
        let inside = body.insts[block.range()].iter().any(|inst| match inst {
            Inst::Const { value: Constant::Undef | Constant::Null, .. } => true,
            Inst::Op { op: OpKind::Eq | OpKind::Ne, args, .. } => body.list(*args).iter().any(|a| zero(*a)),
            Inst::Call(call) => matches!(call.callee, Callee::Static(sym) if modelled(sym)),
            _ => false,
        });
        let test = match block.term {
            Terminator::Branch { cond, .. } => !matches!(
                body.def_inst(cond),
                Some(Inst::Op {
                    op: OpKind::Eq | OpKind::Ne | OpKind::Lt | OpKind::Le | OpKind::Gt | OpKind::Ge,
                    ..
                })
            ),
            _ => false,
        };
        inside || test
    })
}

/// The values passed into a loop: arguments of edges that go back to a block at or before
/// their source in reverse postorder. Facts about them are merged at every turn of the
/// loop, so an allocation held by one of them is not reported as lost: the merge may have
/// dropped what released it, as when a loop rotates its buffers.
fn loop_carried(body: &Body) -> Vec<ValueId> {
    let mut out = Vec::new();
    for id in body.block_ids() {
        for (edge, _) in body.block(id).term.edges() {
            if edge.block <= id {
                out.extend(body.list(edge.args).iter().copied());
            }
        }
    }
    // Values that enter a loop header from before the loop are carried as well.
    let mut header = vec![false; body.blocks.len()];
    for id in body.block_ids() {
        for (edge, _) in body.block(id).term.edges() {
            if edge.block <= id {
                header[edge.block.index()] = true;
            }
        }
    }
    for id in body.block_ids() {
        for (edge, _) in body.block(id).term.edges() {
            if header[edge.block.index()] {
                out.extend(body.list(edge.args).iter().copied());
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether a load through a null constant only computes an offset, as
/// `data - null_ptr->member` does with an array member: its value is used in address
/// arithmetic and nothing else.
fn offset_of_null(body: &Body, base: ValueId, inst: &Inst<Pooled>) -> bool {
    let Inst::Load { dst, .. } = inst else { return false };
    if !matches!(body.def_inst(base), Some(Inst::Const { value: Constant::Null | Constant::Int(0), .. })) {
        return false;
    }
    only_offsets(body, *dst, 0)
}

/// Whether a value loaded through a null constant is used only in address arithmetic,
/// directly or as the base of further members, as `null_ptr->a.b.c` is.
fn only_offsets(body: &Body, value: ValueId, depth: u32) -> bool {
    if depth > 8 {
        return false;
    }
    let mut used = false;
    for block in &body.blocks {
        for inst in &body.insts[block.range()] {
            let mut here = false;
            body.uses(inst, |v| here |= v == value);
            if !here {
                continue;
            }
            used = true;
            let fine = match inst {
                Inst::Op { op: OpKind::Add | OpKind::Sub, .. } => true,
                Inst::Load { dst, place }
                    if dereferenced(body, inst) == Some(value)
                        && body.place(*place).dereferenced().is_some() =>
                {
                    only_offsets(body, *dst, depth + 1)
                }
                _ => false,
            };
            if !fine {
                return false;
            }
        }
        let mut in_term = false;
        body.term_uses(&block.term, |v| in_term |= v == value);
        if in_term {
            return false;
        }
    }
    used
}

/// The name of the variable a value was assigned to.
fn name_of(body: &Body, value: ValueId) -> Option<String> {
    let name = body.value(value).name.map(|s| body.symbol(s).to_owned())?;
    (!name.is_empty()).then_some(name)
}

/// Where the call with the given site number is.
fn site_span(body: &Body, site: u32) -> Option<Span> {
    for id in body.block_ids() {
        for (inst, span) in body.insts_of(id).iter().zip(body.spans_of(id)) {
            if let Inst::Call(call) = inst
                && call.site == site
            {
                return Some(*span);
            }
        }
    }
    None
}

impl<'b> Paths<'b> {
    /// The events of the body, in block and instruction order.
    #[allow(clippy::too_many_lines, reason = "one pass for every kind of event")]
    #[must_use]
    pub fn events(&self, body: &'b Body) -> Vec<Event> {
        let facts = &self.facts;
        let mut out = Vec::new();
        let mut undefined_seen: Vec<ValueId> = Vec::new();
        let mut leaked_sites: Vec<u32> = Vec::new();
        let looped = loop_carried(body);
        let released_in =
            |disjuncts: &[Disjunct], value: ValueId| disjuncts.iter().find_map(|d| Facts::released(d, value));
        self.visit(body, |point, disjuncts| {
            let macro_use = matches!(
                point,
                Point::Inst { inst: Inst::Intrinsic { name, .. }, .. } if body.symbol(*name) == "macro"
            );
            let (span, mut used) = match point {
                Point::Inst { block, index, inst } => {
                    let span = body.spans_of(block)[index];
                    if let Some(base) = dereferenced(body, inst) {
                        let nulls = disjuncts.iter().filter(|d| facts.null(d, base) == Some(true)).count();
                        if nulls > 0
                            && !offset_of_null(body, base, inst)
                            && let Some(name) = name_of(body, base)
                        {
                            out.push(Event::NullDeref { span, name, always: nulls == disjuncts.len() });
                        }
                        if let Some((site, resource)) = released_in(disjuncts, base)
                            && let Some(name) = name_of(body, base)
                        {
                            out.push(Event::UseReleased {
                                span,
                                name,
                                released: site_span(body, site),
                                resource,
                            });
                        }
                    }
                    if let Inst::Call(call) = inst
                        && let Some(callee) = facts.callee(&call.callee)
                    {
                        let releaser = RELEASERS.iter().any(|(n, _)| *n == callee);
                        for (i, &arg) in body.list(call.args).iter().enumerate() {
                            let Some((site, resource)) = released_in(disjuncts, arg) else { continue };
                            let Some(name) = name_of(body, arg) else { continue };
                            let first = site_span(body, site);
                            if i == 0 && releaser {
                                let callee = callee.to_owned();
                                out.push(Event::ReleasedTwice { span, name, first, resource, callee });
                            } else if READERS.contains(&callee) {
                                out.push(Event::UseReleased { span, name, released: first, resource });
                            }
                        }
                    }
                    let mut used = Vec::new();
                    body.uses(inst, |v| used.push(v));
                    (span, used)
                }
                Point::End { block, term } => {
                    let span = body.block(block).term_span;
                    if let Terminator::Return(values) = term {
                        let values = body.list(*values);
                        for &value in values {
                            if let Some((site, resource)) = released_in(disjuncts, value)
                                && let Some(name) = name_of(body, value)
                            {
                                let released = site_span(body, site);
                                out.push(Event::ReturnReleased { span, name, released, resource });
                            }
                        }
                        for d in disjuncts {
                            for (value, site, resource) in leaked(facts, d, values) {
                                let carried = d
                                    .owners(pack(site, resource))
                                    .iter()
                                    .any(|o| looped.binary_search(o).is_ok());
                                if leaked_sites.contains(&site) || carried {
                                    continue;
                                }
                                let Some(name) = name_of(body, value) else { continue };
                                leaked_sites.push(site);
                                let at_end = values.is_empty() && span.end == body.span.end;
                                let allocated = site_span(body, site);
                                out.push(Event::Leak { span, name, allocated, resource, at_end });
                            }
                        }
                    }
                    let mut used = Vec::new();
                    body.term_uses(term, |v| used.push(v));
                    (span, used)
                }
            };
            used.dedup();
            if macro_use {
                // What a macro of the file as written is given is not known to be read.
                used.clear();
            }
            for value in used {
                if undefined_seen.contains(&value) {
                    continue;
                }
                let origins: Vec<ValueId> =
                    disjuncts.iter().filter_map(|d| facts.undefined(d, value)).collect();
                if origins.is_empty() {
                    continue;
                }
                undefined_seen.push(value);
                let name = origins.iter().find_map(|o| name_of(body, *o)).or_else(|| name_of(body, value));
                if let Some(name) = name {
                    out.push(Event::Undefined { span, name, always: origins.len() == disjuncts.len() });
                }
            }
        });
        out
    }
}

/// What a function's own release or allocation depends on: that a function of the project
/// releases its argument, or returns a new allocation.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Needed {
    /// The function of the call with this site releases the argument at this position.
    Released { site: u32, arg: u16 },
    /// The function of the call with this site returns a new allocation.
    Fresh { site: u32 },
}

/// What becomes a finding once the functions of the project it names do their part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Across {
    UseAfterFree,
    DoubleFree,
    Leak,
}

/// What the analysis of [`Facts::hypothetical`] finds in a body.
#[derive(Clone, Debug, Default)]
pub(crate) struct Hypothetical {
    /// Events with what they need, where they are, and the variable.
    pub(crate) events: Vec<(Across, Vec<Needed>, Span, String)>,
    /// Parameters, by number, released on every path that returns, with what that needs.
    pub(crate) releases: Vec<(u16, Vec<Needed>)>,
    /// What returning a new allocation, or null, on every path needs; `None` if the
    /// function does not.
    pub(crate) fresh: Option<Vec<Needed>>,
}

impl<'b> Paths<'b> {
    /// Solves the analysis of [`Facts::hypothetical`] for a body; `None` if it does not
    /// finish within its limits or could find nothing.
    pub(crate) fn solve_hypothetical(body: &'b Body) -> Option<Self> {
        let facts = Facts::hypothetical(body);
        // Without a call that releases, allocates or reaches a function of the project, the
        // analysis has nothing to follow and finds nothing.
        if !facts.models.iter().any(|m| matches!(m, Model::Release(_) | Model::Allocate(_) | Model::Project))
        {
            return None;
        }
        let results = solve(&PathAnalysis { facts: &facts }, body, Limits::default());
        results.complete.then_some(Self { facts, results })
    }

    /// The events, released parameters and returned allocations of a body solved with
    /// [`Paths::solve_hypothetical`]. `params` gives the number of each parameter value.
    #[allow(clippy::too_many_lines, reason = "one pass for every kind of fact")]
    pub(crate) fn hypothetical(&self, body: &'b Body, params: &[(ValueId, u16)]) -> Hypothetical {
        let facts = &self.facts;
        let mut out = Hypothetical::default();
        let looped = loop_carried(body);
        // Per parameter: what its release needs so far, or `None` once a return does not
        // release it.
        let mut releases: Vec<Option<Vec<Needed>>> = vec![Some(Vec::new()); params.len()];
        let mut released_somewhere = vec![false; params.len()];
        let mut fresh: Option<Vec<Needed>> = Some(Vec::new());
        let mut fresh_somewhere = false;
        let mut returns = 0usize;
        let handed = |d: &Disjunct, v: ValueId| {
            d.get(v, Tag::Handed).map(|p| {
                let (site, arg) = unhand(p);
                Needed::Released { site, arg }
            })
        };
        let push = |out: &mut Hypothetical, kind: Across, needs: Vec<Needed>, span: Span, value: ValueId| {
            let Some(name) = name_of(body, value) else { return };
            if !out.events.iter().any(|e| e.0 == kind && e.2 == span) {
                out.events.push((kind, needs, span, name));
            }
        };
        self.visit(body, |point, disjuncts| match point {
            Point::Inst { block, index, inst } => {
                let span = body.spans_of(block)[index];
                if let Some(base) = dereferenced(body, inst)
                    && let Some(need) = disjuncts.iter().find_map(|d| handed(d, base))
                {
                    push(&mut out, Across::UseAfterFree, vec![need], span, base);
                }
                let Inst::Call(call) = inst else { return };
                let model = facts.models.get(call.site as usize).copied();
                let callee = facts.callee(&call.callee).unwrap_or("");
                for (i, &arg) in body.list(call.args).iter().enumerate() {
                    let need = disjuncts.iter().find_map(|d| handed(d, arg));
                    match model {
                        Some(Model::Release(Resource::Memory)) if i == 0 => {
                            if let Some(need) = need {
                                push(&mut out, Across::DoubleFree, vec![need], span, arg);
                            }
                        }
                        Some(Model::Project) => {
                            let second =
                                Needed::Released { site: call.site, arg: u16::try_from(i).unwrap_or(0) };
                            if let Some(need) = need {
                                push(&mut out, Across::DoubleFree, vec![need, second], span, arg);
                            } else if disjuncts
                                .iter()
                                .any(|d| matches!(Facts::released(d, arg), Some((_, Resource::Memory))))
                            {
                                push(&mut out, Across::DoubleFree, vec![second], span, arg);
                            }
                        }
                        _ if READERS.contains(&callee) => {
                            if let Some(need) = need {
                                push(&mut out, Across::UseAfterFree, vec![need], span, arg);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Point::End { block, term } => {
                let Terminator::Return(values) = term else { return };
                let span = body.block(block).term_span;
                let values = body.list(*values);
                returns += 1;
                for d in disjuncts {
                    for (value, site, resource) in leaked(facts, d, values) {
                        if resource != Resource::Returned {
                            continue;
                        }
                        let carried =
                            d.owners(pack(site, resource)).iter().any(|o| looped.binary_search(o).is_ok());
                        // A variable of the name of what is returned may hold it on paths
                        // the merge of disjuncts no longer tells apart.
                        let returned = name_of(body, value).is_some_and(|n| {
                            values.iter().any(|&v| name_of(body, v).as_deref() == Some(n.as_str()))
                        });
                        // The caller must know the allocation succeeded on this path, by a
                        // test or a dereference: a function that reports failure through an
                        // out-parameter returns null then, and the caller tests that instead.
                        let known =
                            d.owners(pack(site, resource)).iter().any(|o| facts.null(d, *o) == Some(false));
                        if !carried && !returned && known {
                            push(&mut out, Across::Leak, vec![Needed::Fresh { site }], span, value);
                        }
                    }
                    for (slot, (&(value, _), somewhere)) in
                        releases.iter_mut().zip(params.iter().zip(released_somewhere.iter_mut()))
                    {
                        let Some(needs) = slot else { continue };
                        if matches!(Facts::released(d, value), Some((_, Resource::Memory))) {
                            *somewhere = true;
                        } else if let Some(need) = handed(d, value) {
                            *somewhere = true;
                            if !needs.contains(&need) {
                                needs.push(need);
                            }
                        } else if facts.null(d, value) != Some(true) {
                            *slot = None;
                        }
                    }
                    if let Some(needs) = &mut fresh {
                        match values {
                            [v] if facts.null(d, *v) == Some(true) => {}
                            [v] => match d.get(*v, Tag::Owned).map(unpack) {
                                Some((_, Resource::Memory)) => fresh_somewhere = true,
                                Some((site, Resource::Returned)) => {
                                    fresh_somewhere = true;
                                    let need = Needed::Fresh { site };
                                    if !needs.contains(&need) {
                                        needs.push(need);
                                    }
                                }
                                _ => fresh = None,
                            },
                            _ => fresh = None,
                        }
                    }
                }
            }
        });
        if returns == 0 {
            return out;
        }
        for ((slot, &(_, number)), somewhere) in releases.into_iter().zip(params).zip(released_somewhere) {
            if let (Some(mut needs), true) = (slot, somewhere) {
                needs.sort_unstable();
                out.releases.push((number, needs));
            }
        }
        if fresh_somewhere {
            out.fresh = fresh.map(|mut n| {
                n.sort_unstable();
                n
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use tx0_dataflow::Conjunction;

    use super::{Disjunct, Tag, ValueId};

    const TAGS: [Tag; 5] = [Tag::Null, Tag::Truth, Tag::Undefined, Tag::Released, Tag::Owned];

    /// A disjunct from a seed, with values and payloads from a small range so that two
    /// disjuncts share facts often.
    fn disjunct(mut seed: u64) -> Disjunct {
        let mut d = Disjunct::default();
        for _ in 0..(seed % 9) {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let bits = seed >> 33;
            let tag = TAGS[usize::try_from(bits % 5).unwrap_or(0)];
            let value = ValueId(u32::try_from((bits >> 3) % 6).unwrap_or(0));
            d.set(value, tag, u32::try_from((bits >> 8) % 2).unwrap_or(0));
        }
        d
    }

    #[test]
    fn common_and_subsumes_agree_with_lookups() {
        for a in 0..300u64 {
            for b in 0..60u64 {
                let (x, y) = (disjunct(a * 7919 + 1), disjunct(b * 104_729 + 3));
                let common = x.0.iter().filter(|&&(v, t, p)| y.get(v, t) == Some(p)).copied().collect();
                assert_eq!(x.common(&y), Disjunct(common), "{x:?} {y:?}");
                let subsumes = x.0.iter().all(|&(v, t, p)| y.get(v, t) == Some(p));
                assert_eq!(x.subsumes(&y), subsumes, "{x:?} {y:?}");
            }
        }
    }
}
