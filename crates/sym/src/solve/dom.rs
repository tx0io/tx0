//! The value domain of one equivalence class: a reduced product of unsigned and signed
//! intervals, known bits and a congruence, all over bit vectors of one width.
//!
//! Each component describes a set of values; the domain stands for their intersection.
//! [`Dom::normalize`] tightens each component against the others (the reduction of the
//! product) and reports an empty intersection. Every operation here over-approximates:
//! a value of the concrete operation on members is always a member of the result.

use crate::term::{Op, mask, signed};

/// The values a class may take.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Dom {
    pub(crate) w: u8,
    pub(crate) umin: u64,
    pub(crate) umax: u64,
    pub(crate) smin: i64,
    pub(crate) smax: i64,
    /// Bits whose value is known, and their values (a subset of `known`).
    pub(crate) known: u64,
    pub(crate) bits: u64,
    /// The value as an unsigned number is `r` modulo `m`; `m == 1` says nothing.
    pub(crate) m: u64,
    pub(crate) r: u64,
}

const ROUNDS: usize = 8;

fn half(w: u8) -> i128 {
    1i128 << (w - 1)
}

fn span(w: u8) -> i128 {
    1i128 << w
}

#[inline]
fn wmask(w: u8) -> u64 {
    mask(u32::from(w))
}

#[allow(clippy::cast_possible_truncation)]
fn smax_of(w: u8) -> i64 {
    (half(w) - 1) as i64
}

#[allow(clippy::cast_possible_truncation)]
fn smin_of(w: u8) -> i64 {
    (-half(w)) as i64
}

/// The unsigned value of a signed number of width `w`.
#[allow(clippy::cast_sign_loss)]
fn to_unsigned(v: i64, w: u8) -> u64 {
    (v as u64) & wmask(w)
}

impl Dom {
    pub(crate) fn full(w: u8) -> Self {
        Self { w, umin: 0, umax: wmask(w), smin: smin_of(w), smax: smax_of(w), known: 0, bits: 0, m: 1, r: 0 }
    }

    pub(crate) fn konst(w: u8, v: u64) -> Self {
        let v = v & wmask(w);
        let s = signed(v, u32::from(w));
        Self { w, umin: v, umax: v, smin: s, smax: s, known: wmask(w), bits: v, m: 1, r: 0 }
    }

    /// Values between `lo` and `hi`, unsigned.
    pub(crate) fn unsigned(w: u8, lo: u64, hi: u64) -> Self {
        Self { umin: lo, umax: hi, ..Self::full(w) }
    }

    /// Values between `lo` and `hi`, signed.
    pub(crate) fn signed_range(w: u8, lo: i64, hi: i64) -> Self {
        Self { smin: lo, smax: hi, ..Self::full(w) }
    }

    pub(crate) fn singleton(&self) -> Option<u64> {
        (self.umin == self.umax).then_some(self.umin)
    }

    pub(crate) fn contains(&self, v: u64) -> bool {
        let w = self.w;
        let s = signed(v, u32::from(w));
        v <= wmask(w)
            && self.umin <= v
            && v <= self.umax
            && self.smin <= s
            && s <= self.smax
            && v & self.known == self.bits
            && v % self.m == self.r
    }

    /// The intersection, reduced; `None` when empty.
    pub(crate) fn meet(&self, other: &Self) -> Option<Self> {
        debug_assert_eq!(self.w, other.w);
        if self.known & other.known & (self.bits ^ other.bits) != 0 {
            return None;
        }
        let (m, r) = crt(self.m, self.r, other.m, other.r)?;
        let d = Self {
            w: self.w,
            umin: self.umin.max(other.umin),
            umax: self.umax.min(other.umax),
            smin: self.smin.max(other.smin),
            smax: self.smax.min(other.smax),
            known: self.known | other.known,
            bits: self.bits | other.bits,
            m,
            r,
        };
        d.normalize()
    }

