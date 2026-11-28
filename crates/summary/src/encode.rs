//! The binary encoding of summaries.
//!
//! Layout: the version byte, a table of the distinct names in order of first use, then the
//! summary with names as indexes into the table. Integers are LEB128 varints, signed ones
//! zigzag-encoded; every list is prefixed by its length and every variant by a tag. The
//! encoding of a canonical summary is therefore a function of its value alone.

use std::collections::HashMap;
use std::fmt;

use crate::{
    AccessPath, Atom, Completeness, Conj, Effects, ExnSet, Field, GlobalSet, HeapEdit, HigherOrder,
    IssueKind, Latent, LockEffect, Name, Nullness, Post, Purity, ResEdit, ResOp, Root, SUMMARY_VERSION, Spec,
    Summary, TaintFrom, TaintSummary, TaintTo, TraceKey, Transfer, ValFact, WriteVal,
};

/// Why bytes are not a summary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeError {
    /// The first byte is not [`crate::SUMMARY_VERSION`].
    Version(u8),
    /// The bytes end early.
    Truncated,
    /// A tag, index or length is out of range.
    Invalid,
    /// Bytes are left after the summary.
    Trailing,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(v) => write!(f, "summary encoding version {v} is not supported"),
            Self::Truncated => f.write_str("summary encoding ends early"),
            Self::Invalid => f.write_str("summary encoding is invalid"),
            Self::Trailing => f.write_str("bytes are left after the summary"),
        }
    }
}

impl std::error::Error for DecodeError {}

type Result<T> = std::result::Result<T, DecodeError>;

pub(crate) struct Writer<'a> {
    out: Vec<u8>,
    names: HashMap<&'a str, u32>,
    table: Vec<&'a str>,
}

impl<'a> Writer<'a> {
    fn new() -> Self {
        Self { out: Vec::with_capacity(256), names: HashMap::new(), table: Vec::new() }
    }

    fn u(&mut self, mut n: u64) {
        loop {
            let byte = (n & 0x7f) as u8;
            n >>= 7;
            if n == 0 {
                self.out.push(byte);
                return;
            }
            self.out.push(byte | 0x80);
        }
    }

    fn i(&mut self, n: i64) {
        self.u(((n << 1) ^ (n >> 63)).cast_unsigned());
    }

    fn byte(&mut self, b: u8) {
        self.out.push(b);
    }

    fn len(&mut self, n: usize) {
        self.u(n as u64);
    }

    /// Writes the index of `name` in the table, adding it on first use. Summaries have a
    /// handful of distinct names, which a linear search finds faster than a hash map; the
    /// map takes over for long tables.
    fn name(&mut self, name: &'a str) {
        const LINEAR: usize = 32;
        let found = if self.table.len() <= LINEAR {
            self.table.iter().position(|&n| n == name)
        } else {
            if self.names.is_empty() {
                for (i, &n) in self.table.iter().enumerate() {
                    self.names.insert(n, u32::try_from(i).expect("fewer than 2^32 names"));
                }
            }
            self.names.get(name).map(|&i| i as usize)
        };
        let id = found.unwrap_or_else(|| {
            let id = self.table.len();
            self.table.push(name);
            if !self.names.is_empty() {
                self.names.insert(name, u32::try_from(id).expect("fewer than 2^32 names"));
            }
            id
        });
        self.u(id as u64);
    }
}

struct Reader<'b> {
    bytes: &'b [u8],
    at: usize,
    table: Vec<Name>,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8> {
        let b = *self.bytes.get(self.at).ok_or(DecodeError::Truncated)?;
        self.at += 1;
        Ok(b)
    }

    fn u(&mut self) -> Result<u64> {
        let mut n = 0u64;
        let mut shift = 0;
        loop {
            let b = self.byte()?;
            if shift == 63 && b > 1 {
                return Err(DecodeError::Invalid);
            }
            n |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                // Reject non-minimal encodings, so every value has one encoding.
                if b == 0 && shift > 0 {
                    return Err(DecodeError::Invalid);
                }
                return Ok(n);
            }
            shift += 7;
            if shift > 63 {
                return Err(DecodeError::Invalid);
            }
        }
    }

    fn i(&mut self) -> Result<i64> {
        let n = self.u()?;
        Ok((n >> 1).cast_signed() ^ -((n & 1).cast_signed()))
    }

    fn u16(&mut self) -> Result<u16> {
        u16::try_from(self.u()?).map_err(|_| DecodeError::Invalid)
    }

    fn len(&mut self) -> Result<usize> {
        let n = usize::try_from(self.u()?).map_err(|_| DecodeError::Invalid)?;
        // Every element takes at least one byte.
        if n > self.bytes.len() - self.at {
            return Err(DecodeError::Truncated);
        }
        Ok(n)
    }

    fn bool(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(DecodeError::Invalid),
        }
    }

    fn name(&mut self) -> Result<Name> {
        let id = usize::try_from(self.u()?).map_err(|_| DecodeError::Invalid)?;
        self.table.get(id).cloned().ok_or(DecodeError::Invalid)
    }
}

