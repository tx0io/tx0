//! The glue between flow records and the two phases of a check.
//!
//! In the first phase a language pack lowers the bodies of a file, computes their records
//! with [`analyze`](crate::analyze) and stores them in the file's project summary with
//! [`add_flows`]. In the second phase a [`TaintRule`] per kind of sink composes the
//! records of the checked file with those of the functions its calls reach, which it finds
//! through the project view by the keys that the pack's [`Resolve`] gives, and reports
//! each flow with its trace: places in the same file as labels, the rest as notes.

use std::collections::HashMap;
use std::sync::Arc;

use tx0_config::RuleInfo;
use tx0_fingerprint::Fingerprint;
use tx0_ir::Span;
use tx0_project::{Builder, ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use crate::eval::{Env, Fid, Options, Step};
use crate::flow::Spans;
use crate::model::Kinds;
use crate::record::FlowFn;
use crate::solve::findings;

thread_local! {
    static DECODED: std::cell::RefCell<Decoded> = std::cell::RefCell::new(HashMap::new());
}

/// Records by the fingerprint of their file's summary and their index.
type Decoded = HashMap<(Fingerprint, u32), Option<Arc<FlowFn>>>;

/// Decoded records kept per thread before the cache starts over.
const DECODED_LIMIT: usize = 100_000;

/// Calls that resolve to more functions than this are not followed.
const MAX_TARGETS: usize = 8;

/// Adds the records of a file's bodies to its summary, turning positions into anchors.
/// `symbol` names the code around a position for findings.
pub fn add_flows(b: &mut Builder, flows: Vec<(FlowFn, Spans)>, symbol: &dyn Fn(Span) -> String) {
    add_flows_aliased(b, flows.into_iter().map(|(f, s)| (f, s, Vec::new())).collect(), symbol);
}

/// [`add_flows`] for records that calls may also find by further keys, such as the method
/// of an interface that a class implements. Each alias shares the record and its anchors,
/// so a flow found through either key is reported once.
pub fn add_flows_aliased(
    b: &mut Builder,
    flows: Vec<(FlowFn, Spans, Vec<String>)>,
    symbol: &dyn Fn(Span) -> String,
) {
    for (mut f, spans, aliases) in flows {
        if f.sinks.is_empty()
            && f.calls.is_empty()
            && f.returns.iter().all(Vec::is_empty)
            && f.checks.is_empty()
        {
            continue;
        }
        let mut anchor = |span: Span| {
            if span == Span::default() { 0 } else { b.anchor(span.start, span.end, &symbol(span)) }
        };
        f.origin_anchors = spans.origins.iter().map(|&s| anchor(s)).collect();
        f.sink_anchors = spans.sinks.iter().map(|&s| anchor(s)).collect();
        f.call_anchors = spans.calls.iter().map(|&s| anchor(s)).collect();
        let (interface, local) = (f.encode_interface(), f.encode_local());
        b.flow(&f.key, &interface, &local);
        for alias in aliases {
            b.flow(&alias, &interface, &local);
        }
    }
}

/// How a language pack finds the functions a call may reach.
pub trait Resolve: Send + Sync {
    /// The keys of records the call target `target` of the function `from` (a key, in the
    /// file being checked or another) may mean. Every key found is a target.
    fn candidates(
        &self,
        cx: &mut ProjectContext<'_>,
        from_file: u32,
        from: &str,
        target: &str,
    ) -> Vec<String>;
}

/// One rule per kind of sink and language. See the [module documentation](self).
pub struct TaintRule {
    info: RuleInfo,
    kind: Kinds,
    /// What reaches the sink, for messages: `an SQL query`.
    what: &'static str,
    resolve: &'static dyn Resolve,
    options: Options,
    /// Reports only flows through calls, for a pack whose rules of one function already
    /// report the rest.
    across_only: bool,
}

impl std::fmt::Debug for TaintRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaintRule").field("id", &self.info.id).finish_non_exhaustive()
    }
}

impl TaintRule {
    #[must_use]
    pub fn new(info: RuleInfo, kind: Kinds, what: &'static str, resolve: &'static dyn Resolve) -> Self {
        // Values are followed across functions and files: the deepest analysis.
        Self {
            info: info.at_depth(tx0_config::Depth::Deep),
            kind,
            what,
            resolve,
            options: Options::default(),
            across_only: false,
        }
    }

    /// Also follows values through calls nobody describes.
    #[must_use]
    pub fn through_unknown(mut self) -> Self {
        self.options.through_unknown = true;
        self
    }

    /// Also starts flows in a function that reads input through a method of a value it
    /// holds, see [`Options::held_readers`].
    #[must_use]
    pub fn starts_at_held_readers(mut self) -> Self {
        self.options.held_readers = true;
        self
    }
}

