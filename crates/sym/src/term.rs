//! Hash-consed, canonicalising terms.
//!
//! A term is an operation applied to argument terms, stored once per [`Terms`] arena and
//! named by a [`TermId`]. Integers are bit vectors of a fixed width from 1 to 64 bits with
//! wraparound; signedness belongs to the operations (`Slt` versus `Ult`, `SDiv` versus
//! `UDiv`), as in SMT-LIB. Constants are stored zero-extended to 64 bits.
//!
//! Construction through [`Terms::mk`] canonicalises, so that terms equal by the laws below
//! get the same id:
//!
//! - every operation on constants folds to a constant;
//! - sums are kept as a linear form: `Sub` and `Neg` become `Add` and multiplication by a
//!   constant, summands are sorted by id with the constant last, equal summands are
//!   combined, so `x - x`, `(x + 1) - 1` and `2*x - x` fold;
//! - operands of commutative operations are sorted, constants last;
//! - identities and absorbing elements disappear (`x & 0`, `x | x`, `x ^ x`, `b && true`);
//! - `Eq` moves constants of linear sides to one side, `Not` of a comparison flips it
//!   (`!(a < b)` is `b <= a`), double negation cancels.
//!
//! Division and remainder by zero and shifts by the width or more follow SMT-LIB, so that
//! every term has a value; an analysis reports such operations before relying on it.

use std::fmt;

use crate::arena::Arena;
use crate::intern::{Hasher, Intern};

/// A term in a [`Terms`] arena.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TermId(u32);

impl TermId {
    /// The dense index of the term, usable to index side tables.
    #[must_use]
    #[inline]
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    #[must_use]
    #[inline]
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    pub(crate) const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

/// The sort of a term.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Sort {
    Bool,
    /// A bit vector of 1 to 64 bits.
    Int(u8),
    /// A reference; the only constant is null, which is 0.
    Ref,
}

impl Sort {
    /// Bits of a value: 1 for booleans, 64 for references.
    #[must_use]
    pub const fn width(self) -> u32 {
        match self {
            Self::Bool => 1,
            Self::Int(w) => w as u32,
            Self::Ref => 64,
        }
    }

    /// The mask of a value's bits.
    #[must_use]
    pub const fn mask(self) -> u64 {
        mask(self.width())
    }
}

/// The mask of the low `width` bits, for `width` from 1 to 64.
#[must_use]
#[inline]
pub const fn mask(width: u32) -> u64 {
    if width >= 64 { u64::MAX } else { (1 << width) - 1 }
}

/// An operation. Leaves carry their sort; casts and `Len` carry the result width.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Op {
    /// A constant, zero-extended.
    Const(Sort, u64),
    /// A variable named by the caller: an SSA value, an access path, a parameter.
    Var(Sort, u32),
    /// An uninterpreted function named by the caller, for pure calls.
    App(Sort, u32),
    Add,
    Sub,
    Mul,
    Neg,
    UDiv,
    SDiv,
    URem,
    SRem,
    BitAnd,
    BitOr,
    BitXor,
    BitNot,
    Shl,
    LShr,
    AShr,
    /// Zero extension to the given width.
    ZExt(u8),
    /// Sign extension to the given width.
    SExt(u8),
    /// Truncation to the given width.
    Trunc(u8),
    /// The length of a value, a non-negative signed integer of the given width.
    Len(u8),
    Eq,
    Ult,
    Ule,
    Slt,
    Sle,
    Not,
    And,
    Or,
}

impl Op {
    /// Whether the operation is commutative.
    #[must_use]
    pub const fn is_commutative(self) -> bool {
        matches!(
            self,
            Self::Add
                | Self::Mul
                | Self::BitAnd
                | Self::BitOr
                | Self::BitXor
                | Self::Eq
                | Self::And
                | Self::Or
        )
    }

    /// Whether the term's value is fixed by its arguments' values alone, so that the solver
    /// can compute it. Variables, uninterpreted applications and lengths are not.
    #[must_use]
    pub const fn is_interpreted(self) -> bool {
        !matches!(self, Self::Var(..) | Self::App(..) | Self::Len(_))
    }
}

#[derive(Clone, Copy)]
struct Node {
    op: Op,
    sort: Sort,
    args_start: u32,
    args_len: u32,
}

/// An arena of hash-consed terms.
pub struct Terms {
    nodes: Arena<Node>,
    args: Vec<TermId>,
    table: Intern,
    pub(crate) scratch: Vec<(TermId, u64)>,
}

impl Default for Terms {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Terms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Terms").field("len", &self.nodes.len()).finish_non_exhaustive()
    }
}

impl Terms {
    #[must_use]
    pub fn new() -> Self {
        Self { nodes: Arena::new(), args: Vec::new(), table: Intern::default(), scratch: Vec::new() }
    }

