//! Summaries and second-phase outcomes as bytes, for the cache.
//!
//! A summary is a sequence of little-endian `u32` words: a header, the string table (the
//! ends of the names, then their text padded to a multiple of four bytes), and one array
//! per kind of record, each a count followed by fixed-size records. Nothing in it is a
//! pointer or depends on the machine, so the bytes can be read in place from a mapped file
//! as well as copied. Decoding checks the structure and never panics: a damaged entry
//! decodes to `None` and is computed again.

use tx0_fingerprint::Fingerprint;

use crate::summary::{
    Anchor, Export, ExportKind, Expr, ExprKind, Family, FlowEntry, Import, Member, MemberKind, Prints, Ref,
    RefKind, Str, Strings, Summary, Super, SuperKind, TypeDecl, TypeKind, Use,
};

const MAGIC: &[u8; 4] = b"tx0s";
/// Part of the cache keys of summaries: a change here must change it.
pub(crate) const VERSION: u32 = 4;

struct Writer(Vec<u8>);

impl Writer {
    fn u32(&mut self, n: u32) {
        self.0.extend_from_slice(&n.to_le_bytes());
    }

    fn len(&mut self, n: usize) {
        self.u32(u32::try_from(n).unwrap_or(u32::MAX));
    }

    fn print(&mut self, f: &Fingerprint) {
        self.0.extend_from_slice(f.as_bytes());
    }

    fn bytes_padded(&mut self, b: &[u8]) {
        self.len(b.len());
        self.0.extend_from_slice(b);
        while !self.0.len().is_multiple_of(4) {
            self.0.push(0);
        }
    }
}

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    pub(crate) fn u32(&mut self) -> Option<u32> {
        let b = self.bytes.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn print(&mut self) -> Option<Fingerprint> {
        let b = self.bytes.get(self.at..self.at + 32)?;
        self.at += 32;
        let mut a = [0u8; 32];
        a.copy_from_slice(b);
        Some(Fingerprint::from_bytes(a))
    }

    pub(crate) fn bytes_padded(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        let b = self.bytes.get(self.at..self.at.checked_add(n)?)?;
        self.at += n.next_multiple_of(4);
        Some(b)
    }

    /// A count of records of `words` words each, checked against what is left.
    fn count(&mut self, words: usize) -> Option<usize> {
        let n = self.u32()? as usize;
        (n.checked_mul(words * 4)? <= self.bytes.len().saturating_sub(self.at)).then_some(n)
    }

    pub(crate) fn done(&self) -> bool {
        self.at == self.bytes.len()
    }
}

pub(crate) fn summary(s: &Summary) -> Vec<u8> {
    let mut w = Writer(Vec::with_capacity(256 + s.strings.text.len() + s.anchors.len() * 16));
    w.0.extend_from_slice(MAGIC);
    w.u32(VERSION);
    w.u32(s.family as u32);
    w.u32(s.flags);
    w.u32(s.module.0);
    w.print(&s.prints.interface);
    w.print(&s.prints.imports);
    w.print(&s.prints.refs);
    w.print(&s.prints.flows);
    w.len(s.strings.ends.len());
    for e in &s.strings.ends {
        w.u32(*e);
    }
    w.bytes_padded(s.strings.text.as_bytes());
    w.len(s.types.len());
    for t in &s.types {
        for n in [
            t.name.0,
            t.outer,
            t.kind as u32,
            t.flags,
            t.supers.0,
            t.supers.1,
            t.members.0,
            t.members.1,
            t.anchor,
            t.tparams.0,
        ] {
            w.u32(n);
        }
    }
    w.len(s.supers.len());
    for x in &s.supers {
        w.u32(x.name.0);
        w.u32(x.kind as u32);
        w.u32(x.generic.0);
    }
    w.len(s.members.len());
    for m in &s.members {
        for n in [m.name.0, m.kind as u32, m.flags, m.ty.0, m.params.0, m.params.1, m.anchor, m.generic.0] {
            w.u32(n);
        }
    }
    w.u32(s.top.0);
    w.u32(s.top.1);
    w.len(s.params.len());
    for p in &s.params {
        w.u32(p.0);
    }
    w.len(s.imports.len());
    for i in &s.imports {
        for n in [i.module.0, i.name.0, i.local.0, i.flags, i.anchor] {
            w.u32(n);
        }
    }
    w.len(s.exports.len());
    for e in &s.exports {
        for n in [e.name.0, e.local.0, e.from.0, e.kind as u32, e.flags, e.anchor] {
            w.u32(n);
        }
    }
    w.len(s.refs.len());
    for r in &s.refs {
        for n in [r.kind as u32, r.ctx, r.owner.0, r.name.0, r.arity, r.anchor] {
            w.u32(n);
        }
    }
    w.len(s.exprs.len());
    for e in &s.exprs {
        for n in [e.kind as u32, e.ctx, e.a, e.text.0, e.args.0, e.args.1] {
            w.u32(n);
        }
    }
    w.len(s.expr_args.len());
    for a in &s.expr_args {
        w.u32(*a);
    }
    w.len(s.uses.len());
    for u in &s.uses {
        for n in [u.kind, u.ctx, u.name.0, u.args.0, u.args.1, u.anchor] {
            w.u32(n);
        }
    }
    w.len(s.anchors.len());
    for a in &s.anchors {
        #[allow(clippy::cast_possible_truncation, reason = "the two halves of the hash")]
        for n in [a.start, a.end, a.line, a.symbol.0, a.text as u32, (a.text >> 32) as u32] {
            w.u32(n);
        }
    }
    w.len(s.flows.len());
    for f in &s.flows {
        for n in [f.key.0, f.interface.0, f.interface.1, f.local.0, f.local.1] {
            w.u32(n);
        }
    }
    w.bytes_padded(&s.flow_bytes);
    w.0
}