impl TaintRule {
    /// Reports only flows that pass through a call of the project, for packs whose rules
    /// of one function report flows that stay inside it.
    #[must_use]
    pub fn across_functions_only(mut self) -> Self {
        self.across_only = true;
        self
    }
}

impl Rule for TaintRule {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }

    fn reads_flows(&self) -> bool {
        true
    }
}

struct ProjectEnv<'c, 'a> {
    cx: &'c mut ProjectContext<'a>,
    resolve: &'static dyn Resolve,
    decoded: HashMap<Fid, Option<Arc<FlowFn>>>,
}

impl Env for ProjectEnv<'_, '_> {
    fn record(&mut self, f: Fid) -> Option<Arc<FlowFn>> {
        if let Some(r) = self.decoded.get(&f) {
            return r.clone();
        }
        // The rules of all kinds read the same records: decoded once per thread, by the
        // content of the file and the index of the record.
        let key = (self.cx.content_print(f.0), f.1);
        let r = DECODED.with_borrow_mut(|cache| {
            if let Some(r) = cache.get(&key) {
                return r.clone();
            }
            let r = self
                .cx
                .flow(f.0, f.1)
                .and_then(|(key, interface, local)| FlowFn::decode(key, interface, local))
                .map(Arc::new);
            if cache.len() >= DECODED_LIMIT {
                cache.clear();
            }
            cache.insert(key, r.clone());
            r
        });
        self.decoded.insert(f, r.clone());
        r
    }

    /// The rules of one check of a file run one after another and share the dependencies
    /// they record (see [`ProjectContext::check_id`]), so the walk of one serves the others;
    /// rules that resolve differently do not share it.
    fn walk(&mut self, file: u32) -> Option<[u64; 3]> {
        let resolve = std::ptr::from_ref(self.resolve).cast::<()>() as usize as u64;
        Some([self.cx.check_id(), u64::from(file), resolve])
    }

    fn solved(&mut self, kind: Kinds, options: Options) -> Option<Arc<crate::solve::Solved>> {
        // Summaries depend on the kind, the options and the calls the resolver finds.
        let resolve = std::ptr::from_ref(self.resolve).cast::<()>() as usize;
        let name = format!("tx0 taint solved {} {} {resolve:x}", kind.0, options.through_unknown);
        Some(self.cx.shared(&name, crate::solve::Solved::default))
    }

    fn shared_work(&mut self, units: u64) {
        self.cx.add_shared_work(units);
    }

    fn resolve(&mut self, from: Fid, target: &str) -> Vec<Fid> {
        let Some(rec) = self.record(from) else { return Vec::new() };
        let mut out: Vec<Fid> = Vec::new();
        for key in self.resolve.candidates(self.cx, from.0, &rec.key, target) {
            for &f in self.cx.flows(&key) {
                if !out.contains(&f) {
                    out.push(f);
                }
            }
            if out.len() > MAX_TARGETS {
                return Vec::new();
            }
        }
        out
    }
}

/// `Type.method` of a key, for messages: the part after the last `|` or `#`.
fn short(key: &str) -> String {
    let name = key.rsplit(['|', '#']).next().unwrap_or(key);
    let name = name.split('/').next().unwrap_or(name);
    let owner =
        key.split('#').next().filter(|_| key.contains('#')).map(|c| c.rsplit('.').next().unwrap_or(c));
    match owner {
        Some(o) if name == "<init>" => format!("new {o}"),
        Some(o) => format!("{o}.{name}"),
        None => name.to_owned(),
    }
}

impl ProjectRule for TaintRule {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let count = u32::try_from(summary.flows.len()).unwrap_or(u32::MAX);
        if count == 0 {
            return;
        }
        let file = cx.file();
        let flows = {
            let mut env = ProjectEnv { cx, resolve: self.resolve, decoded: HashMap::new() };
            findings(&mut env, file, count, self.kind, self.options)
        };
        for flow in flows {
            if self.across_only
                && !flow.trace.iter().any(|h| matches!(h.what, Step::Call(_) | Step::Return(_)))
            {
                continue;
            }
            let mut labels = Vec::new();
            let mut notes = Vec::new();
            for hop in &flow.trace {
                let text = match &hop.what {
                    Step::Source => "input enters here".to_owned(),
                    Step::Call(key) => format!("passed to `{}`", short(key)),
                    Step::Return(key) => format!("returned by `{}`", short(key)),
                    Step::Sink(callee) => format!("reaches `{callee}`"),
                };
                if hop.file == file {
                    if hop.anchor != flow.anchor {
                        labels.push((hop.anchor, text));
                    }
                } else {
                    notes.push(format!("{text} in {}", cx.path_of(hop.file)));
                }
            }
            let message = format!("input reaches {} through `{}`", self.what, flow.sink);
            let mut report = cx.report(flow.anchor, message).by_code();
            for (anchor, text) in labels {
                report = report.label(anchor, text);
            }
            for note in notes {
                report = report.note(note);
            }
            report.emit();
        }
    }
}
