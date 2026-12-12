//! The flow record of one function and its encoding.
//!
//! A record says, without positions, where what a function reads can end up: which
//! origins (input read in the function, its parameters, results of calls the models do not
//! describe) reach each of its sinks, each argument of those calls, and its results. Every
//! origin carries the kinds it has been sanitized for and whether it went through a call
//! nobody knows. The encoding has two parts: the interface, which callers in other files
//! read and whose fingerprint they depend on, and the local part, which only says where
//! things are, as anchors of the file's summary.

/// Where taint comes from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Origin {
    /// Input read in this function, at the position of the origin's anchor.
    Input,
    /// The parameter with this index; methods count the receiver as parameter 0.
    Param(u16),
    /// The result with this index of the call with this index in [`FlowFn::calls`].
    Ret { call: u16, result: u16 },
}

/// One origin reaching a point, with what happened to it on the way.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Tok {
    /// An index into [`FlowFn::origins`].
    pub origin: u16,
    /// Kinds it is clean for.
    pub removed: u16,
    /// [`UNKNOWN`] and other breadcrumbs.
    pub feats: u8,
}

/// The value passed through a call that neither a model nor a summary describes.
pub const UNKNOWN: u8 = 1;

/// The value is a part of what it was read from: a field, an element, or what a method of
/// the libraries returns from its receiver. Input that a call no model describes passes on
/// must be a part: the request itself handed to a helper of the project or a library is
/// not taken as text of the attacker's choosing.
pub const PART: u8 = 2;

/// The value passed through a call that no model describes before it was a part, see
/// [`PART`]: whatever input it carries must have been a part where it entered.
pub const NEED: u8 = 4;

/// A sink of the function and what reaches it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SinkRec {
    pub kinds: u16,
    /// The call that is the sink, as the models name it, for messages.
    pub callee: String,
    pub toks: Vec<Tok>,
}

/// A call that no model describes, which the second phase may resolve to a function of the
/// project.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CallRec {
    /// How the language pack names the target for resolution.
    pub target: String,
    pub receiver: Vec<Tok>,
    pub args: Vec<Vec<Tok>>,
    /// The result is tested by a branch, as in `if (!isSafe(u)) return`, or returned by a
    /// function that is a check itself: a check the callee makes holds after it.
    pub tested: bool,
    /// Per position, the receiver first, the origins that a check of the value passed there
    /// makes clean: those of the value, without a parameter the value is only a part of,
    /// as `req` is of `req.query.next`.
    pub checkable: Vec<Vec<u16>>,
}

/// How a function that checks its parameters tells its caller the answer, see
/// [`FlowFn::checks`].
pub const CHECK_NONE: u8 = 0;
/// It returns whether the check holds, as `isSafeRedirect(u)` or a Go function returning
/// an error: the check holds where the caller tests the result.
pub const CHECK_RESULT: u8 = 1;
/// It returns nothing and throws where the check fails, as `validatePath(p)`: the check
/// holds after any call.
pub const CHECK_THROWS: u8 = 2;

/// See the [module documentation](self).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct FlowFn {
    /// How the language pack names the function for resolution.
    pub key: String,
    /// The number of parameters, the receiver included.
    pub params: u16,
    pub has_receiver: bool,
    /// The last parameter takes the remaining arguments.
    pub rest: bool,
    pub origins: Vec<Origin>,
    /// One entry per result.
    pub returns: Vec<Vec<Tok>>,
    pub sinks: Vec<SinkRec>,
    pub calls: Vec<CallRec>,
    /// One of [`CHECK_NONE`], [`CHECK_RESULT`] and [`CHECK_THROWS`].
    pub check: u8,
    /// Per parameter, the kinds of sinks a check of the function makes it clean for: a
    /// guard of the parameter or of a value computed from it, as `new URI(u).getHost()`
    /// against an allow-list. Empty unless [`Self::check`] says how the answer comes back.
    pub checks: Vec<u16>,
    /// The anchors of the origins (only those of [`Origin::Input`] are meaningful), the
    /// sinks and the calls, in the order of their lists.
    pub origin_anchors: Vec<u32>,
    pub sink_anchors: Vec<u32>,
    pub call_anchors: Vec<u32>,
}

