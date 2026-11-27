//! A compact binary encoding of measures for the cache: variable-length integers, token
//! hashes as four bytes each and token lines as differences.

use crate::{FileMetrics, Function, TokenStream};

#[derive(Default)]
pub(crate) struct Writer {
    pub(crate) bytes: Vec<u8>,
}

impl Writer {
    pub(crate) fn number(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.bytes.push(u8::try_from(n & 0x7f).unwrap_or(0) | 0x80);
            n >>= 7;
        }
        self.bytes.push(u8::try_from(n).unwrap_or(0));
    }

    fn text(&mut self, s: &str) {
        self.number(s.len() as u64);
        self.bytes.extend_from_slice(s.as_bytes());
    }
}

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub(crate) fn number(&mut self) -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.bytes.split_first()?;
            self.bytes = rest;
            n |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(n);
            }
        }
        None
    }

    pub(crate) fn small(&mut self) -> Option<u32> {
        u32::try_from(self.number()?).ok()
    }

    fn text(&mut self) -> Option<String> {
        let len = usize::try_from(self.number()?).ok()?;
        let (text, rest) = self.bytes.split_at_checked(len)?;
        self.bytes = rest;
        String::from_utf8(text.to_vec()).ok()
    }

    fn raw_u32(&mut self) -> Option<u32> {
        let (bytes, rest) = self.bytes.split_first_chunk::<4>()?;
        self.bytes = rest;
        Some(u32::from_le_bytes(*bytes))
    }

    pub(crate) fn raw_u64(&mut self) -> Option<u64> {
        let (bytes, rest) = self.bytes.split_first_chunk::<8>()?;
        self.bytes = rest;
        Some(u64::from_le_bytes(*bytes))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

pub(crate) fn metrics(m: &FileMetrics) -> Vec<u8> {
    let mut w = Writer::default();
    for n in [m.lines, m.code, m.comments, m.complexity, m.nesting] {
        w.number(n.into());
    }
    w.number(m.functions.len() as u64);
    for f in &m.functions {
        w.text(&f.name);
        w.number(f.line.into());
        w.number(f.end_line.saturating_sub(f.line).into());
        for n in [f.length, f.params, f.complexity, f.nesting] {
            w.number(n.into());
        }
    }
    w.bytes
}

pub(crate) fn read_metrics(bytes: &[u8]) -> Option<FileMetrics> {
    let mut r = Reader::new(bytes);
    let mut m = FileMetrics {
        lines: r.small()?,
        code: r.small()?,
        comments: r.small()?,
        complexity: r.small()?,
        nesting: r.small()?,
        functions: Vec::new(),
    };
    let count = usize::try_from(r.number()?).ok()?;
    m.functions.reserve(count.min(bytes.len()));
    for _ in 0..count {
        let name = r.text()?;
        let line = r.small()?;
        m.functions.push(Function {
            name,
            line,
            end_line: line.checked_add(r.small()?)?,
            length: r.small()?,
            params: r.small()?,
            complexity: r.small()?,
            nesting: r.small()?,
        });
    }
    r.is_empty().then_some(m)
}

pub(crate) fn tokens(t: &TokenStream) -> Vec<u8> {
    let mut w = Writer::default();
    w.number(t.hashes.len() as u64);
    w.bytes.reserve(t.hashes.len() * 5);
    for h in &t.hashes {
        w.bytes.extend_from_slice(&h.to_le_bytes());
    }
    let mut previous = 0;
    for &line in &t.lines {
        w.number(line.saturating_sub(previous).into());
        previous = line;
    }
    w.bytes
}

pub(crate) fn read_tokens(bytes: &[u8]) -> Option<TokenStream> {
    let mut r = Reader::new(bytes);
    let count = usize::try_from(r.number()?).ok()?;
    if count > bytes.len() / 4 {
        return None;
    }
    let mut t = TokenStream { hashes: Vec::with_capacity(count), lines: Vec::with_capacity(count) };
    for _ in 0..count {
        t.hashes.push(r.raw_u32()?);
    }
    let mut line = 0u32;
    for _ in 0..count {
        line = line.checked_add(r.small()?)?;
        t.lines.push(line);
    }
    r.is_empty().then_some(t)
}
