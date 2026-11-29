//! Canonicalisation of terms at construction.
//!
//! Every rule here is an identity of bit-vector arithmetic of the term's width, so a
//! rewritten term has the same value as the one asked for under every valuation of the
//! leaves; the property tests check that by evaluation.

use crate::term::{Op, Sort, TermId, Terms, apply, mask};

/// Sums with more summands than this are kept as they are built, so that building a long
/// sum one summand at a time stays linear.
const MAX_SUMMANDS: usize = 8;

impl Terms {
    pub(crate) fn canonical(&mut self, op: Op, sort: Sort, args: &[TermId]) -> TermId {
        if op.is_interpreted() && !args.is_empty() && args.iter().all(|&a| self.as_const(a).is_some()) {
            let a = self.as_const(args[0]).unwrap_or(0);
            let b = args.get(1).and_then(|&t| self.as_const(t)).unwrap_or(0);
            let arg = self.sort(args[0]);
            return self.konst_raw(sort, apply(op, sort, arg, a, b));
        }
        let w = sort.width();
        let m = mask(w);
        match op {
            Op::Add | Op::Sub | Op::Neg => self.linear(op, sort, args),
            Op::Mul => {
                if self.as_const(args[0]).is_some() || self.as_const(args[1]).is_some() {
                    self.linear(op, sort, args)
                } else {
                    let (a, b) = self.ordered(args[0], args[1]);
                    self.intern(op, sort, &[a, b])
                }
            }
            Op::BitAnd | Op::BitOr | Op::BitXor => self.bitwise(op, sort, args[0], args[1]),
            Op::BitNot => {
                if let Op::BitNot = self.op(args[0]) {
                    return self.args(args[0])[0];
                }
                self.intern(op, sort, args)
            }
            Op::Shl | Op::LShr | Op::AShr => match self.as_const(args[1]) {
                Some(0) => args[0],
                Some(c) if c >= u64::from(w) && op != Op::AShr => self.konst_raw(sort, 0),
                // A left shift by a constant is a multiplication, which joins linear forms.
                Some(c) if op == Op::Shl => {
                    let k = self.konst_raw(sort, (1u64 << c) & m);
                    self.canonical(Op::Mul, sort, &[args[0], k])
                }
                _ => self.intern(op, sort, args),
            },
            Op::UDiv | Op::SDiv => match self.as_const(args[1]) {
                Some(1) => args[0],
                _ => self.intern(op, sort, args),
            },
            Op::URem | Op::SRem => match self.as_const(args[1]) {
                Some(1) => self.konst_raw(sort, 0),
                _ => self.intern(op, sort, args),
            },
            Op::ZExt(_) | Op::SExt(_) | Op::Trunc(_) => self.cast(op, sort, args[0]),
            Op::Eq => self.equality(args[0], args[1]),
            Op::Ult | Op::Ule | Op::Slt | Op::Sle => self.comparison(op, args[0], args[1]),
            Op::Not => self.negation(args[0]),
            Op::And | Op::Or => self.connective(op, args[0], args[1]),
            Op::Const(..) | Op::Var(..) | Op::App(..) | Op::Len(_) => self.intern(op, sort, args),
        }
    }

    fn konst_raw(&mut self, sort: Sort, value: u64) -> TermId {
        self.intern(Op::Const(sort, value & sort.mask()), sort, &[])
    }

    /// The two terms in canonical order: by id, constants last.
    fn ordered(&self, a: TermId, b: TermId) -> (TermId, TermId) {
        let key = |t: TermId| (self.as_const(t).is_some(), t);
        if key(a) <= key(b) { (a, b) } else { (b, a) }
    }