trait Codec: Sized {
    fn enc<'a>(&'a self, w: &mut Writer<'a>);
    fn dec(r: &mut Reader<'_>) -> Result<Self>;
}

impl<T: Codec> Codec for Vec<T> {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        w.len(self.len());
        for x in self {
            x.enc(w);
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        let n = r.len()?;
        (0..n).map(|_| T::dec(r)).collect()
    }
}

impl<T: Codec> Codec for Option<T> {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            None => w.byte(0),
            Some(x) => {
                w.byte(1);
                x.enc(w);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(if r.bool()? { Some(T::dec(r)?) } else { None })
    }
}

impl<A: Codec, B: Codec> Codec for (A, B) {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.0.enc(w);
        self.1.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok((A::dec(r)?, B::dec(r)?))
    }
}

impl Codec for Name {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        w.name(self);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        r.name()
    }
}

impl Codec for i64 {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        w.i(*self);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        r.i()
    }
}

impl Codec for u64 {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        w.u(*self);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        r.u()
    }
}

impl Codec for Root {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::Receiver => w.byte(0),
            Self::Param(i) => {
                w.byte(1);
                w.u(u64::from(*i));
            }
            Self::Return(i) => {
                w.byte(2);
                w.u(u64::from(*i));
            }
            Self::Global(n) => {
                w.byte(3);
                w.name(n);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Receiver,
            1 => Self::Param(r.u16()?),
            2 => Self::Return(r.u16()?),
            3 => Self::Global(r.name()?),
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for Field {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::Elem => w.byte(0),
            Self::Deref => w.byte(1),
            Self::Name(n) => {
                w.byte(2);
                w.name(n);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Elem,
            1 => Self::Deref,
            2 => Self::Name(r.name()?),
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for AccessPath {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.root.enc(w);
        // Depth and star share one byte: depth * 2 + star.
        w.u((self.fields.len() as u64) << 1 | u64::from(self.star));
        for f in &self.fields {
            f.enc(w);
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        let root = Root::dec(r)?;
        let n = r.u()?;
        let star = n & 1 == 1;
        let depth = usize::try_from(n >> 1).map_err(|_| DecodeError::Invalid)?;
        if depth > r.bytes.len() - r.at {
            return Err(DecodeError::Truncated);
        }
        let fields = (0..depth).map(|_| Field::dec(r)).collect::<Result<_>>()?;
        Ok(Self { root, fields, star })
    }
}

impl Codec for Atom {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::Null(p) => {
                w.byte(0);
                p.enc(w);
            }
            Self::NonNull(p) => {
                w.byte(1);
                p.enc(w);
            }
            Self::Range { path, lo, hi } => {
                w.byte(2);
                path.enc(w);
                w.i(*lo);
                w.i(*hi);
            }
            Self::Congruent { path, rem, modulus } => {
                w.byte(3);
                path.enc(w);
                w.u(*rem);
                w.u(*modulus);
            }
            Self::DiffLe { a, b, c } => {
                w.byte(4);
                a.enc(w);
                b.enc(w);
                w.i(*c);
            }
            Self::Bits { path, mask, value } => {
                w.byte(5);
                path.enc(w);
                w.u(*mask);
                w.u(*value);
            }
            Self::Len { path, lo, hi } => {
                w.byte(6);
                path.enc(w);
                w.i(*lo);
                w.i(*hi);
            }
            Self::State { path, state } => {
                w.byte(7);
                path.enc(w);
                w.name(state);
            }
            Self::Eq(a, b) => {
                w.byte(8);
                a.enc(w);
                b.enc(w);
            }
            Self::Tainted { path, labels } => {
                w.byte(9);
                path.enc(w);
                labels.enc(w);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Null(AccessPath::dec(r)?),
            1 => Self::NonNull(AccessPath::dec(r)?),
            2 => Self::Range { path: AccessPath::dec(r)?, lo: r.i()?, hi: r.i()? },
            3 => Self::Congruent { path: AccessPath::dec(r)?, rem: r.u()?, modulus: r.u()? },
            4 => Self::DiffLe { a: AccessPath::dec(r)?, b: AccessPath::dec(r)?, c: r.i()? },
            5 => Self::Bits { path: AccessPath::dec(r)?, mask: r.u()?, value: r.u()? },
            6 => Self::Len { path: AccessPath::dec(r)?, lo: r.i()?, hi: r.i()? },
            7 => Self::State { path: AccessPath::dec(r)?, state: r.name()? },
            8 => Self::Eq(AccessPath::dec(r)?, AccessPath::dec(r)?),
            9 => Self::Tainted { path: AccessPath::dec(r)?, labels: Vec::dec(r)? },
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for Conj {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.atoms.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { atoms: Vec::dec(r)? })
    }
}

impl Codec for Nullness {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        w.byte(*self as u8);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Unknown,
            1 => Self::NonNull,
            2 => Self::Null,
            3 => Self::MaybeNull,
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for ValFact {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        w.u(u64::from(self.index));
        self.null.enc(w);
        self.range.enc(w);
        self.congruence.enc(w);
        self.bits.enc(w);
        self.equals.enc(w);
        w.byte(u8::from(self.fresh));
        self.types.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            index: r.u16()?,
            null: Nullness::dec(r)?,
            range: Option::dec(r)?,
            congruence: Option::dec(r)?,
            bits: Option::dec(r)?,
            equals: Option::dec(r)?,
            fresh: r.bool()?,
            types: Vec::dec(r)?,
        })
    }
}

impl Codec for WriteVal {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::Unknown => w.byte(0),
            Self::Null => w.byte(1),
            Self::NonNull => w.byte(2),
            Self::Fresh => w.byte(3),
            Self::Path(p) => {
                w.byte(4);
                p.enc(w);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Unknown,
            1 => Self::Null,
            2 => Self::NonNull,
            3 => Self::Fresh,
            4 => Self::Path(AccessPath::dec(r)?),
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for HeapEdit {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::Write { dst, src } => {
                w.byte(0);
                dst.enc(w);
                src.enc(w);
            }
            Self::Free(p) => {
                w.byte(1);
                p.enc(w);
            }
            Self::Escape(p) => {
                w.byte(2);
                p.enc(w);
            }
            Self::Transfer(p) => {
                w.byte(3);
                p.enc(w);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Write { dst: AccessPath::dec(r)?, src: WriteVal::dec(r)? },
            1 => Self::Free(AccessPath::dec(r)?),
            2 => Self::Escape(AccessPath::dec(r)?),
            3 => Self::Transfer(AccessPath::dec(r)?),
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for ResOp {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::Acquire => w.byte(0),
            Self::Release => w.byte(1),
            Self::TakeOwnership => w.byte(2),
            Self::Unknown => w.byte(3),
            Self::ToState(s) => {
                w.byte(4);
                w.name(s);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Acquire,
            1 => Self::Release,
            2 => Self::TakeOwnership,
            3 => Self::Unknown,
            4 => Self::ToState(r.name()?),
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for ResEdit {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.path.enc(w);
        w.name(&self.kind);
        self.op.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { path: AccessPath::dec(r)?, kind: r.name()?, op: ResOp::dec(r)? })
    }
}

impl Codec for LockEffect {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.acquired.enc(w);
        self.released.enc(w);
        self.order.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { acquired: Vec::dec(r)?, released: Vec::dec(r)?, order: Vec::dec(r)? })
    }
}

impl Codec for Post {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.ret.enc(w);
        self.heap.enc(w);
        self.res.enc(w);
        self.locks.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { ret: Vec::dec(r)?, heap: Vec::dec(r)?, res: Vec::dec(r)?, locks: LockEffect::dec(r)? })
    }
}

impl Codec for IssueKind {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::NullDeref => w.byte(0),
            Self::UseAfterFree => w.byte(1),
            Self::DoubleFree => w.byte(2),
            Self::DivZero => w.byte(3),
            Self::OutOfBounds => w.byte(4),
            Self::Overflow => w.byte(5),
            Self::Leak => w.byte(6),
            Self::TypestateViolation => w.byte(7),
            Self::TaintedSink(n) => {
                w.byte(8);
                w.name(n);
            }
            Self::Other(n) => {
                w.byte(9);
                w.name(n);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::NullDeref,
            1 => Self::UseAfterFree,
            2 => Self::DoubleFree,
            3 => Self::DivZero,
            4 => Self::OutOfBounds,
            5 => Self::Overflow,
            6 => Self::Leak,
            7 => Self::TypestateViolation,
            8 => Self::TaintedSink(r.name()?),
            9 => Self::Other(r.name()?),
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for Latent {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.kind.enc(w);
        self.when.enc(w);
        w.byte(self.level);
        w.u(self.trace.0);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { kind: IssueKind::dec(r)?, when: Conj::dec(r)?, level: r.byte()?, trace: TraceKey(r.u()?) })
    }
}

impl Codec for Spec {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.pre.enc(w);
        self.post.enc(w);
        self.exn.enc(w);
        self.latent.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { pre: Conj::dec(r)?, post: Post::dec(r)?, exn: Option::dec(r)?, latent: Vec::dec(r)? })
    }
}

