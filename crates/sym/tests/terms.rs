//! Terms: canonicalisation preserves values, equal terms are equal ids, and building
//! terms stops allocating once the arena has grown.

#![allow(clippy::many_single_char_names)]

use tx0_sym::term::{apply, mask};
use tx0_sym::{Op, Sort, TermId, Terms};
use tx0_testkit::{Gen, check, for_each_seed};

#[global_allocator]
static COUNTING: tx0_sys::counting::Counting = tx0_sys::counting::Counting::new();

/// An expression tree as asked for, before canonicalisation.
#[derive(Clone, Debug)]
enum Expr {
    Var(Sort, u32),
    Const(Sort, u64),
    App(Op, Sort, Vec<Expr>),
}

const INT_OPS: [Op; 15] = [
    Op::Add,
    Op::Sub,
    Op::Mul,
    Op::Neg,
    Op::UDiv,
    Op::SDiv,
    Op::URem,
    Op::SRem,
    Op::BitAnd,
    Op::BitOr,
    Op::BitXor,
    Op::BitNot,
    Op::Shl,
    Op::LShr,
    Op::AShr,
];

fn int_expr(g: &mut Gen, w: u8, depth: u32) -> Expr {
    let sort = Sort::Int(w);
    if depth == 0 || g.ratio(1, 4) {
        return if g.bool() {
            Expr::Var(sort, u32::try_from(g.below(3)).unwrap_or(0))
        } else {
            let special = [0, 1, mask(u32::from(w)), 1 << (w - 1), (1 << (w - 1)) - 1];
            let v = if g.bool() { *g.pick(&special) } else { g.below(1 << w) };
            Expr::Const(sort, v & mask(u32::from(w)))
        };
    }
    if g.ratio(1, 8) {
        // A cast through another width and back.
        let other = u8::try_from(g.int_in(1..=6u64)).unwrap_or(1);
        let inner = int_expr(g, other, depth - 1);
        let op = match other.cmp(&w) {
            std::cmp::Ordering::Less if g.bool() => Op::ZExt(w),
            std::cmp::Ordering::Less => Op::SExt(w),
            std::cmp::Ordering::Greater => Op::Trunc(w),
            std::cmp::Ordering::Equal => return inner,
        };
        return Expr::App(op, sort, vec![inner]);
    }
    let op = *g.pick(&INT_OPS);
    let arity = if matches!(op, Op::Neg | Op::BitNot) { 1 } else { 2 };
    let args = (0..arity).map(|_| int_expr(g, w, depth - 1)).collect();
    Expr::App(op, sort, args)
}

fn bool_expr(g: &mut Gen, w: u8, depth: u32) -> Expr {
    if depth == 0 || g.ratio(1, 5) {
        let op = *g.pick(&[Op::Eq, Op::Ult, Op::Ule, Op::Slt, Op::Sle]);
        return Expr::App(op, Sort::Bool, vec![int_expr(g, w, 2), int_expr(g, w, 2)]);
    }
    match g.below(4) {
        0 => Expr::App(Op::Not, Sort::Bool, vec![bool_expr(g, w, depth - 1)]),
        1 => Expr::App(Op::And, Sort::Bool, vec![bool_expr(g, w, depth - 1), bool_expr(g, w, depth - 1)]),
        2 => Expr::App(Op::Or, Sort::Bool, vec![bool_expr(g, w, depth - 1), bool_expr(g, w, depth - 1)]),
        _ => Expr::App(Op::Eq, Sort::Bool, vec![bool_expr(g, w, depth - 1), bool_expr(g, w, depth - 1)]),
    }
}

fn build(terms: &mut Terms, e: &Expr) -> TermId {
    match e {
        Expr::Var(s, n) => terms.var(*s, *n),
        Expr::Const(s, v) => terms.konst(*s, *v),
        Expr::App(op, _, args) => {
            let ids: Vec<TermId> = args.iter().map(|a| build(terms, a)).collect();
            terms.mk(*op, &ids)
        }
    }
}

fn sort_of(e: &Expr) -> Sort {
    match e {
        Expr::Var(s, _) | Expr::Const(s, _) | Expr::App(_, s, _) => *s,
    }
}

fn value(e: &Expr, env: &[u64; 3]) -> u64 {
    match e {
        Expr::Var(s, n) => env[*n as usize] & s.mask(),
        Expr::Const(_, v) => *v,
        Expr::App(op, s, args) => {
            let a = value(&args[0], env);
            let b = args.get(1).map_or(0, |x| value(x, env));
            apply(*op, *s, sort_of(&args[0]), a, b)
        }
    }
}

fn check_values(g: &mut Gen, e: &Expr) {
    let mut terms = Terms::new();
    let t = build(&mut terms, e);
    for _ in 0..16 {
        let env = [g.below(1 << 6), g.below(1 << 6), g.below(1 << 6)];
        let want = value(e, &env);
        let got = terms.eval(t, &mut |leaf| match terms.op(leaf) {
            Op::Var(_, n) => env[n as usize],
            _ => unreachable!("only variables are leaves here"),
        });
        assert_eq!(got, want, "{} under {env:?}", terms.display(t));
    }
}

#[test]
fn canonicalisation_preserves_integer_values() {
    check("canonical integers evaluate like the expression asked for", tx0_testkit::cases(3_000), |g| {
        let w = u8::try_from(g.int_in(1..=6u64)).unwrap_or(1);
        let e = g.draw(|g| int_expr(g, w, 4));
        check_values(g, &e);
    });
}

