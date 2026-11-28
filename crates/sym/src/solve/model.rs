//! Finding a model after propagation, and checking it.
//!
//! Classes whose value follows from an interpreted member are computed; the others are
//! chosen from their domain, within the bounds that difference edges to already valued
//! classes impose and away from the values of classes they must differ from. The result
//! is accepted only when every interpreted term evaluates to its class's value, every
//! uninterpreted function is a function, and every length is non-negative, so a returned
//! model always satisfies the atoms.

// Node indices fit in `u32`: registration stops at `u32::MAX` nodes.
#![allow(clippy::cast_possible_truncation)]

use std::collections::HashMap;

use super::Model;
use super::dom::Dom;
use super::engine::{Engine, NONE, SIGNED, Stop, UNSIGNED};
use crate::term::{Op, apply, signed};

/// Where in its domain a free class takes its value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Low,
    NearZero,
    High,
}

/// Candidates tried per class before giving up on a strategy.
const TRIES: usize = 8;

impl Engine {
    pub(super) fn build_model(&mut self) -> Result<Option<Model>, Stop> {
        self.blame = NONE;
        for pick in [Pick::Low, Pick::NearZero, Pick::High] {
            if let Some(values) = self.try_model(pick)? {
                return Ok(Some(self.model_from(&values)));
            }
        }
        Ok(None)
    }

    fn try_model(&mut self, pick: Pick) -> Result<Option<Vec<u64>>, Stop> {
        let n = self.nodes.len();
        let mut val: Vec<Option<u64>> = vec![None; n];
        let mut free = Vec::new();
        loop {
            if !self.evaluate(&mut val)? {
                return Ok(None);
            }
            // All free classes at once, in index order, each seeing the earlier choices;
            // a class in a cycle of interpreted terms only when no free class is left.
            free.clear();
            let fallback = self.free_classes(&val, &mut free);
            if free.is_empty() {
                match fallback {
                    Some(r) => free.push(r),
                    None => break,
                }
            }
            for &r in &free {
                let Some(v) = self.choose(r, &val, pick)? else {
                    self.blame_once(r);
                    return Ok(None);
                };
                val[r as usize] = Some(v);
            }
        }
        let values: Vec<u64> = val.iter().map(|v| v.unwrap_or(0)).collect();
        Ok(self.verify(&values)?.then_some(values))
    }

    /// Remembers the first node a model attempt failed at, to branch near it.
    fn blame_once(&mut self, n: u32) {
        if self.blame == NONE {
            self.blame = n;
        }
    }

    /// Computes the classes whose value follows from valued arguments; false on a clash.
    fn evaluate(&mut self, val: &mut [Option<u64>]) -> Result<bool, Stop> {
        loop {
            let mut changed = false;
            for i in 0..self.nodes.len() {
                let node = self.nodes[i];
                if !node.op.is_interpreted() {
                    continue;
                }
                let Some(v) = self.value_of(i as u32, val) else { continue };
                self.charge(1)?;
                let r = self.find(i as u32) as usize;
                match val[r] {
                    None => {
                        val[r] = Some(v);
                        changed = true;
                    }
                    Some(x) if x != v => {
                        self.blame_once(i as u32);
                        return Ok(false);
                    }
                    Some(_) => {}
                }
            }
            if !changed {
                return Ok(true);
            }
        }
    }

    /// The value of an interpreted node from its arguments' class values, if all are known.
    fn value_of(&self, i: u32, val: &[Option<u64>]) -> Option<u64> {
        let node = self.nodes[i as usize];
        let args = self.arg_list(i);
        let mut xs = [0u64; 2];
        for (k, &a) in args.iter().enumerate().take(2) {
            xs[k] = val[self.find(a) as usize]?;
        }
        let arg_sort = args.first().map_or(node.sort, |&a| self.nodes[a as usize].sort);
        Some(apply(node.op, node.sort, arg_sort, xs[0], xs[1]))
    }

    /// The unvalued classes without interpreted members into `out`, and the first unvalued
    /// class with one, whose value would otherwise be computed.
    fn free_classes(&self, val: &[Option<u64>], out: &mut Vec<u32>) -> Option<u32> {
        let mut fallback = None;
        for i in 0..self.nodes.len() as u32 {
            if self.find(i) != i || val[i as usize].is_some() {
                continue;
            }
            if self.is_free(i) {
                out.push(i);
            } else {
                fallback.get_or_insert(i);
            }
        }
        fallback
    }