    /// Tightens every component against the others; `None` when the domain is empty.
    pub(crate) fn normalize(mut self) -> Option<Self> {
        let w = self.w;
        let wm = wmask(w);
        for _ in 0..ROUNDS {
            let before = self;
            if self.umin > self.umax || self.smin > self.smax || self.r >= self.m && self.m > 1 {
                return None;
            }
            self.exchange()?;
            // Known bits and unsigned bounds.
            self.umin = min_ge(self.known, self.bits, self.umin, w)?;
            self.umax = max_le(self.known, self.bits, self.umax, w)?;
            if self.umin > self.umax {
                return None;
            }
            let diff = self.umin ^ self.umax;
            let prefix = if diff == 0 { wm } else { !mask(64 - diff.leading_zeros()) & wm };
            self.known |= prefix;
            self.bits |= self.umin & prefix;
            // Congruence and unsigned bounds.
            if self.m > 1 {
                self.umin = next_congruent(self.umin, self.m, self.r, wm)?;
                self.umax = prev_congruent(self.umax, self.m, self.r)?;
                if self.umin > self.umax {
                    return None;
                }
            }
            // Known low bits and the congruence.
            let k = self.known.trailing_ones().min(u32::from(w));
            if k > 0 && k < 64 {
                let (m, r) = crt(self.m, self.r, 1 << k, self.bits & mask(k))?;
                self.m = m;
                self.r = r;
            }
            let j = self.m.trailing_zeros().min(u32::from(w));
            if j > 0 {
                let low = mask(j);
                if self.known & low & (self.bits ^ self.r) != 0 {
                    return None;
                }
                self.known |= low;
                self.bits = (self.bits & !low) | (self.r & low);
            }
            if self == before {
                break;
            }
        }
        if let Some(v) = self.singleton() {
            if !self.contains(v) {
                return None;
            }
            self = Self { m: self.m, r: self.r, ..Self::konst(w, v) };
        }
        Some(self)
    }

    /// Tightens the unsigned interval by the signed one and back.
    fn exchange(&mut self) -> Option<()> {
        let w = self.w;
        let (h, n) = (half(w), span(w));
        let (smin, smax) = (i128::from(self.smin), i128::from(self.smax));
        let (umin, umax) = (i128::from(self.umin), i128::from(self.umax));
        let pieces: [(i128, i128); 2] = if smin >= 0 {
            [(smin, smax), (1, 0)]
        } else if smax < 0 {
            [(smin + n, smax + n), (1, 0)]
        } else {
            [(0, smax), (smin + n, n - 1)]
        };
        let (lo, hi) = hull(&pieces, umin, umax)?;
        // Each half of the unsigned interval, fitted to the known bits and the congruence,
        // so that a gap at the sign boundary shows in the signed bounds.
        let fit = |a: i128, b: i128| -> (i128, i128) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            match self.fit(a as u64, b as u64) {
                Some((x, y)) => (i128::from(x), i128::from(y)),
                None => (1, 0),
            }
        };
        let pieces: [(i128, i128); 2] = if hi < h {
            [fit(lo, hi), (1, 0)]
        } else if lo >= h {
            let (a, b) = fit(lo, hi);
            [(a - n, b - n), (1, 0)]
        } else {
            let (a, b) = fit(h, hi);
            [(a - n, b - n), fit(lo, h - 1)]
        };
        let (slo, shi) = hull(&pieces, smin, smax)?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            self.umin = lo as u64;
            self.umax = hi as u64;
            self.smin = slo as i64;
            self.smax = shi as i64;
        }
        Some(())
    }

    /// The interval `[lo, hi]` shrunk to its ends that agree with the known bits and the
    /// congruence; `None` when no value in it does.
    fn fit(&self, mut lo: u64, mut hi: u64) -> Option<(u64, u64)> {
        let wm = wmask(self.w);
        for _ in 0..ROUNDS {
            let before = (lo, hi);
            lo = min_ge(self.known, self.bits, lo, self.w)?;
            hi = max_le(self.known, self.bits, hi, self.w)?;
            if self.m > 1 {
                lo = next_congruent(lo, self.m, self.r, wm)?;
                hi = prev_congruent(hi, self.m, self.r)?;
            }
            if lo > hi {
                return None;
            }
            if (lo, hi) == before {
                break;
            }
        }
        Some((lo, hi))
    }

    fn unknown(&self) -> u64 {
        !self.known & wmask(self.w)
    }

    /// Whether the unsigned sum of two members can exceed the width.
    fn add_may_wrap_unsigned(&self, other: &Self) -> bool {
        u128::from(self.umax) + u128::from(other.umax) > u128::from(wmask(self.w))
    }

    fn pow2_part(m: u64, w: u8) -> u64 {
        let j = m.trailing_zeros().min(u32::from(w)).min(63);
        1u64 << j
    }
}