/// The prints in the header of an encoded summary, read as [`decode_summary`] reads them.
pub(crate) fn summary_prints(bytes: &[u8]) -> Option<Prints> {
    let mut r = Reader::new(bytes);
    if bytes.get(..4)? != MAGIC {
        return None;
    }
    r.at = 4;
    if r.u32()? != VERSION {
        return None;
    }
    Family::from_u32(r.u32()?)?;
    let _flags = r.u32()?;
    let _module = r.u32()?;
    Some(Prints { interface: r.print()?, imports: r.print()?, refs: r.print()?, flows: r.print()? })
}

#[allow(clippy::too_many_lines, reason = "one block per kind of record, in the order they are written")]
pub(crate) fn decode_summary(bytes: &[u8]) -> Option<Summary> {
    let mut r = Reader::new(bytes);
    if bytes.get(..4)? != MAGIC {
        return None;
    }
    r.at = 4;
    if r.u32()? != VERSION {
        return None;
    }
    let family = Family::from_u32(r.u32()?)?;
    let flags = r.u32()?;
    let module = Str(r.u32()?);
    let prints = Prints { interface: r.print()?, imports: r.print()?, refs: r.print()?, flows: r.print()? };
    let n = r.count(1)?;
    let mut ends = Vec::with_capacity(n);
    for _ in 0..n {
        ends.push(r.u32()?);
    }
    let text = std::str::from_utf8(r.bytes_padded()?).ok()?.to_owned();
    let mut last = 0;
    for &e in &ends {
        if e < last || e as usize > text.len() || !text.is_char_boundary(e as usize) {
            return None;
        }
        last = e;
    }
    let strings = Strings { text, ends };
    let str_ok = |s: u32| (s as usize) < strings.ends.len();

    let n = r.count(10)?;
    let mut types = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.u32()?;
        let outer = r.u32()?;
        let kind = TypeKind::from_u32(r.u32()?)?;
        let t = TypeDecl {
            name: Str(name),
            outer,
            kind,
            flags: r.u32()?,
            supers: (r.u32()?, r.u32()?),
            members: (r.u32()?, r.u32()?),
            anchor: r.u32()?,
            tparams: Str(r.u32()?),
        };
        if !str_ok(name) {
            return None;
        }
        types.push(t);
    }
    let n = r.count(3)?;
    let mut supers = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.u32()?;
        let kind = match r.u32()? {
            1 => SuperKind::Extends,
            2 => SuperKind::Implements,
            _ => return None,
        };
        supers.push(Super { name: Str(name), kind, generic: Str(r.u32()?) });
    }
    let n = r.count(8)?;
    let mut members = Vec::with_capacity(n);
    for _ in 0..n {
        let name = Str(r.u32()?);
        let kind = MemberKind::from_u32(r.u32()?)?;
        members.push(Member {
            name,
            kind,
            flags: r.u32()?,
            ty: Str(r.u32()?),
            params: (r.u32()?, r.u32()?),
            anchor: r.u32()?,
            generic: Str(r.u32()?),
        });
    }
    let top = (r.u32()?, r.u32()?);
    let n = r.count(1)?;
    let mut params = Vec::with_capacity(n);
    for _ in 0..n {
        params.push(Str(r.u32()?));
    }
    let n = r.count(5)?;
    let mut imports = Vec::with_capacity(n);
    for _ in 0..n {
        imports.push(Import {
            module: Str(r.u32()?),
            name: Str(r.u32()?),
            local: Str(r.u32()?),
            flags: r.u32()?,
            anchor: r.u32()?,
        });
    }
    let n = r.count(6)?;
    let mut exports = Vec::with_capacity(n);
    for _ in 0..n {
        let name = Str(r.u32()?);
        let local = Str(r.u32()?);
        let from = Str(r.u32()?);
        let kind = ExportKind::from_u32(r.u32()?)?;
        exports.push(Export { name, local, from, kind, flags: r.u32()?, anchor: r.u32()? });
    }
    let n = r.count(6)?;
    let mut refs = Vec::with_capacity(n);
    for _ in 0..n {
        let kind = RefKind::from_u32(r.u32()?)?;
        refs.push(Ref {
            kind,
            ctx: r.u32()?,
            owner: Str(r.u32()?),
            name: Str(r.u32()?),
            arity: r.u32()?,
            anchor: r.u32()?,
        });
    }
    let n = r.count(6)?;
    let mut exprs = Vec::with_capacity(n);
    for _ in 0..n {
        let kind = ExprKind::from_u32(r.u32()?)?;
        exprs.push(Expr {
            kind,
            ctx: r.u32()?,
            a: r.u32()?,
            text: Str(r.u32()?),
            args: (r.u32()?, r.u32()?),
        });
    }
    let n = r.count(1)?;
    let mut expr_args = Vec::with_capacity(n);
    for _ in 0..n {
        expr_args.push(r.u32()?);
    }
    let n = r.count(6)?;
    let mut uses = Vec::with_capacity(n);
    for _ in 0..n {
        uses.push(Use {
            kind: r.u32()?,
            ctx: r.u32()?,
            name: Str(r.u32()?),
            args: (r.u32()?, r.u32()?),
            anchor: r.u32()?,
        });
    }
    let n = r.count(4)?;
    let mut anchors = Vec::with_capacity(n);
    for _ in 0..n {
        let (start, end, line, symbol) = (r.u32()?, r.u32()?, r.u32()?, Str(r.u32()?));
        let text = u64::from(r.u32()?) | (u64::from(r.u32()?) << 32);
        anchors.push(Anchor { start, end, line, symbol, text });
    }
    let n = r.count(5)?;
    let mut flows = Vec::with_capacity(n);
    for _ in 0..n {
        let key = r.u32()?;
        if !str_ok(key) {
            return None;
        }
        flows.push(FlowEntry { key: Str(key), interface: (r.u32()?, r.u32()?), local: (r.u32()?, r.u32()?) });
    }
    let flow_bytes = r.bytes_padded()?.to_vec();
    if flows.iter().any(|f| {
        f.interface.0 > f.interface.1
            || f.local.0 > f.local.1
            || f.local.1 as usize > flow_bytes.len()
            || f.interface.1 as usize > flow_bytes.len()
    }) {
        return None;
    }
    if !r.done() {
        return None;
    }
    Some(Summary {
        family,
        flags,
        module,
        strings,
        types,
        supers,
        members,
        top,
        params,
        imports,
        exports,
        refs,
        exprs,
        expr_args,
        uses,
        anchors,
        flows,
        flow_bytes,
        prints,
    })
}

impl Summary {
    /// The summary as bytes, see the [module documentation](crate::encode).
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        summary(self)
    }

    /// A summary from bytes written by [`Summary::encode`], or `None` if they are not one.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        decode_summary(bytes)
    }
}
