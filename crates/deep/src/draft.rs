//! Building a record in the first phase, with positions that become anchors later.

use std::collections::HashMap;

use tx0_ir::Span;
use tx0_project::Builder;

use crate::record::{Arg, CallRec, Event, EventKind, Fact, KEY_PREFIX, Latent, Need, Record};

/// A record being built, with the spans of its calls and events.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub record: Record,
    call_spans: Vec<Span>,
    event_spans: Vec<Span>,
    /// Calls of the body by their site, to their index in the record.
    sites: HashMap<u32, u16>,
    keep_empty: bool,
}

impl Draft {
    #[must_use]
    pub fn new(key: String, params: u16) -> Self {
        Self { record: Record { key, params, ..Record::default() }, ..Self::default() }
    }

    /// The index of the call with the body's site number `site` in the record, added with
    /// its target and arguments if new. Arguments already known are kept, unknown ones
    /// filled in.
    pub fn call(&mut self, site: u32, target: &str, args: &[Arg], must: bool, span: Span) -> u16 {
        if let Some(&i) = self.sites.get(&site) {
            let call = &mut self.record.calls[usize::from(i)];
            for (have, &new) in call.args.iter_mut().zip(args) {
                if *have == Arg::Unknown {
                    *have = new;
                }
            }
            call.must |= must;
            return i;
        }
        let target = self.record.target(target);
        self.record.calls.push(CallRec { target, args: args.to_vec(), must });
        self.call_spans.push(span);
        let i = u16::try_from(self.record.calls.len() - 1).unwrap_or(u16::MAX);
        self.sites.insert(site, i);
        i
    }

    /// Keeps the record even if it has nothing to say, so that its key resolves.
    pub fn keep_empty(&mut self) {
        self.keep_empty = true;
    }

    /// The index of the call with the body's site number, if the record has it.
    #[must_use]
    pub fn site(&self, site: u32) -> Option<u16> {
        self.sites.get(&site).copied()
    }

    /// The calls of the record with the body's site numbers, in site order.
    #[must_use]
    pub fn sites(&self) -> Vec<(u32, u16)> {
        let mut out: Vec<(u32, u16)> = self.sites.iter().map(|(&s, &i)| (s, i)).collect();
        out.sort_unstable();
        out
    }

    pub fn fact(&mut self, fact: Fact) {
        if !self.record.facts.contains(&fact) {
            self.record.facts.push(fact);
        }
    }

    pub fn latent(&mut self, latent: Latent) {
        if !self.record.latent.contains(&latent) {
            self.record.latent.push(latent);
        }
    }

    /// Adds an event, once per kind and span, and once per kind, variable and needs: the
    /// first use of a pointer after the call that freed it stands for the others.
    pub fn event(&mut self, kind: EventKind, needs: Vec<Need>, name: &str, span: Span) {
        let seen = self.record.events.iter().zip(&self.event_spans).any(|(e, s)| {
            e.kind == kind && (*s == span || (!name.is_empty() && e.name == name && e.needs == needs))
        });
        if seen {
            return;
        }
        self.record.events.push(Event { kind, needs, name: name.to_owned(), anchor: 0 });
        self.event_spans.push(span);
    }

    /// Drops the calls that neither a need nor a caller can use: those with only unknown
    /// arguments that no fact or event names.
    fn prune(&mut self) {
        let mut used = vec![false; self.record.calls.len()];
        let mut mark = |needs: &[Need]| {
            for n in needs {
                let (Need::Released { site, .. } | Need::Fresh { site } | Need::Returns { site, .. }) = *n;
                if let Some(u) = used.get_mut(usize::from(site)) {
                    *u = true;
                }
            }
        };
        for f in &self.record.facts {
            if let Fact::Releases { needs, .. } | Fact::Fresh { needs } = f {
                mark(needs);
            }
        }
        for e in &self.record.events {
            mark(&e.needs);
        }
        for (u, c) in used.iter_mut().zip(&self.record.calls) {
            *u |= c.args.iter().any(|a| !matches!(a, Arg::Unknown | Arg::Local(_)));
        }
        if used.iter().all(|&u| u) {
            return;
        }
        let mut map: Vec<u16> = Vec::with_capacity(used.len());
        let mut next = 0u16;
        for &u in &used {
            map.push(next);
            if u {
                next += 1;
            }
        }
        let renumber = |needs: &mut Vec<Need>| {
            for n in needs {
                let (Need::Released { site, .. } | Need::Fresh { site } | Need::Returns { site, .. }) = n;
                *site = map[usize::from(*site)];
            }
        };
        for f in &mut self.record.facts {
            if let Fact::Releases { needs, .. } | Fact::Fresh { needs } = f {
                renumber(needs);
            }
        }
        for e in &mut self.record.events {
            renumber(&mut e.needs);
        }
        let mut i = 0;
        self.record.calls.retain(|_| {
            i += 1;
            used[i - 1]
        });
        let mut i = 0;
        self.call_spans.retain(|_| {
            i += 1;
            used[i - 1]
        });
        // Targets no call names any more.
        let mut targets: Vec<String> = Vec::new();
        for c in &mut self.record.calls {
            let name = self.record.targets[usize::from(c.target)].clone();
            let position = targets.iter().position(|t| *t == name).unwrap_or_else(|| {
                targets.push(name);
                targets.len() - 1
            });
            c.target = u16::try_from(position).unwrap_or(u16::MAX);
        }
        self.record.targets = targets;
        self.sites.clear();
    }

    /// The finished record, without the calls nothing uses, or `None` if nothing is left.
    #[must_use]
    pub fn finish(mut self) -> Option<(Record, Vec<Span>, Vec<Span>)> {
        self.prune();
        if self.record.is_empty() && !self.keep_empty {
            return None;
        }
        Some((self.record, self.call_spans, self.event_spans))
    }
}

/// The anchor of a call whose place is not in the file.
pub const NO_ANCHOR: u32 = u32::MAX;

/// Adds the records of a file's functions to its summary, turning spans into anchors.
/// `place` gives the place in the file of a span of a body and the symbol around it, or
/// `None` if the span is not in the file; events there are dropped.
pub fn add_records(b: &mut Builder, drafts: Vec<Draft>, place: &dyn Fn(Span) -> Option<(Span, String)>) {
    for draft in drafts {
        let Some((mut record, calls, events)) = draft.finish() else { continue };
        let mut anchor = |span: Span| place(span).map(|(s, symbol)| b.anchor(s.start, s.end, &symbol));
        record.call_anchors = calls.into_iter().map(|s| anchor(s).unwrap_or(NO_ANCHOR)).collect();
        let mut kept = Vec::with_capacity(record.events.len());
        for (mut e, span) in std::mem::take(&mut record.events).into_iter().zip(events) {
            if let Some(a) = anchor(span) {
                e.anchor = a;
                kept.push(e);
            }
        }
        record.events = kept;
        let key = format!("{KEY_PREFIX}{}", record.key);
        b.flow(&key, &record.encode_interface(), &record.encode_local());
    }
}