/// The hull of the intersections of `pieces` (empty when `lo > hi`) with `[lo, hi]`.
fn hull(pieces: &[(i128, i128); 2], lo: i128, hi: i128) -> Option<(i128, i128)> {
    let mut out: Option<(i128, i128)> = None;
    for &(a, b) in pieces {
        let (a, b) = (a.max(lo), b.min(hi));
        if a <= b {
            out = Some(out.map_or((a, b), |(x, y)| (x.min(a), y.max(b))));
        }
    }
    out
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Both congruences at once (the Chinese remainder theorem); `None` when no number
/// satisfies both. When the combined modulus does not fit, the stronger one is kept.
pub(crate) fn crt(m1: u64, r1: u64, m2: u64, r2: u64) -> Option<(u64, u64)> {
    if m2 == 1 {
        return Some((m1, r1));
    }
    if m1 == 1 {
        return Some((m2, r2));
    }
    let (a, b) = (u128::from(m1), u128::from(m2));
    let g = gcd(a, b);
    let (x, y) = (i128::from(r1), i128::from(r2));
    #[allow(clippy::cast_possible_wrap)]
    let gi = g as i128;
    if (x - y).rem_euclid(gi) != 0 {
        return None;
    }
    let l = a / g * b;
    if l > u128::from(u64::MAX) {
        return Some(if m1 >= m2 { (m1, r1) } else { (m2, r2) });
    }
    // x = r1 + m1 * t with (m1/g) t ≡ (r2 - r1)/g (mod m2/g).
    #[allow(clippy::cast_possible_wrap)]
    let (ag, bg) = ((a / g) as i128, (b / g) as i128);
    let t = if bg == 1 { 0 } else { ((y - x) / gi).rem_euclid(bg) * inverse(ag.rem_euclid(bg), bg) % bg };
    #[allow(clippy::cast_possible_wrap)]
    let li = l as i128;
    #[allow(clippy::cast_possible_wrap)]
    let ai = a as i128;
    let v = (x + ai * t).rem_euclid(li);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some((l as u64, v as u64))
}

/// The inverse of `a` modulo `m`, for `a` and `m` coprime.
fn inverse(a: i128, m: i128) -> i128 {
    let (mut old_r, mut r) = (a, m);
    let (mut old_s, mut s) = (1i128, 0i128);
    while r != 0 {
        let q = old_r / r;
        (old_r, r) = (r, old_r - q * r);
        (old_s, s) = (s, old_s - q * s);
    }
    old_s.rem_euclid(m)
}

/// The least value `>= x` that is `r` modulo `m` and fits `wm`.
fn next_congruent(x: u64, m: u64, r: u64, wm: u64) -> Option<u64> {
    let k = (r % m + m - x % m) % m;
    let y = u128::from(x) + u128::from(k);
    if y > u128::from(wm) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    Some(y as u64)
}

/// The greatest value `<= x` that is `r` modulo `m`.
fn prev_congruent(x: u64, m: u64, r: u64) -> Option<u64> {
    let k = (x % m + m - r % m) % m;
    x.checked_sub(k)
}

/// The least value `>= x` of width `w` whose known bits are `bits`.
pub(crate) fn min_ge(known: u64, bits: u64, x: u64, w: u8) -> Option<u64> {
    if x & known == bits {
        return Some(x);
    }
    let mut free_zero: Option<u32> = None;
    for i in (0..u32::from(w)).rev() {
        let b = 1u64 << i;
        let xi = x & b != 0;
        if known & b == 0 {
            if !xi {
                free_zero = Some(i);
            }
            continue;
        }
        let fi = bits & b != 0;
        if fi && !xi {
            return Some((x & !mask(i + 1)) | b | (bits & mask(i)));
        }
        if !fi && xi {
            // The prefix so far cannot stay equal to x: raise the lowest free zero above.
            let p = free_zero?;
            let bp = 1u64 << p;
            return Some((x & !mask(p + 1)) | bp | (bits & mask(p)));
        }
    }
    Some(x)
}

/// The greatest value `<= x` of width `w` whose known bits are `bits`.
pub(crate) fn max_le(known: u64, bits: u64, x: u64, w: u8) -> Option<u64> {
    let wm = wmask(w);
    min_ge(known, !bits & known, !x & wm, w).map(|y| !y & wm)
}

// Transfer functions: the domain of an operation's result from its arguments' domains.

/// Known bits of a sum (Vishwanathan et al. 2022).
fn tnum_add(a: &Dom, b: &Dom) -> (u64, u64) {
    let wm = wmask(a.w);
    let (am, bm) = (a.unknown(), b.unknown());
    let sv = a.bits.wrapping_add(b.bits);
    let sm = am.wrapping_add(bm);
    let sigma = sv.wrapping_add(sm);
    let chi = sigma ^ sv;
    let mu = (chi | am | bm) & wm;
    (!mu & wm, sv & !mu & wm)
}

fn add(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let wm = u128::from(wmask(w));
    let mut d = Dom::full(w);
    let (lo, hi) = (u128::from(a.umin) + u128::from(b.umin), u128::from(a.umax) + u128::from(b.umax));
    #[allow(clippy::cast_possible_truncation)]
    if hi <= wm {
        d.umin = lo as u64;
        d.umax = hi as u64;
    } else if lo > wm {
        d.umin = (lo - wm - 1) as u64;
        d.umax = (hi - wm - 1) as u64;
    }
    let (slo, shi) = (i128::from(a.smin) + i128::from(b.smin), i128::from(a.smax) + i128::from(b.smax));
    let h = half(w);
    #[allow(clippy::cast_possible_truncation)]
    if slo >= -h && shi < h {
        d.smin = slo as i64;
        d.smax = shi as i64;
    } else if slo >= h {
        d.smin = (slo - span(w)) as i64;
        d.smax = (shi - span(w)) as i64;
    } else if shi < -h {
        d.smin = (slo + span(w)) as i64;
        d.smax = (shi + span(w)) as i64;
    }
    (d.known, d.bits) = tnum_add(a, b);
    let g = u64::try_from(gcd(u128::from(a.m), u128::from(b.m))).unwrap_or(1);
    let g = if a.add_may_wrap_unsigned(b) { Dom::pow2_part(g, w) } else { g };
    if g > 1 {
        d.m = g;
        #[allow(clippy::cast_possible_truncation)]
        let r = ((u128::from(a.r) + u128::from(b.r)) % u128::from(g)) as u64;
        d.r = r;
    }
    d
}

fn not(a: &Dom) -> Dom {
    let w = a.w;
    let wm = wmask(w);
    Dom {
        w,
        umin: wm - a.umax,
        umax: wm - a.umin,
        smin: -a.smax - 1,
        smax: -a.smin - 1,
        known: a.known,
        bits: !a.bits & a.known,
        m: 1,
        r: 0,
    }
}

fn neg(a: &Dom) -> Dom {
    let w = a.w;
    let one = Dom::konst(w, 1);
    let mut d = add(&not(a), &one);
    // The interval of `!a + 1` is exact enough; the congruence of -a is -r modulo the
    // power-of-two part of m, since -a is 2^w - a.
    let p = Dom::pow2_part(a.m, w);
    if p > 1 {
        d.m = p;
        d.r = (p - a.r % p) % p;
    }
    d
}

fn sub(a: &Dom, b: &Dom) -> Dom {
    add(a, &neg(b))
}

fn mul(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let mut d = Dom::full(w);
    let hi = u128::from(a.umax) * u128::from(b.umax);
    #[allow(clippy::cast_possible_truncation)]
    if hi <= u128::from(wmask(w)) {
        d.umin = (u128::from(a.umin) * u128::from(b.umin)) as u64;
        d.umax = hi as u64;
    }
    let corners = [
        i128::from(a.smin) * i128::from(b.smin),
        i128::from(a.smin) * i128::from(b.smax),
        i128::from(a.smax) * i128::from(b.smin),
        i128::from(a.smax) * i128::from(b.smax),
    ];
    let (lo, hi) = (corners.iter().min().copied().unwrap_or(0), corners.iter().max().copied().unwrap_or(0));
    #[allow(clippy::cast_possible_truncation)]
    if lo >= -half(w) && hi < half(w) {
        d.smin = lo as i64;
        d.smax = hi as i64;
    }
    // Low bits: known low runs multiply; trailing zeros add up.
    let k = a.known.trailing_ones().min(b.known.trailing_ones()).min(u32::from(w));
    let za = (!a.bits & a.known).trailing_ones();
    let zb = (!b.bits & b.known).trailing_ones();
    let z = (za + zb).min(u32::from(w));
    let low = mask(k) | mask(z);
    let low = if low == u64::MAX && w < 64 { wmask(w) } else { low & wmask(w) };
    d.known = low;
    d.bits = a.bits.wrapping_mul(b.bits) & mask(k);
    d
}

fn bit_and(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let zeros = (a.known & !a.bits) | (b.known & !b.bits);
    let ones = a.bits & b.bits;
    let mut d = Dom::full(w);
    d.known = (zeros | ones) & wmask(w);
    d.bits = ones;
    d.umax = a.umax.min(b.umax);
    // A non-negative operand bounds the result from above in the signed reading too.
    if a.smin >= 0 || b.smin >= 0 {
        d.smin = 0;
    }
    d
}

fn bit_or(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let zeros = (a.known & !a.bits) & (b.known & !b.bits);
    let ones = a.bits | b.bits;
    let mut d = Dom::full(w);
    d.known = (zeros | ones) & wmask(w);
    d.bits = ones;
    d.umin = a.umin.max(b.umin);
    d
}

fn bit_xor(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let mut d = Dom::full(w);
    d.known = a.known & b.known;
    d.bits = (a.bits ^ b.bits) & d.known;
    d
}

fn shift_amount(b: &Dom) -> Option<u32> {
    b.singleton().and_then(|c| u32::try_from(c).ok())
}

fn lshr(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let mut d = Dom::full(w);
    match shift_amount(b) {
        Some(c) if c < u32::from(w) => {
            d.umin = a.umin >> c;
            d.umax = a.umax >> c;
            let high = wmask(w) & !(wmask(w) >> c);
            d.known = (a.known >> c) | high;
            d.bits = a.bits >> c;
        }
        Some(_) => return Dom::konst(w, 0),
        None => d.umax = a.umax,
    }
    d
}

fn ashr(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let ww = u32::from(w);
    let mut d = Dom::full(w);
    if let Some(c) = shift_amount(b) {
        let c = c.min(ww - 1);
        d.smin = a.smin >> c;
        d.smax = a.smax >> c;
        let sk = signed(a.known, ww) >> c;
        let sb = signed(a.bits, ww) >> c;
        d.known = to_unsigned(sk, w);
        d.bits = to_unsigned(sb, w) & d.known;
    } else {
        d.smin = a.smin.min(0);
        d.smax = a.smax.max(0);
    }
    d
}

fn shl(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let mut d = Dom::full(w);
    if let Some(c) = shift_amount(b) {
        if c >= u32::from(w) {
            return Dom::konst(w, 0);
        }
        d.known = ((a.known << c) | mask(c)) & wmask(w);
        d.bits = (a.bits << c) & wmask(w);
    }
    d
}

fn udiv(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let mut d = Dom::full(w);
    if b.umin >= 1 {
        d.umin = a.umin / b.umax;
        d.umax = a.umax / b.umin;
    }
    d
}

fn urem(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let mut d = Dom::full(w);
    d.umax = a.umax;
    if b.umin >= 1 {
        d.umax = d.umax.min(b.umax - 1);
    }
    d
}

fn srem(a: &Dom, b: &Dom) -> Dom {
    let w = a.w;
    let mut d = Dom::full(w);
    if b.smin > 0 || b.smax < 0 {
        // |r| < |b|, and the sign follows the dividend.
        let big = i128::from(b.smin).abs().max(i128::from(b.smax).abs()) - 1;
        #[allow(clippy::cast_possible_truncation)]
        let big = big.min(i128::from(smax_of(w))) as i64;
        d.smin = if a.smin >= 0 { 0 } else { (-big).max(a.smin) };
        d.smax = if a.smax <= 0 { 0 } else { big.min(a.smax) };
    } else {
        d.smin = a.smin.min(0);
        d.smax = a.smax.max(0);
    }
    d
}

fn zext(a: &Dom, to: u8) -> Dom {
    let mut d = Dom::full(to);
    d.umin = a.umin;
    d.umax = a.umax;
    d.known = a.known | (wmask(to) & !wmask(a.w));
    d.bits = a.bits;
    d.m = a.m;
    d.r = a.r;
    d
}

fn sext(a: &Dom, to: u8) -> Dom {
    let mut d = Dom::full(to);
    d.smin = a.smin;
    d.smax = a.smax;
    let from = u32::from(a.w);
    let top = 1u64 << (from - 1);
    let ext = wmask(to) & !wmask(a.w);
    if a.known & top != 0 {
        d.known = a.known | ext;
        d.bits = if a.bits & top != 0 { a.bits | ext } else { a.bits };
    } else {
        d.known = a.known;
        d.bits = a.bits;
    }
    d
}

fn trunc(a: &Dom, to: u8) -> Dom {
    let wm = wmask(to);
    let mut d = Dom::full(to);
    if a.umax <= wm {
        d.umin = a.umin;
        d.umax = a.umax;
    }
    let sl = i128::from(smin_of(to));
    let sh = i128::from(smax_of(to));
    if i128::from(a.smin) >= sl && i128::from(a.smax) <= sh {
        d.smin = a.smin;
        d.smax = a.smax;
    }
    d.known = a.known & wm;
    d.bits = a.bits & wm;
    let p = Dom::pow2_part(a.m, to);
    if p > 1 {
        d.m = p;
        d.r = a.r % p;
    }
    d
}

fn boolean(v: bool) -> Dom {
    Dom::konst(1, u64::from(v))
}

/// Whether two domains share no value, cheaply.
pub(crate) fn disjoint(a: &Dom, b: &Dom) -> bool {
    a.meet(b).is_none()
}

fn compare(op: Op, a: &Dom, b: &Dom) -> Dom {
    let (yes, no) = match op {
        Op::Ult => (a.umax < b.umin, a.umin >= b.umax),
        Op::Ule => (a.umax <= b.umin, a.umin > b.umax),
        Op::Slt => (a.smax < b.smin, a.smin >= b.smax),
        Op::Sle => (a.smax <= b.smin, a.smin > b.smax),
        _ => (false, false),
    };
    if yes {
        boolean(true)
    } else if no {
        boolean(false)
    } else {
        Dom::full(1)
    }
}

/// The result domain of `op` on arguments with domains `args`; `w` is the result width.
/// Equality is decided by the caller, which knows the classes.
pub(crate) fn transfer(op: Op, w: u8, args: &[Dom]) -> Dom {
    let a = &args[0];
    let b = args.get(1).unwrap_or(a);
    match op {
        Op::Add => add(a, b),
        Op::Sub => sub(a, b),
        Op::Neg => neg(a),
        Op::Mul => mul(a, b),
        Op::BitAnd => bit_and(a, b),
        Op::BitOr => bit_or(a, b),
        Op::BitXor => bit_xor(a, b),
        Op::BitNot => not(a),
        Op::Shl => shl(a, b),
        Op::LShr => lshr(a, b),
        Op::AShr => ashr(a, b),
        Op::UDiv => udiv(a, b),
        Op::URem => urem(a, b),
        Op::SRem => srem(a, b),
        Op::ZExt(to) => zext(a, to),
        Op::SExt(to) => sext(a, to),
        Op::Trunc(to) => trunc(a, to),
        Op::Ult | Op::Ule | Op::Slt | Op::Sle => compare(op, a, b),
        Op::Eq => {
            if disjoint(a, b) {
                boolean(false)
            } else {
                Dom::full(1)
            }
        }
        Op::Not => match a.singleton() {
            Some(v) => boolean(v == 0),
            None => Dom::full(1),
        },
        Op::And => match (a.singleton(), b.singleton()) {
            (Some(0), _) | (_, Some(0)) => boolean(false),
            (Some(1), Some(1)) => boolean(true),
            _ => Dom::full(1),
        },
        Op::Or => match (a.singleton(), b.singleton()) {
            (Some(1), _) | (_, Some(1)) => boolean(true),
            (Some(0), Some(0)) => boolean(false),
            _ => Dom::full(1),
        },
        Op::Len(_) => Dom { smin: 0, ..Dom::full(w) },
        Op::SDiv | Op::Const(..) | Op::Var(..) | Op::App(..) => Dom::full(w),
    }
}

/// What the result `t` of `op` with argument domains `args` says about argument `i`.
/// Returns `None` when nothing is learned.
pub(crate) fn backward(op: Op, t: &Dom, args: &[Dom], i: usize) -> Option<Dom> {
    let other = args.get(1 - i.min(1)).copied();
    let a = &args[i];
    let wa = a.w;
    match op {
        // x = t - y.
        Op::Add => other.map(|y| sub(t, &y)),
        // a - b = t: a = t + b, b = a - t.
        Op::Sub => other.map(|y| if i == 0 { add(t, &y) } else { sub(&y, t) }),
        Op::Neg => Some(neg(t)),
        Op::BitNot => Some(not(t)),
        Op::BitXor => other.map(|y| bit_xor(t, &y)),
        Op::BitAnd => {
            let y = other?;
            // Ones of t are ones of x; zeros of t where y is one are zeros of x.
            let mut d = Dom::full(wa);
            let y_ones = y.bits;
            let t_zeros = t.known & !t.bits;
            d.known = t.bits | (t_zeros & y_ones);
            d.bits = t.bits;
            d.umin = t.umin;
            Some(d)
        }
        Op::BitOr => {
            let y = other?;
            let mut d = Dom::full(wa);
            let y_zeros = y.known & !y.bits;
            let t_zeros = t.known & !t.bits;
            d.known = t_zeros | (t.bits & y_zeros);
            d.bits = t.bits & y_zeros;
            d.umax = t.umax;
            Some(d)
        }
        // Extensions are injective: the argument is the truncated result.
        Op::ZExt(_) | Op::SExt(_) => Some(trunc(t, wa)),
        Op::Trunc(_) => {
            let mut d = Dom::full(wa);
            d.known = t.known;
            d.bits = t.bits;
            Some(d)
        }
        Op::Ult | Op::Ule | Op::Slt | Op::Sle => {
            let v = t.singleton()?;
            let b = other?;
            // Normalise to `lhs < rhs` or `lhs <= rhs` holding, as (strict, swapped).
            let (strict, signed_cmp) = match op {
                Op::Ult => (true, false),
                Op::Ule => (false, false),
                Op::Slt => (true, true),
                _ => (false, true),
            };
            // When false, `a < b` becomes `b <= a` and `a <= b` becomes `b < a`.
            let (strict, lhs_is_i) = if v == 1 { (strict, i == 0) } else { (!strict, i == 1) };
            let adj = i128::from(strict);
            let wm = i128::from(wmask(wa));
            let mut d = Dom::full(wa);
            if signed_cmp {
                if lhs_is_i {
                    let hi = i128::from(b.smax) - adj;
                    if hi < i128::from(smin_of(wa)) {
                        return Some(Dom { umin: 1, umax: 0, ..d });
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    {
                        d.smax = hi as i64;
                    }
                } else {
                    let lo = i128::from(b.smin) + adj;
                    if lo > i128::from(smax_of(wa)) {
                        return Some(Dom { umin: 1, umax: 0, ..d });
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    {
                        d.smin = lo as i64;
                    }
                }
            } else if lhs_is_i {
                let hi = i128::from(b.umax) - adj;
                if hi < 0 {
                    return Some(Dom { umin: 1, umax: 0, ..d });
                }
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    d.umax = hi as u64;
                }
            } else {
                let lo = i128::from(b.umin) + adj;
                if lo > wm {
                    return Some(Dom { umin: 1, umax: 0, ..d });
                }
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    d.umin = lo as u64;
                }
            }
            Some(d)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