    /// Collects `coef * t` into `out` as summands and a constant; false when the sum has
    /// more than `MAX_SUMMANDS` summands.
    fn collect(&self, t: TermId, coef: u64, out: &mut Vec<(TermId, u64)>, konst: &mut u64) -> bool {
        if let Some(c) = self.as_const(t) {
            *konst = konst.wrapping_add(coef.wrapping_mul(c));
            return true;
        }
        match self.op(t) {
            Op::Add => {
                let [a, b] = [self.args(t)[0], self.args(t)[1]];
                self.collect(a, coef, out, konst) && self.collect(b, coef, out, konst)
            }
            Op::Mul => {
                let [a, b] = [self.args(t)[0], self.args(t)[1]];
                match (self.as_const(a), self.as_const(b)) {
                    (_, Some(c)) => self.collect(a, coef.wrapping_mul(c), out, konst),
                    (Some(c), _) => self.collect(b, coef.wrapping_mul(c), out, konst),
                    _ => {
                        out.push((t, coef));
                        out.len() <= MAX_SUMMANDS
                    }
                }
            }
            _ => {
                out.push((t, coef));
                out.len() <= MAX_SUMMANDS
            }
        }
    }

    /// A sum, difference, negation or multiplication by a constant as a linear form:
    /// summands sorted by id, equal summands combined, the constant last.
    fn linear(&mut self, op: Op, sort: Sort, args: &[TermId]) -> TermId {
        let m = sort.mask();
        // The common `x + k` and `x + y` of two atoms of a sum: already linear forms.
        if op == Op::Add {
            let atom = |t: TermId| !matches!(self.op(t), Op::Add | Op::Mul | Op::Const(..));
            let (a, b) = self.ordered(args[0], args[1]);
            match self.as_const(b) {
                Some(0) => return a,
                Some(_) if atom(a) => return self.intern(Op::Add, sort, &[a, b]),
                None if atom(a) && atom(b) && a != b => return self.intern(Op::Add, sort, &[a, b]),
                _ => {}
            }
        }
        let mut out = std::mem::take(&mut self.scratch);
        out.clear();
        let mut konst = 0u64;
        let neg1 = m;
        let fits = match op {
            Op::Add => {
                self.collect(args[0], 1, &mut out, &mut konst)
                    && self.collect(args[1], 1, &mut out, &mut konst)
            }
            Op::Sub => {
                self.collect(args[0], 1, &mut out, &mut konst)
                    && self.collect(args[1], neg1, &mut out, &mut konst)
            }
            Op::Neg => self.collect(args[0], neg1, &mut out, &mut konst),
            _ => {
                // A multiplication with at least one constant argument.
                let (t, c) = match (self.as_const(args[0]), self.as_const(args[1])) {
                    (_, Some(c)) => (args[0], c),
                    (Some(c), _) => (args[1], c),
                    _ => unreachable!("linear multiplications have a constant"),
                };
                self.collect(t, c, &mut out, &mut konst)
            }
        };
        if !fits {
            out.clear();
            self.scratch = out;
            return self.plain_linear(op, sort, args);
        }
        combine(&mut out, m);
        let mut acc: Option<TermId> = None;
        for &(t, c) in &out {
            let summand = if c & m == 1 {
                t
            } else {
                let k = self.konst_raw(sort, c);
                self.intern(Op::Mul, sort, &[t, k])
            };
            acc = Some(match acc {
                None => summand,
                Some(a) => self.intern(Op::Add, sort, &[a, summand]),
            });
        }
        out.clear();
        self.scratch = out;
        let konst = konst & m;
        match acc {
            None => self.konst_raw(sort, konst),
            Some(a) if konst == 0 => a,
            Some(a) => {
                let k = self.konst_raw(sort, konst);
                self.intern(Op::Add, sort, &[a, k])
            }
        }
    }

    /// A linear operation over too many summands: only operand order is canonical.
    fn plain_linear(&mut self, op: Op, sort: Sort, args: &[TermId]) -> TermId {
        let m = sort.mask();
        match op {
            Op::Add | Op::Mul => {
                let (a, b) = self.ordered(args[0], args[1]);
                self.intern(op, sort, &[a, b])
            }
            Op::Sub => {
                let k = self.konst_raw(sort, m);
                let nb = self.intern(Op::Mul, sort, &[args[1], k]);
                let (a, b) = self.ordered(args[0], nb);
                self.intern(Op::Add, sort, &[a, b])
            }
            _ => {
                let k = self.konst_raw(sort, m);
                self.intern(Op::Mul, sort, &[args[0], k])
            }
        }
    }

