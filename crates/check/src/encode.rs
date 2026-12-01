//! Analyses in a compact binary encoding, for the cache.
//!
//! The encoding is private to the cache: its domain is part of every cache key, so a change
//! here starts a new namespace instead of misreading old entries. An entry starts with a
//! magic number and a version, so an entry of another format is never misread either.
//!
//! Numbers are LEB128 varints. Every string is stored once in a table at the start and
//! referred to by its position, since rule ids, paths and messages repeat within a file.
//! Spans are a start and a length. Anything that does not decode exactly, including bytes
//! left over at the end, gives `None`, and the file is analysed again.

use std::collections::HashMap;

use tx0_diagnostics::suppress::{Date, Directive, Problem, Reach};
use tx0_diagnostics::{Applicability, Edit, Finding, Fix, Label, Severity, Span};
use tx0_fingerprint::{Fingerprint, varint};
use tx0_rule::Analysis;

pub(crate) const DOMAIN: &str = "tx0 check analysis v3";

const MAGIC: &[u8; 4] = b"tx0a";
const VERSION: u8 = 7;

/// Writes the body first, collecting strings, then puts the table in front.
#[derive(Default)]
struct Encoder<'a> {
    body: Vec<u8>,
    strings: Vec<&'a str>,
    positions: HashMap<&'a str, usize>,
}

impl<'a> Encoder<'a> {
    fn number(&mut self, n: u64) {
        varint::put(&mut self.body, n);
    }

    fn count(&mut self, n: usize) {
        self.number(n as u64);
    }

    fn string(&mut self, s: &'a str) {
        let next = self.strings.len();
        let position = *self.positions.entry(s).or_insert(next);
        if position == next {
            self.strings.push(s);
        }
        self.count(position);
    }

    fn optional(&mut self, s: Option<&'a str>) {
        match s {
            None => self.number(0),
            Some(s) => {
                self.number(1);
                self.string(s);
            }
        }
    }

    fn span(&mut self, span: Span) {
        self.number(span.start.into());
        self.number((span.end - span.start).into());
    }

    fn date(&mut self, date: Date) {
        self.number(date.year.into());
        self.number(date.month.into());
        self.number(date.day.into());
    }

    fn finding(&mut self, f: &'a Finding) {
        self.string(&f.rule);
        self.number(match f.severity {
            Severity::Error => 0,
            Severity::Warning => 1,
            Severity::Note => 2,
        });
        self.string(&f.path);
        self.span(f.span);
        self.string(&f.message);
        self.count(f.labels.len());
        for label in &f.labels {
            self.span(label.span);
            self.string(&label.message);
        }
        self.count(f.notes.len());
        for note in &f.notes {
            self.string(note);
        }
        match &f.fix {
            None => self.number(0),
            Some(fix) => {
                self.number(1);
                self.string(&fix.description);
                self.number(match fix.applicability {
                    Applicability::Safe => 0,
                    Applicability::Unsafe => 1,
                    Applicability::Suggestion => 2,
                });
                self.count(fix.edits.len());
                for edit in &fix.edits {
                    self.span(edit.span);
                    self.string(&edit.replacement);
                }
            }
        }
        self.body.extend_from_slice(f.identity.as_bytes());
    }

    fn directive(&mut self, d: &'a Directive) {
        self.count(d.rules.len());
        for rule in &d.rules {
            self.string(rule);
        }
        self.optional(d.reason.as_deref());
        match d.until {
            None => self.number(0),
            Some(until) => {
                self.number(1);
                self.date(until);
            }
        }
        match d.reach {
            Reach::File => self.number(0),
            Reach::Line(line) => self.number(u64::from(line) + 1),
        }
        self.span(d.span);
    }

    fn problem(&mut self, p: &'a Problem) {
        match p {
            Problem::Malformed { span, message } => {
                self.number(0);
                self.span(*span);
                self.string(message);
            }
            Problem::MissingReason { span } => {
                self.number(1);
                self.span(*span);
            }
            Problem::Expired { span, until } => {
                self.number(2);
                self.span(*span);
                self.date(*until);
            }
            Problem::Unused { span } => {
                self.number(3);
                self.span(*span);
            }
        }
    }
}

pub(crate) fn analysis(a: &Analysis) -> Vec<u8> {
    let mut e = Encoder::default();
    e.count(a.findings.len());
    for finding in &a.findings {
        e.finding(finding);
    }
    e.count(a.lines.len());
    for &line in &a.lines {
        e.number(line.into());
    }
    e.count(a.starts.len());
    for &(finding, line) in &a.starts {
        e.number(finding.into());
        e.number(line.into());
    }
    e.count(a.directives.len());
    for directive in &a.directives {
        e.directive(directive);
    }
    e.count(a.problems.len());
    for problem in &a.problems {
        e.problem(problem);
    }
    e.number(a.syntax_errors as u64);
    // Positions are sorted by offset: each offset as the distance from the previous one.
    e.count(a.positions.len());
    let mut previous = 0;
    for (offset, position) in &a.positions {
        e.number(u64::from(offset.wrapping_sub(previous)));
        e.number(position.line.into());
        e.number(position.column_utf8.into());
        e.number(position.column_utf16.into());
        previous = *offset;
    }
    e.number(a.unparsable.map_or(0, |percent| u64::from(percent) + 1));
    e.number(u64::from(a.minified));
    e.number(u64::from(a.templated));

    let size: usize = e.strings.iter().map(|s| s.len() + 2).sum();
    let mut out = Vec::with_capacity(MAGIC.len() + 1 + 4 + size + e.body.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    varint::put(&mut out, e.strings.len() as u64);
    for s in &e.strings {
        varint::put(&mut out, s.len() as u64);
        out.extend_from_slice(s.as_bytes());
    }
    out.extend_from_slice(&e.body);
    out
}

struct Decoder<'a> {
    bytes: &'a [u8],
    at: usize,
    strings: Vec<&'a str>,
}

