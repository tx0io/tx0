//! The record of one function and its encoding.
//!
//! A record has two halves, as the flow records of `tx0-taint` do. The interface is what
//! callers read: what the function does to its parameters and its result on every path
//! ([`Fact`]), the issues it has if a caller passes certain values ([`Latent`]), and the
//! calls it makes with what it passes ([`CallRec`]), so that callers can see through it to
//! its callees. The local half is what only the function's own file reads: the
//! [`Event`]s that become findings once the callees they depend on are known, and the
//! anchors of the file's summary where they are.
//!
//! Records share the table of flow records of a file summary with the taint records. Their
//! keys start with [`KEY_PREFIX`] and their interface with [`MAGIC`], which no taint record
//! starts with, so neither kind of reader mistakes one for the other.

use tx0_summary::IssueKind;

/// The first number of every interface encoding.
pub const MAGIC: u64 = 0x4d32;

/// Starts the key of every record, before the key the language pack gives the function.
pub const KEY_PREFIX: &str = "\u{1}deep|";

/// Starts the target name of a call of a library function that returns -1 when it finds
/// nothing; the rest is the name for messages. No record has such a key.
pub const MINUS_ONE: &str = "=-1|";

/// Conditions of an [`Event`] or a [`Fact`] on what a callee does.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Need {
    /// The callee of call `site` releases its argument `arg` on every path that returns.
    Released { site: u16, arg: u16 },
    /// The callee of call `site` returns a fresh allocation on every path that returns
    /// something other than null.
    Fresh { site: u16 },
    /// The callee of call `site` returns the integer `value` on some path.
    Returns { site: u16, value: i64 },
}

/// What a function does on every path that returns normally, if the callees it names do
/// their part.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Fact {
    /// Releases the memory its parameter `param` points to.
    Releases { param: u16, needs: Vec<Need> },
    /// Returns a fresh allocation, or null.
    Fresh { needs: Vec<Need> },
    /// Returns the integer `value` on some path, as a literal.
    Returns { value: i64 },
}

/// A condition on the values a caller passes, over parameters by position.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Cond {
    /// The parameter is zero.
    Zero(u16),
    /// The parameter `index` is at least the length of the parameter `array`.
    PastEnd { index: u16, array: u16 },
    /// The parameter, used as an index, is negative.
    Negative(u16),
}

/// An issue the function has on every path that returns, if the caller passes values that
/// satisfy `when`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Latent {
    pub kind: IssueKind,
    pub when: Cond,
}

/// What a call passes, as far as a callee's [`Cond`] can use it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Arg {
    Unknown,
    /// An integer constant.
    Int(i64),
    /// The caller's parameter, unchanged.
    Param(u16),
    /// The length of the caller's parameter.
    LenOf(u16),
    /// The length of the caller's local value with this number, which only the caller's
    /// own file can relate to other arguments.
    LenOfLocal(u32),
    /// The caller's local value with this number.
    Local(u32),
}

/// A call to a function the language pack can name for the second phase.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CallRec {
    /// The index of the target in [`Record::targets`].
    pub target: u16,
    pub args: Vec<Arg>,
    /// The call is made on every path that returns normally.
    pub must: bool,
}

/// The kind of an [`Event`], which decides the rule that reports it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EventKind {
    /// Memory is read or written after it was released.
    UseAfterFree,
    /// Memory is released after it was released.
    DoubleFree,
    /// An allocation is lost when the function returns.
    Leak,
    /// A divisor may be zero.
    DivZero,
    /// An index may be out of bounds.
    OutOfBounds,
}

/// A finding in the function's own file, once its needs hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Event {
    pub kind: EventKind,
    /// All must hold.
    pub needs: Vec<Need>,
    /// The name of the variable, for messages.
    pub name: String,
    /// Where to report, an anchor of the file's summary.
    pub anchor: u32,
}

/// See the [module documentation](self).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Record {
    /// How the language pack names the function, without [`KEY_PREFIX`].
    pub key: String,
    /// Parameters, the receiver not counted.
    pub params: u16,
    pub facts: Vec<Fact>,
    pub latent: Vec<Latent>,
    /// How the second phase finds the target of each call site the record names.
    pub targets: Vec<String>,
    /// Call sites by their index in a [`Need`]; each names its target.
    pub calls: Vec<CallRec>,
    pub events: Vec<Event>,
    /// Anchors of the calls, by their index.
    pub call_anchors: Vec<u32>,
}