#[test]
fn canonicalisation_preserves_boolean_values() {
    check("canonical booleans evaluate like the expression asked for", tx0_testkit::cases(3_000), |g| {
        let w = u8::try_from(g.int_in(1..=6u64)).unwrap_or(1);
        let e = g.draw(|g| bool_expr(g, w, 3));
        check_values(g, &e);
    });
}

/// Rebuilding each canonical term of a generated expression from its operation and
/// arguments gives the same term.
fn check_fixpoints(seed: u64) {
    let mut g = Gen::from_seed(seed);
    let w = u8::try_from(g.int_in(1..=8u64)).unwrap_or(1);
    let e = bool_expr(&mut g, w, 3);
    let mut terms = Terms::new();
    let _ = build(&mut terms, &e);
    for i in 0..terms.len() {
        let id = terms.term_at(i);
        let op = terms.op(id);
        let args = terms.args(id).to_vec();
        assert_eq!(terms.mk(op, &args), id, "{}", terms.display(id));
    }
}

#[test]
fn canonical_terms_are_fixpoints() {
    for_each_seed(300, check_fixpoints);
}

#[test]
fn truncated_extensions_are_fixpoints() {
    // Truncating an extension to a width between the original and the extended one used
    // to keep the wider extension's operation under the narrower sort.
    check_fixpoints(1517);
    let mut t = Terms::new();
    let x = t.var(Sort::Int(1), 0);
    for (ext, narrow) in [(Op::ZExt(6), Op::ZExt(4)), (Op::SExt(6), Op::SExt(4))] {
        let wide = t.mk(ext, &[x]);
        let cut = t.mk(Op::Trunc(4), &[wide]);
        assert_eq!(cut, t.mk(narrow, &[x]));
        assert_eq!(t.op(cut), narrow);
    }
}

#[test]
fn laws() {
    let mut t = Terms::new();
    let s = Sort::Int(32);
    let x = t.var(s, 0);
    let y = t.var(s, 1);
    let z = t.var(s, 2);
    let zero = t.int(32, 0);
    let one = t.int(32, 1);
    let two = t.int(32, 2);

    // Commutativity and associativity of sums.
    let xy = t.add(x, y);
    assert_eq!(t.add(y, x), xy);
    let xy_z = t.add(xy, z);
    let yz = t.add(y, z);
    assert_eq!(t.add(x, yz), xy_z);
    // x - x = 0, (x + 1) - 1 = x, 2x - x = x, x + x = 2x.
    assert_eq!(t.sub(x, x), zero);
    let x1 = t.add(x, one);
    assert_eq!(t.sub(x1, one), x);
    let twox = t.mul(x, two);
    assert_eq!(t.sub(twox, x), x);
    assert_eq!(t.add(x, x), twox);
    // Constant folding with wraparound.
    let max = t.int(32, -1);
    assert_eq!(t.add(max, one), zero);
    let c = t.int(8, 200);
    let d = t.int(8, 100);
    assert_eq!(t.add(c, d), t.int(8, 44));
    // Shifts by constants are multiplications.
    let sh = t.mk(Op::Shl, &[x, one]);
    assert_eq!(sh, twox);
    // Bitwise identities.
    assert_eq!(t.mk(Op::BitAnd, &[x, zero]), zero);
    assert_eq!(t.mk(Op::BitOr, &[x, x]), x);
    assert_eq!(t.mk(Op::BitXor, &[y, y]), zero);
    let nx = t.mk(Op::BitNot, &[x]);
    assert_eq!(t.mk(Op::BitNot, &[nx]), x);
    assert_eq!(t.mk(Op::BitAnd, &[x, nx]), zero);
    // Equalities move constants: x + 1 == 3 is x == 2.
    let three = t.int(32, 3);
    let e = t.eq(x1, three);
    assert_eq!(e, t.eq(x, two));
    assert_eq!(t.eq(x, x), t.tru());
    assert_eq!(t.eq(x1, x), t.fals());
    // Negated comparisons flip.
    let lt = t.slt(x, y);
    assert_eq!(t.not(lt), t.sle(y, x));
    let nn = t.not(lt);
    assert_eq!(t.not(nn), lt);
    // Comparisons with extremes.
    assert_eq!(t.ult(x, zero), t.fals());
    assert_eq!(t.ule(zero, x), t.tru());
    assert_eq!(t.ule(x, zero), t.eq(x, zero));
    // Connectives.
    let b = t.var(Sort::Bool, 0);
    let tr = t.tru();
    let fa = t.fals();
    assert_eq!(t.and(b, tr), b);
    assert_eq!(t.and(b, fa), fa);
    assert_eq!(t.or(b, tr), tr);
    let nb = t.not(b);
    assert_eq!(t.and(b, nb), fa);
    assert_eq!(t.or(nb, b), tr);
    // Null.
    let p = t.var(Sort::Ref, 0);
    let null = t.null();
    assert_eq!(t.eq(p, null), t.eq(null, p));
}

#[test]
fn building_terms_again_after_clear_does_not_allocate() {
    let mut terms = Terms::new();
    let build_function = |terms: &mut Terms| {
        let s = Sort::Int(64);
        let mut acc = terms.var(s, 0);
        for i in 0..2_000u32 {
            let v = terms.var(s, i % 97);
            let k = terms.int(64, i64::from(i));
            let a = terms.add(v, k);
            let p = terms.mul(a, acc);
            acc = terms.mk(Op::BitXor, &[p, v]);
            let c = terms.slt(acc, k);
            let _ = terms.not(c);
        }
        acc
    };
    let _ = build_function(&mut terms);
    terms.clear();
    let before = tx0_sys::counting::thread_allocations();
    let _ = build_function(&mut terms);
    let after = tx0_sys::counting::thread_allocations();
    assert_eq!(after - before, 0, "allocations while building {} terms after a clear", terms.len());
}