/// The version of the encoding, its first byte.
pub const VERSION: u8 = 3;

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

    fn len(&mut self, n: usize) {
        self.n(n as u64);
    }

    fn str(&mut self, s: &str) {
        self.len(s.len());
        self.0.extend_from_slice(s.as_bytes());
    }

    fn toks(&mut self, toks: &[Tok]) {
        self.len(toks.len());
        for t in toks {
            self.n(u64::from(t.origin));
            self.n(u64::from(t.removed));
            self.n(u64::from(t.feats));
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

    fn toks(&mut self) -> Option<Vec<Tok>> {
        let n = self.len()?;
        (0..n)
            .map(|_| {
                Some(Tok { origin: self.u16()?, removed: self.u16()?, feats: u8::try_from(self.n()?).ok()? })
            })
            .collect()
    }

    fn anchors(&mut self) -> Option<Vec<u32>> {
        let n = self.len()?;
        (0..n).map(|_| self.u32()).collect()
    }
}

impl FlowFn {
    /// The interface: everything but the key and the anchors.
    #[must_use]
    pub fn encode_interface(&self) -> Vec<u8> {
        let mut w = Writer(vec![VERSION]);
        w.n(u64::from(self.params));
        w.n(u64::from(u8::from(self.has_receiver) | (u8::from(self.rest) << 1)));
        w.len(self.origins.len());
        for o in &self.origins {
            match *o {
                Origin::Input => w.n(0),
                Origin::Param(i) => {
                    w.n(1);
                    w.n(u64::from(i));
                }
                Origin::Ret { call, result } => {
                    w.n(2);
                    w.n(u64::from(call));
                    w.n(u64::from(result));
                }
            }
        }
        w.len(self.returns.len());
        for r in &self.returns {
            w.toks(r);
        }
        w.len(self.sinks.len());
        for s in &self.sinks {
            w.n(u64::from(s.kinds));
            w.str(&s.callee);
            w.toks(&s.toks);
        }
        w.len(self.calls.len());
        for c in &self.calls {
            w.str(&c.target);
            w.toks(&c.receiver);
            w.len(c.args.len());
            for a in &c.args {
                w.toks(a);
            }
            w.n(u64::from(c.tested));
            w.len(c.checkable.len());
            for list in &c.checkable {
                w.len(list.len());
                for &o in list {
                    w.n(u64::from(o));
                }
            }
        }
        w.n(u64::from(self.check));
        w.len(self.checks.len());
        for &k in &self.checks {
            w.n(u64::from(k));
        }
        w.0
    }

    /// The local part: the anchors.
    #[must_use]
    pub fn encode_local(&self) -> Vec<u8> {
        let mut w = Writer(Vec::new());
        for list in [&self.origin_anchors, &self.sink_anchors, &self.call_anchors] {
            w.len(list.len());
            for &a in list {
                w.n(u64::from(a));
            }
        }
        w.0
    }

    /// Reads a record from its key and parts. `None` if they are not of this version.
    #[must_use]
    pub fn decode(key: &str, interface: &[u8], local: &[u8]) -> Option<Self> {
        let mut r = Reader(interface);
        if r.n()? != u64::from(VERSION) {
            return None;
        }
        let params = r.u16()?;
        let flags = r.n()?;
        let n = r.len()?;
        let mut origins = Vec::with_capacity(n);
        for _ in 0..n {
            origins.push(match r.n()? {
                0 => Origin::Input,
                1 => Origin::Param(r.u16()?),
                2 => Origin::Ret { call: r.u16()?, result: r.u16()? },
                _ => return None,
            });
        }
        let n = r.len()?;
        let returns = (0..n).map(|_| r.toks()).collect::<Option<Vec<_>>>()?;
        let n = r.len()?;
        let mut sinks = Vec::with_capacity(n);
        for _ in 0..n {
            sinks.push(SinkRec { kinds: r.u16()?, callee: r.str()?, toks: r.toks()? });
        }
        let n = r.len()?;
        let mut calls = Vec::with_capacity(n);
        for _ in 0..n {
            let target = r.str()?;
            let receiver = r.toks()?;
            let k = r.len()?;
            let args = (0..k).map(|_| r.toks()).collect::<Option<Vec<_>>>()?;
            let tested = r.n()? != 0;
            let n = r.len()?;
            let mut checkable = Vec::with_capacity(n);
            for _ in 0..n {
                let k = r.len()?;
                checkable.push((0..k).map(|_| r.u16()).collect::<Option<Vec<_>>>()?);
            }
            calls.push(CallRec { target, receiver, args, tested, checkable });
        }
        let check = u8::try_from(r.n()?).ok()?;
        let n = r.len()?;
        let checks = (0..n).map(|_| r.u16()).collect::<Option<Vec<_>>>()?;
        if !r.0.is_empty() {
            return None;
        }
        let mut l = Reader(local);
        let origin_anchors = l.anchors()?;
        let sink_anchors = l.anchors()?;
        let call_anchors = l.anchors()?;
        Some(Self {
            key: key.to_owned(),
            params,
            has_receiver: flags & 1 != 0,
            rest: flags & 2 != 0,
            origins,
            returns,
            sinks,
            calls,
            check,
            checks,
            origin_anchors,
            sink_anchors,
            call_anchors,
        })
    }

    /// The values a call passes for parameter `param` of a function shaped like `self`.
    #[must_use]
    pub fn param_inputs<'c>(&self, call: &'c CallRec, param: u16) -> Vec<&'c [Tok]> {
        let mut out = Vec::new();
        let mut i = usize::from(param);
        if self.has_receiver {
            if i == 0 {
                out.push(call.receiver.as_slice());
                return out;
            }
            i -= 1;
        }
        let positional = usize::from(self.params) - usize::from(self.has_receiver);
        if self.rest && i + 1 == positional {
            out.extend(call.args.iter().skip(i).map(Vec::as_slice));
        } else if let Some(a) = call.args.get(i) {
            out.push(a.as_slice());
        }
        out
    }

    /// The parameter of a function shaped like `self` that the argument at `position` of a
    /// call fills: `None` for the receiver, `Some(i)` for argument `i`.
    #[must_use]
    pub fn param_of(&self, position: Option<usize>) -> Option<u16> {
        match position {
            None => self.has_receiver.then_some(0),
            Some(i) => {
                let offset = usize::from(self.has_receiver);
                let positional = usize::from(self.params) - offset;
                let index = if self.rest && positional > 0 { i.min(positional - 1) } else { i };
                (index < positional).then(|| u16::try_from(index + offset).ok()).flatten()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_round_trip() {
        let tok = Tok { origin: 1, removed: 4, feats: UNKNOWN };
        let f = FlowFn {
            key: "a|f".into(),
            params: 2,
            has_receiver: true,
            rest: false,
            origins: vec![Origin::Input, Origin::Param(1), Origin::Ret { call: 0, result: 0 }],
            returns: vec![vec![tok]],
            sinks: vec![SinkRec { kinds: 1, callee: "db.Query".into(), toks: vec![tok] }],
            calls: vec![CallRec {
                target: "L|g".into(),
                receiver: Vec::new(),
                args: vec![vec![tok]],
                tested: true,
                checkable: vec![Vec::new(), vec![0]],
            }],
            check: CHECK_RESULT,
            checks: vec![0, 4],
            origin_anchors: vec![7, 0, 0],
            sink_anchors: vec![8],
            call_anchors: vec![9],
        };
        let back = FlowFn::decode("a|f", &f.encode_interface(), &f.encode_local());
        assert_eq!(back.as_ref(), Some(&f));
        assert_eq!(FlowFn::decode("a|f", &[9], &[]), None);
    }
}