impl Codec for TaintFrom {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::Path(p) => {
                w.byte(0);
                p.enc(w);
            }
            Self::Source(n) => {
                w.byte(1);
                w.name(n);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Path(AccessPath::dec(r)?),
            1 => Self::Source(r.name()?),
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for TaintTo {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        match self {
            Self::Path(p) => {
                w.byte(0);
                p.enc(w);
            }
            Self::Sink(n) => {
                w.byte(1);
                w.name(n);
            }
        }
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(match r.byte()? {
            0 => Self::Path(AccessPath::dec(r)?),
            1 => Self::Sink(r.name()?),
            _ => return Err(DecodeError::Invalid),
        })
    }
}

impl Codec for Transfer {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.from.enc(w);
        self.to.enc(w);
        self.kill.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { from: TaintFrom::dec(r)?, to: TaintTo::dec(r)?, kill: Vec::dec(r)? })
    }
}

impl Codec for HigherOrder {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.target.enc(w);
        self.selector.enc(w);
        self.args.enc(w);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { target: AccessPath::dec(r)?, selector: Option::dec(r)?, args: Vec::dec(r)? })
    }
}

impl Codec for Effects {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.taint.transfers.enc(w);
        self.calls_param.enc(w);
        self.throws.types.enc(w);
        self.reads_globals.names.enc(w);
        self.writes_globals.names.enc(w);
        // The flags of the three "any" lists and the purity in one byte.
        let flags = u8::from(self.taint.any)
            | u8::from(self.throws.any) << 1
            | u8::from(self.reads_globals.all) << 2
            | u8::from(self.writes_globals.all) << 3
            | (self.purity as u8) << 4;
        w.byte(flags);
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        let transfers = Vec::dec(r)?;
        let calls_param = Vec::dec(r)?;
        let throws = Vec::dec(r)?;
        let reads = Vec::dec(r)?;
        let writes = Vec::dec(r)?;
        let flags = r.byte()?;
        let purity = match flags >> 4 {
            0 => Purity::Unknown,
            1 => Purity::Pure,
            2 => Purity::ReadOnly,
            3 => Purity::Writes,
            _ => return Err(DecodeError::Invalid),
        };
        Ok(Self {
            taint: TaintSummary { transfers, any: flags & 1 != 0 },
            calls_param,
            throws: ExnSet { types: throws, any: flags & 2 != 0 },
            reads_globals: GlobalSet { names: reads, all: flags & 4 != 0 },
            writes_globals: GlobalSet { names: writes, all: flags & 8 != 0 },
            purity,
        })
    }
}

