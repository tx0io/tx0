//! The domain operations against brute force over every value of small widths.

use tx0_testkit::{Gen, check};

use super::{Dom, backward, max_le, min_ge, transfer};
use crate::term::{Op, Sort, apply, mask, signed};

/// A random domain of width `w` that contains `inside`, built from random constraints.
fn dom(g: &mut Gen, w: u8, inside: u64) -> Dom {
    let wm = mask(u32::from(w));
    let mut d = Dom::full(w);
    if g.bool() {
        let lo = g.below(inside + 1);
        let hi = inside + g.below(wm - inside + 1);
        d = d.meet(&Dom::unsigned(w, lo, hi)).expect("contains inside");
    }
    if g.bool() {
        let s = signed(inside, u32::from(w));
        let min = -(1i64 << (w - 1));
        let max = (1i64 << (w - 1)) - 1;
        let lo = s - i64::try_from(g.below(u64::try_from(s - min).unwrap_or(0) + 1)).unwrap_or(0);
        let hi = s + i64::try_from(g.below(u64::try_from(max - s).unwrap_or(0) + 1)).unwrap_or(0);
        d = d.meet(&Dom::signed_range(w, lo, hi)).expect("contains inside");
    }
    if g.bool() {
        let known = g.below(wm + 1);
        let t = Dom { known, bits: inside & known, ..Dom::full(w) };
        d = d.meet(&t).expect("contains inside");
    }
    if g.ratio(1, 3) {
        let m = g.int_in(2..=7u64);
        let t = Dom { m, r: inside % m, ..Dom::full(w) };
        d = d.meet(&t).expect("contains inside");
    }
    assert!(d.contains(inside), "{d:?} lost {inside}");
    d
}

fn members(d: &Dom) -> Vec<u64> {
    (0..=mask(u32::from(d.w))).filter(|&v| d.contains(v)).collect()
}

#[test]
fn meet_is_the_intersection() {
    check("meet keeps exactly the common members", tx0_testkit::cases(3_000), |g| {
        let w = u8::try_from(g.int_in(1..=6u64)).unwrap_or(1);
        let wm = mask(u32::from(w));
        let x = g.below(wm + 1);
        let a = dom(g, w, x);
        let y = g.below(wm + 1);
        let b = dom(g, w, y);
        let common: Vec<u64> = members(&a).into_iter().filter(|&v| b.contains(v)).collect();
        match a.meet(&b) {
            None => assert!(common.is_empty(), "{a:?} and {b:?} share {common:?}"),
            Some(m) => {
                assert_eq!(members(&m), common, "{a:?} meet {b:?} = {m:?}");
                assert!(m.contains(m.umin) && m.contains(m.umax), "{m:?} is not reduced");
            }
        }
    });
}

#[test]
fn bit_bounds() {
    for w in 1..=6u8 {
        let wm = mask(u32::from(w));
        for known in 0..=wm {
            for bits in (0..=wm).filter(|b| b & !known == 0) {
                for x in 0..=wm {
                    let want = (x..=wm).find(|v| v & known == bits);
                    assert_eq!(min_ge(known, bits, x, w), want, "min_ge {known:b} {bits:b} {x}");
                    let want = (0..=x).rev().find(|v| v & known == bits);
                    assert_eq!(max_le(known, bits, x, w), want, "max_le {known:b} {bits:b} {x}");
                }
            }
        }
    }
}

const OPS: [Op; 21] = [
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
    Op::Ult,
    Op::Ule,
    Op::Slt,
    Op::Sle,
    Op::Eq,
    Op::Trunc(1),
];

#[test]
fn transfer_and_backward_are_sound() {
    check("transfer functions contain every result", tx0_testkit::cases(3_000), |g| {
        let w = u8::try_from(g.int_in(1..=5u64)).unwrap_or(1);
        let wm = mask(u32::from(w));
        let mut op = *g.pick(&OPS);
        let comparison = matches!(op, Op::Ult | Op::Ule | Op::Slt | Op::Sle | Op::Eq);
        let rw = match op {
            Op::Trunc(_) => {
                let to = u8::try_from(g.int_in(1..=u64::from(w))).unwrap_or(1);
                op = Op::Trunc(to);
                to
            }
            _ if comparison => 1,
            _ => w,
        };
        let unary = matches!(op, Op::Neg | Op::BitNot | Op::Trunc(_));
        let x = g.below(wm + 1);
        let a = dom(g, w, x);
        let y = g.below(wm + 1);
        let b = dom(g, w, y);
        let args: Vec<Dom> = if unary { vec![a] } else { vec![a, b] };
        let r = transfer(op, rw, &args);
        let sort = if comparison { Sort::Bool } else { Sort::Int(rw) };
        let bs = if unary { vec![0] } else { members(&b) };
        for x in members(&a) {
            for &y in &bs {
                let v = apply(op, sort, Sort::Int(w), x, y);
                assert!(r.contains(v), "{op:?}({x}, {y}) = {v} not in {r:?} from {a:?}, {b:?}");
            }
        }
        // Backward: every argument value that produces a member of t stays.
        let z = g.below(mask(u32::from(rw)) + 1);
        let t = dom(g, rw, z);
        for i in 0..args.len() {
            let Some(back) = backward(op, &t, &args, i) else { continue };
            for x in members(&a) {
                for &y in &bs {
                    let v = apply(op, sort, Sort::Int(w), x, y);
                    if !t.contains(v) {
                        continue;
                    }
                    let arg = if i == 0 { x } else { y };
                    let kept = Dom::full(w).meet(&back).is_some_and(|d| d.contains(arg));
                    assert!(
                        kept,
                        "backward {op:?} arg {i}: {arg} dropped by {back:?}, t = {t:?}, ({x}, {y})"
                    );
                }
            }
        }
    });
}

#[test]
fn extensions_are_sound() {
    check("extensions contain every result", tx0_testkit::cases(1_000), |g| {
        let w = u8::try_from(g.int_in(1..=5u64)).unwrap_or(1);
        let to = u8::try_from(g.int_in(u64::from(w)..=8)).unwrap_or(8);
        let op = if g.bool() { Op::ZExt(to) } else { Op::SExt(to) };
        let x = g.below(mask(u32::from(w)) + 1);
        let a = dom(g, w, x);
        let r = transfer(op, to, &[a]);
        for x in members(&a) {
            let v = apply(op, Sort::Int(to), Sort::Int(w), x, 0);
            assert!(r.contains(v), "{op:?}({x}) = {v} not in {r:?}");
        }
    });
}