impl Record {
    /// Whether callers or the file have any use for the record.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.facts.is_empty() && self.latent.is_empty() && self.events.is_empty() && self.calls.is_empty()
    }

    /// The index of a call site's target in [`Record::targets`], added if new.
    pub fn target(&mut self, name: &str) -> u16 {
        if let Some(i) = self.targets.iter().position(|t| t == name) {
            return u16::try_from(i).unwrap_or(u16::MAX);
        }
        self.targets.push(name.to_owned());
        u16::try_from(self.targets.len() - 1).unwrap_or(u16::MAX)
    }

    /// The part callers in other files read.
    #[must_use]
    pub fn encode_interface(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.n(MAGIC);
        w.n(u64::from(self.params));
        w.len(self.facts.len());
        for f in &self.facts {
            match f {
                Fact::Releases { param, needs } => {
                    w.n(0);
                    w.n(u64::from(*param));
                    w.needs(needs);
                }
                Fact::Fresh { needs } => {
                    w.n(1);
                    w.needs(needs);
                }
                Fact::Returns { value } => {
                    w.n(2);
                    w.i(*value);
                }
            }
        }
        w.len(self.latent.len());
        for l in &self.latent {
            w.n(kind_code(&l.kind));
            w.cond(l.when);
        }
        w.len(self.targets.len());
        for t in &self.targets {
            w.str(t);
        }
        w.len(self.calls.len());
        for c in &self.calls {
            w.n(u64::from(c.target));
            w.n(u64::from(c.must));
            w.len(c.args.len());
            for a in &c.args {
                w.arg(*a);
            }
        }
        w.0
    }

    /// The part only the function's own file reads.
    #[must_use]
    pub fn encode_local(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.len(self.events.len());
        for e in &self.events {
            w.n(event_code(e.kind));
            w.needs(&e.needs);
            w.str(&e.name);
            w.n(u64::from(e.anchor));
        }
        w.len(self.call_anchors.len());
        for &a in &self.call_anchors {
            w.n(u64::from(a));
        }
        w.0
    }

    /// Decodes a record from its key and the two halves; `None` if they are not a record
    /// of this crate.
    #[must_use]
    pub fn decode(key: &str, interface: &[u8], local: &[u8]) -> Option<Self> {
        let key = key.strip_prefix(KEY_PREFIX)?.to_owned();
        let mut r = Reader(interface);
        if r.n()? != MAGIC {
            return None;
        }
        let params = r.u16()?;
        let mut facts = Vec::new();
        for _ in 0..r.len()? {
            facts.push(match r.n()? {
                0 => Fact::Releases { param: r.u16()?, needs: r.needs()? },
                1 => Fact::Fresh { needs: r.needs()? },
                2 => Fact::Returns { value: r.i()? },
                _ => return None,
            });
        }
        let mut latent = Vec::new();
        for _ in 0..r.len()? {
            latent.push(Latent { kind: kind_of(r.n()?)?, when: r.cond()? });
        }
        let mut targets = Vec::new();
        for _ in 0..r.len()? {
            targets.push(r.str()?);
        }
        let mut calls = Vec::new();
        for _ in 0..r.len()? {
            let target = r.u16()?;
            let must = r.n()? != 0;
            let mut args = Vec::new();
            for _ in 0..r.len()? {
                args.push(r.arg()?);
            }
            calls.push(CallRec { target, args, must });
        }
        if !r.0.is_empty() {
            return None;
        }
        let mut r = Reader(local);
        let mut events = Vec::new();
        for _ in 0..r.len()? {
            let kind = event_of(r.n()?)?;
            let needs = r.needs()?;
            let name = r.str()?;
            let anchor = r.u32()?;
            events.push(Event { kind, needs, name, anchor });
        }
        let mut call_anchors = Vec::new();
        for _ in 0..r.len()? {
            call_anchors.push(r.u32()?);
        }
        Some(Self { key, params, facts, latent, targets, calls, events, call_anchors })
    }
}

fn kind_code(kind: &IssueKind) -> u64 {
    match kind {
        IssueKind::DivZero => 0,
        IssueKind::OutOfBounds => 1,
        IssueKind::Overflow => 2,
        _ => 3,
    }
}

fn kind_of(code: u64) -> Option<IssueKind> {
    Some(match code {
        0 => IssueKind::DivZero,
        1 => IssueKind::OutOfBounds,
        2 => IssueKind::Overflow,
        _ => return None,
    })
}

fn event_code(kind: EventKind) -> u64 {
    match kind {
        EventKind::UseAfterFree => 0,
        EventKind::DoubleFree => 1,
        EventKind::Leak => 2,
        EventKind::DivZero => 3,
        EventKind::OutOfBounds => 4,
    }
}