impl Codec for Summary {
    fn enc<'a>(&'a self, w: &mut Writer<'a>) {
        self.specs.enc(w);
        self.effects.enc(w);
        w.u(u64::from(self.completeness.unknown_calls));
        w.u(u64::from(self.completeness.flags));
    }
    fn dec(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            specs: Vec::dec(r)?,
            effects: Effects::dec(r)?,
            completeness: Completeness { unknown_calls: r.u16()?, flags: r.u16()? },
        })
    }
}

pub(crate) fn encode(summary: &Summary) -> Vec<u8> {
    let mut w = Writer::new();
    summary.enc(&mut w);
    let table_bytes: usize = w.table.iter().map(|n| n.len() + 2).sum();
    let mut out = Vec::with_capacity(1 + 5 + table_bytes + w.out.len());
    out.push(SUMMARY_VERSION);
    let body = std::mem::take(&mut w.out);
    w.len(w.table.len());
    let table = std::mem::take(&mut w.table);
    for name in table {
        w.len(name.len());
        w.out.extend_from_slice(name.as_bytes());
    }
    out.extend_from_slice(&w.out);
    out.extend_from_slice(&body);
    out
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Summary> {
    let (&version, _) = bytes.split_first().ok_or(DecodeError::Truncated)?;
    if version != SUMMARY_VERSION {
        return Err(DecodeError::Version(version));
    }
    let mut r = Reader { bytes, at: 1, table: Vec::new() };
    let names = r.len()?;
    let mut table = Vec::with_capacity(names);
    for _ in 0..names {
        let n = r.len()?;
        let text = &bytes[r.at..r.at + n];
        r.at += n;
        table.push(Name::from(std::str::from_utf8(text).map_err(|_| DecodeError::Invalid)?));
    }
    r.table = table;
    let summary = Summary::dec(&mut r)?;
    if r.at != bytes.len() {
        return Err(DecodeError::Trailing);
    }
    Ok(summary)
}