    /// A value for class `r` by `pick`, inside its domain and the bounds from valued
    /// neighbours.
    fn choose(&mut self, r: u32, val: &[Option<u64>], pick: Pick) -> Result<Option<u64>, Stop> {
        let mut d = self.doms[r as usize];
        let w = d.w;
        let wm = crate::term::mask(u32::from(w));
        let reading = |x: u64, g: usize| {
            if g == UNSIGNED { i128::from(x) } else { i128::from(signed(x, u32::from(w))) }
        };
        let mut m = r;
        loop {
            for g in [UNSIGNED, SIGNED] {
                let mut e = self.nodes[m as usize].out_head[g];
                while e != NONE {
                    self.charge(1)?;
                    let edge = self.edges[e as usize];
                    // value(to) <= value(m) + c: m is at least value(to) - c.
                    if let Some(x) = val[self.find(edge.to) as usize] {
                        let Some(b) = bound(w, g, Some(reading(x, g) - edge.c), None) else {
                            return Ok(None);
                        };
                        let Some(nd) = d.meet(&b) else { return Ok(None) };
                        d = nd;
                    }
                    e = edge.next_out;
                }
                let mut e = self.nodes[m as usize].in_head[g];
                while e != NONE {
                    self.charge(1)?;
                    let edge = self.edges[e as usize];
                    // value(m) <= value(from) + c.
                    if let Some(x) = val[self.find(edge.from) as usize] {
                        let Some(b) = bound(w, g, None, Some(reading(x, g) + edge.c)) else {
                            return Ok(None);
                        };
                        let Some(nd) = d.meet(&b) else { return Ok(None) };
                        d = nd;
                    }
                    e = edge.next_in;
                }
            }
            m = self.nodes[m as usize].next;
            if m == r {
                break;
            }
        }
        let mut excluded = Vec::new();
        for &(x, y) in &self.diseqs {
            let (fx, fy) = (self.find(x), self.find(y));
            let other = if fx == r {
                fy
            } else if fy == r {
                fx
            } else {
                continue;
            };
            if let Some(v) = val[other as usize] {
                excluded.push(v);
            }
        }
        let start = match pick {
            Pick::Low => Some((d, true)),
            Pick::High => Some((d, false)),
            Pick::NearZero => match d.meet(&Dom::signed_range(w, 0, i64::MAX >> (64 - u32::from(w)))) {
                Some(nonneg) => Some((nonneg, true)),
                None => Some((d, false)),
            },
        };
        let Some((mut d, upward)) = start else { return Ok(None) };
        for _ in 0..TRIES {
            self.charge(1)?;
            let v = if upward { d.umin } else { d.umax };
            if d.contains(v) && !excluded.contains(&v) {
                return Ok(Some(v));
            }
            let next = if upward {
                if v == wm {
                    return Ok(None);
                }
                d.meet(&Dom::unsigned(w, v + 1, wm))
            } else {
                if v == 0 {
                    return Ok(None);
                }
                d.meet(&Dom::unsigned(w, 0, v - 1))
            };
            match next {
                Some(nd) => d = nd,
                None => return Ok(None),
            }
        }
        Ok(None)
    }

    /// Whether the values satisfy every term: interpreted terms evaluate to their class's
    /// value, applications are functions, lengths are non-negative.
    fn verify(&mut self, values: &[u64]) -> Result<bool, Stop> {
        let mut functions: HashMap<(Op, Vec<u64>), u64> = HashMap::new();
        for i in 0..self.nodes.len() as u32 {
            self.charge(1)?;
            let node = self.nodes[i as usize];
            let v = values[self.find(i) as usize];
            let args = self.arg_list(i);
            if node.op.is_interpreted() {
                let arg_sort = args.first().map_or(node.sort, |&a| self.nodes[a as usize].sort);
                let x = args.first().map_or(0, |&a| values[self.find(a) as usize]);
                let y = args.get(1).map_or(0, |&a| values[self.find(a) as usize]);
                if apply(node.op, node.sort, arg_sort, x, y) != v {
                    self.blame_once(i);
                    return Ok(false);
                }
                continue;
            }
            if let Op::Len(w) = node.op
                && signed(v, u32::from(w)) < 0
            {
                self.blame_once(i);
                return Ok(false);
            }
            if args.is_empty() {
                continue;
            }
            // Applications and lengths are functions of their arguments' values.
            let key = (node.op, args.iter().map(|&a| values[self.find(a) as usize]).collect());
            match functions.get(&key) {
                Some(&other) if other != v => {
                    self.blame_once(i);
                    return Ok(false);
                }
                Some(_) => {}
                None => {
                    functions.insert(key, v);
                }
            }
        }
        Ok(true)
    }
}

/// The domain of values between `lo` and `hi` in reading `g`; `None` when empty.
fn bound(w: u8, g: usize, lo: Option<i128>, hi: Option<i128>) -> Option<Dom> {
    let (min, max) = if g == UNSIGNED {
        (0, i128::from(crate::term::mask(u32::from(w))))
    } else {
        let h = 1i128 << (w - 1);
        (-h, h - 1)
    };
    let lo = lo.unwrap_or(min).max(min);
    let hi = hi.unwrap_or(max).min(max);
    if lo > hi {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(if g == UNSIGNED {
        Dom::unsigned(w, lo as u64, hi as u64)
    } else {
        Dom::signed_range(w, lo as i64, hi as i64)
    })
}