    /// Drops every term and keeps the allocations.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.args.clear();
        self.table.clear();
        self.scratch.clear();
    }

    /// Number of distinct terms.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Bytes reserved by the arena, its argument store and its table.
    #[must_use]
    pub fn reserved_bytes(&self) -> usize {
        self.nodes.reserved_bytes()
            + self.args.capacity() * size_of::<TermId>()
            + self.table.reserved_bytes()
            + self.scratch.capacity() * size_of::<(TermId, u64)>()
    }

    #[must_use]
    #[inline]
    pub fn op(&self, t: TermId) -> Op {
        self.nodes.get(t.0).op
    }

    #[must_use]
    #[inline]
    pub fn sort(&self, t: TermId) -> Sort {
        self.nodes.get(t.0).sort
    }

    #[must_use]
    #[inline]
    pub fn args(&self, t: TermId) -> &[TermId] {
        let node = self.nodes.get(t.0);
        &self.args[node.args_start as usize..(node.args_start + node.args_len) as usize]
    }

    /// The term with dense index `index`, for walking every term of the arena.
    ///
    /// # Panics
    ///
    /// When `index` is not below [`Terms::len`].
    #[must_use]
    pub fn term_at(&self, index: usize) -> TermId {
        assert!(index < self.nodes.len(), "term index out of range");
        TermId(u32::try_from(index).unwrap_or(u32::MAX))
    }

    /// The value of a constant term.
    #[must_use]
    #[inline]
    pub fn as_const(&self, t: TermId) -> Option<u64> {
        match self.op(t) {
            Op::Const(_, v) => Some(v),
            _ => None,
        }
    }

    /// The canonical term for `op` applied to `args`.
    ///
    /// # Panics
    ///
    /// When the number or sorts of the arguments do not fit the operation, or a width is
    /// outside 1 to 64.
    pub fn mk(&mut self, op: Op, args: &[TermId]) -> TermId {
        let sort = self.sort_of(op, args);
        self.canonical(op, sort, args)
    }

    /// The term as is, without canonicalisation; `sort` is already checked.
    pub(crate) fn intern(&mut self, op: Op, sort: Sort, args: &[TermId]) -> TermId {
        let mut h = Hasher::new(0x7430_7379_6d00).add(op_word(op)).add(sort_word(sort));
        for a in args {
            h = h.add(u64::from(a.0));
        }
        let found = {
            let (nodes, store) = (&self.nodes, &self.args);
            self.table.find(h.finish(), |id| {
                let n = nodes.get(id);
                n.op == op
                    && n.sort == sort
                    && store[n.args_start as usize..(n.args_start + n.args_len) as usize] == *args
            })
        };
        let id = match found {
            Ok(id) => id,
            Err(vacant) => {
                let args_start = u32::try_from(self.args.len()).expect("fewer than 2^32 arguments");
                self.args.extend_from_slice(args);
                let args_len = u32::try_from(args.len()).expect("fewer than 2^32 arguments");
                let id = self.nodes.alloc(Node { op, sort, args_start, args_len });
                self.table.insert(vacant, id);
                id
            }
        };
        TermId(id)
    }

    fn sort_of(&self, op: Op, args: &[TermId]) -> Sort {
        let arity = |n: usize| assert_eq!(args.len(), n, "{op:?} takes {n} arguments");
        let int = |t: TermId| match self.sort(t) {
            Sort::Int(w) => w,
            other => panic!("{op:?} needs integer arguments, got {other:?}"),
        };
        let same_int = || {
            arity(2);
            let w = int(args[0]);
            assert_eq!(w, int(args[1]), "{op:?} needs arguments of one width");
            Sort::Int(w)
        };
        let width = |w: u8| assert!((1..=64).contains(&w), "widths are 1 to 64 bits, got {w}");
        match op {
            Op::Const(sort, _) | Op::Var(sort, _) => {
                arity(0);
                if let Sort::Int(w) = sort {
                    width(w);
                }
                sort
            }
            Op::App(sort, _) => {
                if let Sort::Int(w) = sort {
                    width(w);
                }
                sort
            }
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::UDiv
            | Op::SDiv
            | Op::URem
            | Op::SRem
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::Shl
            | Op::LShr
            | Op::AShr => same_int(),
            Op::Neg | Op::BitNot => {
                arity(1);
                Sort::Int(int(args[0]))
            }
            Op::ZExt(w) | Op::SExt(w) => {
                arity(1);
                width(w);
                assert!(w >= int(args[0]), "{op:?} cannot narrow");
                Sort::Int(w)
            }
            Op::Trunc(w) => {
                arity(1);
                width(w);
                assert!(w <= int(args[0]), "{op:?} cannot widen");
                Sort::Int(w)
            }
            Op::Len(w) => {
                arity(1);
                width(w);
                Sort::Int(w)
            }
            Op::Eq => {
                arity(2);
                assert_eq!(self.sort(args[0]), self.sort(args[1]), "Eq needs arguments of one sort");
                Sort::Bool
            }
            Op::Ult | Op::Ule | Op::Slt | Op::Sle => {
                let _ = same_int();
                Sort::Bool
            }
            Op::Not => {
                arity(1);
                assert_eq!(self.sort(args[0]), Sort::Bool, "Not needs a boolean");
                Sort::Bool
            }
            Op::And | Op::Or => {
                arity(2);
                assert!(args.iter().all(|&a| self.sort(a) == Sort::Bool), "{op:?} needs booleans");
                Sort::Bool
            }
        }
    }

    // Constructors.

    pub fn konst(&mut self, sort: Sort, value: u64) -> TermId {
        self.mk(Op::Const(sort, value & sort.mask()), &[])
    }

    /// An integer constant of `width` bits from a signed value, wrapped.
    pub fn int(&mut self, width: u8, value: i64) -> TermId {
        #[allow(clippy::cast_sign_loss)]
        self.konst(Sort::Int(width), value as u64)
    }

    pub fn boolean(&mut self, value: bool) -> TermId {
        self.konst(Sort::Bool, u64::from(value))
    }

    pub fn tru(&mut self) -> TermId {
        self.boolean(true)
    }

    pub fn fals(&mut self) -> TermId {
        self.boolean(false)
    }

    pub fn null(&mut self) -> TermId {
        self.konst(Sort::Ref, 0)
    }

    pub fn var(&mut self, sort: Sort, name: u32) -> TermId {
        self.mk(Op::Var(sort, name), &[])
    }

    pub fn app(&mut self, sort: Sort, function: u32, args: &[TermId]) -> TermId {
        self.mk(Op::App(sort, function), args)
    }

    pub fn len_of(&mut self, width: u8, t: TermId) -> TermId {
        self.mk(Op::Len(width), &[t])
    }

    pub fn add(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Add, &[a, b])
    }

    pub fn sub(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Sub, &[a, b])
    }

    pub fn mul(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Mul, &[a, b])
    }

    pub fn neg(&mut self, a: TermId) -> TermId {
        self.mk(Op::Neg, &[a])
    }

    pub fn eq(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Eq, &[a, b])
    }

    pub fn ne(&mut self, a: TermId, b: TermId) -> TermId {
        let e = self.eq(a, b);
        self.not(e)
    }

    pub fn ult(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Ult, &[a, b])
    }

    pub fn ule(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Ule, &[a, b])
    }

    pub fn slt(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Slt, &[a, b])
    }

    pub fn sle(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Sle, &[a, b])
    }

    pub fn not(&mut self, a: TermId) -> TermId {
        self.mk(Op::Not, &[a])
    }

    pub fn and(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::And, &[a, b])
    }

    pub fn or(&mut self, a: TermId, b: TermId) -> TermId {
        self.mk(Op::Or, &[a, b])
    }

    /// The value of `t` with leaves (variables, applications, lengths) valued by `leaf`.
    /// Values are zero-extended to 64 bits; booleans are 0 or 1. Each distinct subterm is
    /// evaluated once, without recursion, so deep and shared terms cost their size.
    pub fn eval(&self, t: TermId, leaf: &mut impl FnMut(TermId) -> u64) -> u64 {
        let mut done: std::collections::HashMap<TermId, u64> = std::collections::HashMap::new();
        let mut stack = vec![(t, false)];
        while let Some((u, expanded)) = stack.pop() {
            if done.contains_key(&u) {
                continue;
            }
            let node = *self.nodes.get(u.0);
            if !node.op.is_interpreted() {
                done.insert(u, leaf(u) & node.sort.mask());
                continue;
            }
            let args = self.args(u);
            if !expanded {
                stack.push((u, true));
                stack.extend(args.iter().map(|&a| (a, false)));
                continue;
            }
            let x = args.first().map_or(0, |a| done[a]);
            let y = args.get(1).map_or(0, |a| done[a]);
            let arg_sort = args.first().map_or(node.sort, |&a| self.sort(a));
            done.insert(u, apply(node.op, node.sort, arg_sort, x, y));
        }
        done[&t]
    }

    /// The term in SMT-LIB syntax, with variables named `v<name>_<sort>` and applications
    /// `f<name>_<sort>`.
    #[must_use]
    pub fn display(&self, t: TermId) -> String {
        let mut out = String::new();
        self.write(t, &mut out);
        out
    }

    fn write(&self, t: TermId, out: &mut String) {
        crate::solve::smtlib::write_term(self, t, out);
    }
}