impl<'a> Decoder<'a> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    fn number(&mut self) -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            n |= u64::from(b & 0x7f).checked_shl(shift)?;
            if b & 0x80 == 0 {
                // A number has one encoding: no trailing zero groups, no lost bits.
                let canonical = (b != 0 || shift == 0) && (shift < 63 || b <= 1);
                return canonical.then_some(n);
            }
        }
        None
    }

    fn u32(&mut self) -> Option<u32> {
        u32::try_from(self.number()?).ok()
    }

    /// A count of items, each of which takes at least one byte, so that a damaged count
    /// cannot ask for more memory than the entry has bytes.
    fn count(&mut self) -> Option<usize> {
        let n = usize::try_from(self.number()?).ok()?;
        (n <= self.bytes.len() - self.at).then_some(n)
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let slice = self.bytes.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(slice)
    }

    fn string(&mut self) -> Option<String> {
        let position = usize::try_from(self.number()?).ok()?;
        self.strings.get(position).map(|s| (*s).to_owned())
    }

    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = self.count()?;
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
            items.push(item(self)?);
        }
        Some(items)
    }

    fn span(&mut self) -> Option<Span> {
        let start = self.u32()?;
        let end = start.checked_add(self.u32()?)?;
        Some(Span::new(start, end))
    }

    fn date(&mut self) -> Option<Date> {
        let date = Date {
            year: u16::try_from(self.number()?).ok()?,
            month: u8::try_from(self.number()?).ok()?,
            day: u8::try_from(self.number()?).ok()?,
        };
        // The dates suppressions can name, and no others.
        (Date::parse(&date.to_string()) == Some(date)).then_some(date)
    }

    fn finding(&mut self) -> Option<Finding> {
        let rule = self.string()?;
        let severity = match self.number()? {
            0 => Severity::Error,
            1 => Severity::Warning,
            2 => Severity::Note,
            _ => return None,
        };
        let path = self.string()?;
        let span = self.span()?;
        let message = self.string()?;
        let labels = self.list(|d| Some(Label { span: d.span()?, message: d.string()? }))?;
        let notes = self.list(Self::string)?;
        let fix = match self.number()? {
            0 => None,
            1 => Some(Fix {
                description: self.string()?,
                applicability: match self.number()? {
                    0 => Applicability::Safe,
                    1 => Applicability::Unsafe,
                    2 => Applicability::Suggestion,
                    _ => return None,
                },
                edits: self.list(|d| Some(Edit { span: d.span()?, replacement: d.string()? }))?,
            }),
            _ => return None,
        };
        let identity = Fingerprint::from_bytes(self.take(32)?.try_into().ok()?);
        Some(Finding { rule, severity, path, span, message, labels, notes, fix, identity })
    }

    fn directive(&mut self) -> Option<Directive> {
        Some(Directive {
            rules: self.list(Self::string)?,
            reason: match self.number()? {
                0 => None,
                1 => Some(self.string()?),
                _ => return None,
            },
            until: match self.number()? {
                0 => None,
                1 => Some(self.date()?),
                _ => return None,
            },
            reach: match self.number()? {
                0 => Reach::File,
                line => Reach::Line(u32::try_from(line - 1).ok()?),
            },
            span: self.span()?,
        })
    }

    fn problem(&mut self) -> Option<Problem> {
        Some(match self.number()? {
            0 => Problem::Malformed { span: self.span()?, message: self.string()? },
            1 => Problem::MissingReason { span: self.span()? },
            2 => Problem::Expired { span: self.span()?, until: self.date()? },
            3 => Problem::Unused { span: self.span()? },
            _ => return None,
        })
    }
}

/// Reads what [`analysis`] wrote. Anything else gives `None`.
pub(crate) fn decode(bytes: &[u8]) -> Option<Analysis> {
    let mut d = Decoder { bytes, at: 0, strings: Vec::new() };
    if d.take(MAGIC.len())? != MAGIC || d.byte()? != VERSION {
        return None;
    }
    let count = d.count()?;
    let mut strings = Vec::with_capacity(count);
    for _ in 0..count {
        let len = usize::try_from(d.number()?).ok()?;
        strings.push(std::str::from_utf8(d.take(len)?).ok()?);
    }
    d.strings = strings;
    let analysis = Analysis {
        findings: d.list(Decoder::finding)?,
        lines: d.list(Decoder::u32)?,
        starts: d.list(|d| Some((d.u32()?, d.u32()?)))?,
        directives: d.list(Decoder::directive)?,
        problems: d.list(Decoder::problem)?,
        syntax_errors: usize::try_from(d.number()?).ok()?,
        positions: {
            let count = d.count()?;
            let mut positions = Vec::with_capacity(count.min(d.bytes.len()));
            let mut previous: u32 = 0;
            for _ in 0..count {
                let offset = previous.wrapping_add(d.u32()?);
                let position = tx0_diagnostics::Position {
                    line: d.u32()?,
                    column_utf8: d.u32()?,
                    column_utf16: d.u32()?,
                };
                positions.push((offset, position));
                previous = offset;
            }
            positions
        },
        unparsable: match d.number()? {
            0 => None,
            n => Some(u8::try_from(n - 1).ok()?),
        },
        minified: match d.number()? {
            0 => false,
            1 => true,
            _ => return None,
        },
        templated: match d.number()? {
            0 => false,
            1 => true,
            _ => return None,
        },
    };
    (d.at == bytes.len()).then_some(analysis)
}