fn event_of(code: u64) -> Option<EventKind> {
    Some(match code {
        0 => EventKind::UseAfterFree,
        1 => EventKind::DoubleFree,
        2 => EventKind::Leak,
        3 => EventKind::DivZero,
        4 => EventKind::OutOfBounds,
        _ => return None,
    })
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn n(&mut self, mut n: u64) {
        loop {
            let byte = (n & 0x7f) as u8;
            n >>= 7;
            if n == 0 {
                self.0.push(byte);
                return;
            }
            self.0.push(byte | 0x80);
        }
    }

    /// A signed number, zigzag-encoded.
    fn i(&mut self, v: i64) {
        self.n(((v << 1) ^ (v >> 63)).cast_unsigned());
    }

    fn len(&mut self, n: usize) {
        self.n(n as u64);
    }

    fn str(&mut self, s: &str) {
        self.len(s.len());
        self.0.extend_from_slice(s.as_bytes());
    }

    fn needs(&mut self, needs: &[Need]) {
        self.len(needs.len());
        for n in needs {
            match *n {
                Need::Released { site, arg } => {
                    self.n(0);
                    self.n(u64::from(site));
                    self.n(u64::from(arg));
                }
                Need::Fresh { site } => {
                    self.n(1);
                    self.n(u64::from(site));
                }
                Need::Returns { site, value } => {
                    self.n(2);
                    self.n(u64::from(site));
                    self.i(value);
                }
            }
        }
    }

    fn cond(&mut self, c: Cond) {
        match c {
            Cond::Zero(p) => {
                self.n(0);
                self.n(u64::from(p));
            }
            Cond::PastEnd { index, array } => {
                self.n(1);
                self.n(u64::from(index));
                self.n(u64::from(array));
            }
            Cond::Negative(p) => {
                self.n(2);
                self.n(u64::from(p));
            }
        }
    }

    fn arg(&mut self, a: Arg) {
        match a {
            Arg::Unknown => self.n(0),
            Arg::Int(v) => {
                self.n(1);
                self.i(v);
            }
            Arg::Param(p) => {
                self.n(2);
                self.n(u64::from(p));
            }
            Arg::LenOf(p) => {
                self.n(3);
                self.n(u64::from(p));
            }
            Arg::LenOfLocal(v) => {
                self.n(4);
                self.n(u64::from(v));
            }
            Arg::Local(v) => {
                self.n(5);
                self.n(u64::from(v));
            }
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn n(&mut self) -> Option<u64> {
        let mut out = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.0.split_first()?;
            self.0 = rest;
            out |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(out);
            }
        }
        None
    }

    fn i(&mut self) -> Option<i64> {
        let n = self.n()?;
        Some((n >> 1).cast_signed() ^ -(n & 1).cast_signed())
    }

    fn u16(&mut self) -> Option<u16> {
        u16::try_from(self.n()?).ok()
    }

    fn u32(&mut self) -> Option<u32> {
        u32::try_from(self.n()?).ok()
    }

    fn len(&mut self) -> Option<usize> {
        let n = usize::try_from(self.n()?).ok()?;
        (n <= self.0.len().max(1) * 8).then_some(n)
    }

    fn str(&mut self) -> Option<String> {
        let n = self.len()?;
        if n > self.0.len() {
            return None;
        }
        let (s, rest) = self.0.split_at(n);
        self.0 = rest;
        String::from_utf8(s.to_vec()).ok()
    }

    fn needs(&mut self) -> Option<Vec<Need>> {
        let mut out = Vec::new();
        for _ in 0..self.len()? {
            out.push(match self.n()? {
                0 => Need::Released { site: self.u16()?, arg: self.u16()? },
                1 => Need::Fresh { site: self.u16()? },
                2 => Need::Returns { site: self.u16()?, value: self.i()? },
                _ => return None,
            });
        }
        Some(out)
    }

    fn cond(&mut self) -> Option<Cond> {
        Some(match self.n()? {
            0 => Cond::Zero(self.u16()?),
            1 => Cond::PastEnd { index: self.u16()?, array: self.u16()? },
            2 => Cond::Negative(self.u16()?),
            _ => return None,
        })
    }

    fn arg(&mut self) -> Option<Arg> {
        Some(match self.n()? {
            0 => Arg::Unknown,
            1 => Arg::Int(self.i()?),
            2 => Arg::Param(self.u16()?),
            3 => Arg::LenOf(self.u16()?),
            4 => Arg::LenOfLocal(self.u32()?),
            5 => Arg::Local(self.u32()?),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let r = Record {
            key: "c|g|drop".into(),
            params: 2,
            facts: vec![
                Fact::Releases { param: 0, needs: vec![Need::Released { site: 1, arg: 0 }] },
                Fact::Fresh { needs: vec![] },
                Fact::Returns { value: -1 },
            ],
            latent: vec![
                Latent { kind: IssueKind::DivZero, when: Cond::Zero(1) },
                Latent { kind: IssueKind::OutOfBounds, when: Cond::Negative(1) },
                Latent { kind: IssueKind::OutOfBounds, when: Cond::PastEnd { index: 1, array: 0 } },
            ],
            targets: vec!["free_all".into()],
            calls: vec![CallRec {
                target: 0,
                args: vec![
                    Arg::Int(-5),
                    Arg::Param(1),
                    Arg::LenOf(0),
                    Arg::Unknown,
                    Arg::LenOfLocal(7),
                    Arg::Local(3),
                ],
                must: true,
            }],
            events: vec![Event {
                kind: EventKind::DoubleFree,
                needs: vec![Need::Fresh { site: 0 }, Need::Returns { site: 0, value: i64::MIN }],
                name: "p".into(),
                anchor: 4,
            }],
            call_anchors: vec![3],
        };
        let key = format!("{KEY_PREFIX}{}", r.key);
        let back = Record::decode(&key, &r.encode_interface(), &r.encode_local());
        assert_eq!(back.as_ref(), Some(&r));
        assert!(Record::decode("c|g|drop", &r.encode_interface(), &r.encode_local()).is_none());
        // A taint record starts with its version, 2.
        assert!(Record::decode(&key, &[2, 0, 0], &[]).is_none());
    }
}