    fn bitwise(&mut self, op: Op, sort: Sort, a: TermId, b: TermId) -> TermId {
        let m = sort.mask();
        let (a, b) = self.ordered(a, b);
        if a == b {
            return if op == Op::BitXor { self.konst_raw(sort, 0) } else { a };
        }
        let complementary = |terms: &Self, x: TermId, y: TermId| {
            terms.op(x) == Op::BitNot && terms.args(x)[0] == y
                || terms.op(y) == Op::BitNot && terms.args(y)[0] == x
        };
        if complementary(self, a, b) {
            return match op {
                Op::BitAnd => self.konst_raw(sort, 0),
                _ => self.konst_raw(sort, m),
            };
        }
        match (op, self.as_const(b)) {
            (Op::BitAnd, Some(0)) => self.konst_raw(sort, 0),
            (Op::BitAnd, Some(c)) if c == m => a,
            (Op::BitOr | Op::BitXor, Some(0)) => a,
            (Op::BitOr, Some(c)) if c == m => self.konst_raw(sort, m),
            (Op::BitXor, Some(c)) if c == m => self.canonical(Op::BitNot, sort, &[a]),
            _ => self.intern(op, sort, &[a, b]),
        }
    }

    fn cast(&mut self, op: Op, sort: Sort, a: TermId) -> TermId {
        let from = self.sort(a).width();
        let to = sort.width();
        if from == to {
            return a;
        }
        let inner = self.op(a);
        match (op, inner) {
            // Extending an extension of the same kind is one extension, and truncating a
            // truncation is one truncation.
            (Op::ZExt(_), Op::ZExt(_)) | (Op::SExt(_), Op::SExt(_)) | (Op::Trunc(_), Op::Trunc(_)) => {
                let x = self.args(a)[0];
                self.canonical(op, sort, &[x])
            }
            // A zero extension of an extended value is one too: its top bit is zero
            // after a zero extension.
            (Op::SExt(_), Op::ZExt(_)) => {
                let x = self.args(a)[0];
                self.canonical(Op::ZExt(sort_width(sort)), sort, &[x])
            }
            // Truncating an extension back to at most the original width.
            (Op::Trunc(to_width), Op::ZExt(_) | Op::SExt(_)) => {
                let x = self.args(a)[0];
                let orig = self.sort(x).width();
                match to.cmp(&orig) {
                    std::cmp::Ordering::Equal => x,
                    std::cmp::Ordering::Less => self.canonical(op, sort, &[x]),
                    // Still an extension, of the same kind, now to the truncated width.
                    std::cmp::Ordering::Greater => {
                        let ext =
                            if let Op::ZExt(_) = inner { Op::ZExt(to_width) } else { Op::SExt(to_width) };
                        self.canonical(ext, sort, &[x])
                    }
                }
            }
            _ => self.intern(op, sort, &[a]),
        }
    }

    /// The constant part of a linear term and the rest, if any.
    fn split_constant(&mut self, t: TermId) -> (Option<TermId>, u64) {
        if let Some(c) = self.as_const(t) {
            return (None, c);
        }
        if self.op(t) == Op::Add {
            let [a, b] = [self.args(t)[0], self.args(t)[1]];
            if let Some(c) = self.as_const(b) {
                return (Some(a), c);
            }
        }
        (Some(t), 0)
    }