fn op_word(op: Op) -> u64 {
    // The discriminant and the payload, mixed; collisions only cost a comparison.
    let (tag, payload): (u64, u64) = match op {
        Op::Const(s, v) => (1, v ^ sort_word(s).rotate_left(56)),
        Op::Var(s, n) => (2, u64::from(n) ^ sort_word(s).rotate_left(56)),
        Op::App(s, n) => (3, u64::from(n) ^ sort_word(s).rotate_left(56)),
        Op::ZExt(w) => (4, u64::from(w)),
        Op::SExt(w) => (5, u64::from(w)),
        Op::Trunc(w) => (6, u64::from(w)),
        Op::Len(w) => (7, u64::from(w)),
        other => (8 + other_tag(other), 0),
    };
    tag.rotate_left(58) ^ payload
}

fn other_tag(op: Op) -> u64 {
    match op {
        Op::Add => 0,
        Op::Sub => 1,
        Op::Mul => 2,
        Op::Neg => 3,
        Op::UDiv => 4,
        Op::SDiv => 5,
        Op::URem => 6,
        Op::SRem => 7,
        Op::BitAnd => 8,
        Op::BitOr => 9,
        Op::BitXor => 10,
        Op::BitNot => 11,
        Op::Shl => 12,
        Op::LShr => 13,
        Op::AShr => 14,
        Op::Eq => 15,
        Op::Ult => 16,
        Op::Ule => 17,
        Op::Slt => 18,
        Op::Sle => 19,
        Op::Not => 20,
        Op::And => 21,
        _ => 22,
    }
}