    fn equality(&mut self, a: TermId, b: TermId) -> TermId {
        if a == b {
            return self.konst_raw(Sort::Bool, 1);
        }
        let sort = self.sort(a);
        match sort {
            Sort::Bool => {
                let (a, b) = self.ordered(a, b);
                match self.as_const(b) {
                    Some(1) => a,
                    Some(_) => self.negation(a),
                    None => self.intern(Op::Eq, Sort::Bool, &[a, b]),
                }
            }
            Sort::Ref => {
                let (a, b) = self.ordered(a, b);
                self.intern(Op::Eq, Sort::Bool, &[a, b])
            }
            Sort::Int(_) => {
                if let Some(t) = self.linear_equality(sort, a, b) {
                    return t;
                }
                let m = sort.mask();
                let (x, cx) = self.split_constant(a);
                let (y, cy) = self.split_constant(b);
                match (x, y) {
                    (None, None) => self.konst_raw(Sort::Bool, u64::from(cx == cy)),
                    (Some(x), None) => {
                        let k = self.konst_raw(sort, cy.wrapping_sub(cx) & m);
                        self.intern(Op::Eq, Sort::Bool, &[x, k])
                    }
                    (None, Some(y)) => {
                        let k = self.konst_raw(sort, cx.wrapping_sub(cy) & m);
                        self.intern(Op::Eq, Sort::Bool, &[y, k])
                    }
                    (Some(x), Some(y)) if x == y => self.konst_raw(Sort::Bool, u64::from(cx & m == cy & m)),
                    (Some(x), Some(y)) => {
                        // The constant goes to the side with the larger id.
                        let (lo, hi, k) =
                            if x < y { (x, y, cy.wrapping_sub(cx)) } else { (y, x, cx.wrapping_sub(cy)) };
                        let hi = if k & m == 0 {
                            hi
                        } else {
                            let kk = self.konst_raw(sort, k);
                            self.canonical(Op::Add, sort, &[hi, kk])
                        };
                        let (p, q) = self.ordered(lo, hi);
                        self.intern(Op::Eq, Sort::Bool, &[p, q])
                    }
                }
            }
        }
    }

    /// `a == b` when `a - b` is a constant, one term or the difference of two terms plus
    /// a constant: then it is `x == k` or `x + k == y`, with the constant on the side of
    /// the term with the larger id.
    fn linear_equality(&mut self, sort: Sort, a: TermId, b: TermId) -> Option<TermId> {
        let m = sort.mask();
        let mut out = std::mem::take(&mut self.scratch);
        out.clear();
        let mut k = 0u64;
        let fits = self.collect(a, 1, &mut out, &mut k) && self.collect(b, m, &mut out, &mut k);
        if fits {
            combine(&mut out, m);
        }
        let k = k & m;
        let shape: Option<Shape> = if fits {
            match out.as_slice() {
                [] => Some((None, None, k)),
                // t + k == 0 and -t + k == 0.
                &[(t, 1)] => Some((None, Some(t), k.wrapping_neg() & m)),
                &[(t, c)] if c == m => Some((None, Some(t), k)),
                // p - q + k == 0: p + k == q.
                &[(p, 1), (q, c)] if c == m => Some((Some((p, q)), None, k)),
                &[(p, c), (q, 1)] if c == m => Some((Some((q, p)), None, k)),
                _ => None,
            }
        } else {
            None
        };
        out.clear();
        self.scratch = out;
        match shape? {
            (None, None, k) => Some(self.konst_raw(Sort::Bool, u64::from(k == 0))),
            (None, Some(t), v) => {
                let c = self.konst_raw(sort, v);
                Some(self.intern(Op::Eq, Sort::Bool, &[t, c]))
            }
            (Some((x, y)), None, k) => {
                // x + k == y.
                let (hi, lo, k) = if x > y { (x, y, k) } else { (y, x, k.wrapping_neg() & m) };
                let hi = if k == 0 {
                    hi
                } else {
                    let c = self.konst_raw(sort, k);
                    self.canonical(Op::Add, sort, &[hi, c])
                };
                let (p, q) = self.ordered(lo, hi);
                Some(self.intern(Op::Eq, Sort::Bool, &[p, q]))
            }
            (Some(_), Some(_), _) => None,
        }
    }