fn sort_word(sort: Sort) -> u64 {
    match sort {
        Sort::Bool => 1,
        Sort::Int(w) => 2 | (u64::from(w) << 8),
        Sort::Ref => 3,
    }
}

/// Sign-extends the low `width` bits of `v` to an `i64`.
#[must_use]
#[inline]
pub const fn signed(v: u64, width: u32) -> i64 {
    let shift = 64 - width;
    #[allow(clippy::cast_possible_wrap)]
    let s = ((v << shift) as i64) >> shift;
    s
}

/// The value of an interpreted operation on argument values. `arg` is the sort of the
/// first argument, `sort` the result's.
///
/// # Panics
///
/// When `op` is not interpreted (see [`Op::is_interpreted`]).
#[must_use]
pub fn apply(op: Op, sort: Sort, arg: Sort, a: u64, b: u64) -> u64 {
    let w = arg.width();
    let m = arg.mask();
    let bool = u64::from;
    let r = match op {
        Op::Const(_, v) => v,
        Op::Add => a.wrapping_add(b),
        Op::Sub => a.wrapping_sub(b),
        Op::Mul => a.wrapping_mul(b),
        Op::Neg => a.wrapping_neg(),
        Op::UDiv => a.checked_div(b).unwrap_or(m),
        Op::URem => a.checked_rem(b).unwrap_or(a),
        Op::SDiv => {
            let (x, y) = (i128::from(signed(a, w)), i128::from(signed(b, w)));
            if y == 0 {
                if x < 0 { 1 } else { m }
            } else {
                #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                let q = (x / y) as u64;
                q
            }
        }
        Op::SRem => {
            let (x, y) = (i128::from(signed(a, w)), i128::from(signed(b, w)));
            if y == 0 {
                a
            } else {
                #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                let r = (x % y) as u64;
                r
            }
        }
        Op::BitAnd => a & b,
        Op::BitOr => a | b,
        Op::BitXor => a ^ b,
        Op::BitNot => !a,
        Op::Shl => {
            if b >= u64::from(w) {
                0
            } else {
                a << b
            }
        }
        Op::LShr => {
            if b >= u64::from(w) {
                0
            } else {
                a >> b
            }
        }
        Op::AShr => {
            let s = signed(a, w);
            #[allow(clippy::cast_sign_loss)]
            let r = if b >= u64::from(w) { (s >> 63) as u64 } else { (s >> b) as u64 };
            r
        }
        Op::ZExt(_) | Op::Trunc(_) => a,
        #[allow(clippy::cast_sign_loss)]
        Op::SExt(_) => signed(a, w) as u64,
        Op::Eq => bool(a == b),
        Op::Ult => bool(a < b),
        Op::Ule => bool(a <= b),
        Op::Slt => bool(signed(a, w) < signed(b, w)),
        Op::Sle => bool(signed(a, w) <= signed(b, w)),
        Op::Not => bool(a == 0),
        Op::And => bool(a != 0 && b != 0),
        Op::Or => bool(a != 0 || b != 0),
        Op::Var(..) | Op::App(..) | Op::Len(_) => panic!("{op:?} is not interpreted"),
    };
    r & sort.mask()
}