    fn comparison(&mut self, op: Op, a: TermId, b: TermId) -> TermId {
        let sort = self.sort(a);
        let w = sort.width();
        let m = sort.mask();
        let strict = matches!(op, Op::Ult | Op::Slt);
        if a == b {
            return self.konst_raw(Sort::Bool, u64::from(!strict));
        }
        let unsigned = matches!(op, Op::Ult | Op::Ule);
        let (min, max) = if unsigned { (0, m) } else { (1u64 << (w - 1), m >> 1) };
        let ca = self.as_const(a);
        let cb = self.as_const(b);
        let t = self.konst_raw(Sort::Bool, 1);
        let f = self.konst_raw(Sort::Bool, 0);
        match (strict, ca, cb) {
            // Nothing is below the minimum or above the maximum.
            (true, _, Some(c)) if c == min => return f,
            (true, Some(c), _) if c == max => return f,
            (false, Some(c), _) if c == min => return t,
            (false, _, Some(c)) if c == max => return t,
            // At most the minimum is the minimum; above the maximum is nothing.
            (false, _, Some(c)) if c == min => {
                let k = self.konst_raw(sort, min);
                return self.equality(a, k);
            }
            (false, Some(c), _) if c == max => {
                let k = self.konst_raw(sort, max);
                return self.equality(b, k);
            }
            (true, Some(c), _) if c == min => {
                let k = self.konst_raw(sort, min);
                let e = self.equality(b, k);
                return self.negation(e);
            }
            (true, _, Some(c)) if c == max => {
                let k = self.konst_raw(sort, max);
                let e = self.equality(a, k);
                return self.negation(e);
            }
            _ => {}
        }
        self.intern(op, Sort::Bool, &[a, b])
    }

    fn negation(&mut self, a: TermId) -> TermId {
        if let Some(c) = self.as_const(a) {
            return self.konst_raw(Sort::Bool, u64::from(c == 0));
        }
        let args = self.args(a);
        match self.op(a) {
            Op::Not => args[0],
            Op::Ult => {
                let [x, y] = [args[0], args[1]];
                self.comparison(Op::Ule, y, x)
            }
            Op::Ule => {
                let [x, y] = [args[0], args[1]];
                self.comparison(Op::Ult, y, x)
            }
            Op::Slt => {
                let [x, y] = [args[0], args[1]];
                self.comparison(Op::Sle, y, x)
            }
            Op::Sle => {
                let [x, y] = [args[0], args[1]];
                self.comparison(Op::Slt, y, x)
            }
            _ => self.intern(Op::Not, Sort::Bool, &[a]),
        }
    }

    fn connective(&mut self, op: Op, a: TermId, b: TermId) -> TermId {
        let (a, b) = self.ordered(a, b);
        // The absorbing constant of the connective: false for `And`, true for `Or`.
        let absorbing = u64::from(op == Op::Or);
        if let Some(c) = self.as_const(b) {
            return if c == absorbing { b } else { a };
        }
        if a == b {
            return a;
        }
        let complementary = |terms: &Self, x: TermId, y: TermId| {
            terms.op(x) == Op::Not && terms.args(x)[0] == y || terms.op(y) == Op::Not && terms.args(y)[0] == x
        };
        if complementary(self, a, b) {
            return self.konst_raw(Sort::Bool, absorbing);
        }
        self.intern(op, Sort::Bool, &[a, b])
    }
}

/// The shape of a linear equality: `x + k == y`, `t == k`, or a constant.
type Shape = (Option<(TermId, TermId)>, Option<TermId>, u64);

/// Sorts summands by term, adds the coefficients of equal ones and drops zero ones.
fn combine(out: &mut Vec<(TermId, u64)>, m: u64) {
    out.sort_unstable_by_key(|&(t, _)| t);
    let mut n = 0;
    for i in 0..out.len() {
        let (t, c) = out[i];
        if n > 0 && out[n - 1].0 == t {
            out[n - 1].1 = out[n - 1].1.wrapping_add(c);
        } else {
            out[n] = (t, c);
            n += 1;
        }
    }
    out.truncate(n);
    out.retain_mut(|(_, c)| {
        *c &= m;
        *c != 0
    });
}

fn sort_width(sort: Sort) -> u8 {
    match sort {
        Sort::Int(w) => w,
        Sort::Bool => 1,
        Sort::Ref => 64,
    }
}
