//! The rules of the second phase that report what [`Eval`] finds.

use std::collections::HashMap;
use std::rc::Rc;

use tx0_config::RuleInfo;
use tx0_fingerprint::Fingerprint;
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};
use tx0_taint::Resolve;

use crate::eval::{Env, Eval, Fid, Found, MAX_TARGETS};
use crate::record::{Cond, EventKind, KEY_PREFIX, Record};

thread_local! {
    static DECODED: std::cell::RefCell<Decoded> = std::cell::RefCell::new(HashMap::new());
}

/// Records by the fingerprint of their file's summary and their index.
type Decoded = HashMap<(Fingerprint, u32), Option<Rc<Record>>>;

/// Decoded records kept per thread before the cache starts over.
const DECODED_LIMIT: usize = 100_000;

/// One rule per kind of finding and language. Its `check` in the first phase does nothing.
pub struct DeepRule {
    info: RuleInfo,
    kind: EventKind,
    resolve: &'static dyn Resolve,
    same_file_first: bool,
}

impl std::fmt::Debug for DeepRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeepRule").field("id", &self.info.id).finish_non_exhaustive()
    }
}

impl DeepRule {
    #[must_use]
    pub fn new(info: RuleInfo, kind: EventKind, resolve: &'static dyn Resolve) -> Self {
        // The rule reads the records of other files, after all files are read.
        Self { info: info.at_depth(tx0_config::Depth::Deep), kind, resolve, same_file_first: false }
    }

    /// Where a call resolves to functions in its own file and in others, keeps only those
    /// in its own file, as C's linkage does for a program built from the file.
    #[must_use]
    pub fn same_file_first(mut self) -> Self {
        self.same_file_first = true;
        self
    }
}

impl Rule for DeepRule {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }

    /// The deep records live among the flow records of summaries.
    fn reads_flows(&self) -> bool {
        true
    }
}

struct ProjectEnv<'c, 'a> {
    cx: &'c mut ProjectContext<'a>,
    resolve: &'static dyn Resolve,
    same_file_first: bool,
    decoded: HashMap<Fid, Option<Rc<Record>>>,
}

impl Env for ProjectEnv<'_, '_> {
    fn record(&mut self, f: Fid) -> Option<Rc<Record>> {
        if let Some(r) = self.decoded.get(&f) {
            return r.clone();
        }
        let key = (self.cx.content_print(f.0), f.1);
        let r = DECODED.with_borrow_mut(|cache| {
            if let Some(r) = cache.get(&key) {
                return r.clone();
            }
            let r = self
                .cx
                .flow(f.0, f.1)
                .and_then(|(key, interface, local)| Record::decode(key, interface, local))
                .map(Rc::new);
            if cache.len() >= DECODED_LIMIT {
                cache.clear();
            }
            cache.insert(key, r.clone());
            r
        });
        self.decoded.insert(f, r.clone());
        r
    }

    fn resolve(&mut self, from: Fid, target: &str) -> Vec<Fid> {
        let Some(rec) = self.record(from) else { return Vec::new() };
        let mut out: Vec<Fid> = Vec::new();
        for key in self.resolve.candidates(self.cx, from.0, &rec.key, target) {
            for &f in self.cx.flows(&format!("{KEY_PREFIX}{key}")) {
                if !out.contains(&f) {
                    out.push(f);
                }
            }
            if out.len() > MAX_TARGETS {
                return Vec::new();
            }
        }
        if self.same_file_first && out.iter().any(|f| f.0 == from.0) {
            out.retain(|f| f.0 == from.0);
        }
        out
    }
}

/// How a call target or record key names a function in messages: `pkg.Function` for Go
/// (`P|path|Function`), `Class.method` for Java (`Q|Class|method/2` or
/// `pkg.Class#method/2`), the name alone otherwise.
#[must_use]
pub fn short(key: &str) -> String {
    let strip = |name: &str| name.split('/').next().unwrap_or(name).to_owned();
    let simple = |ty: &str| ty.rsplit(['.', '$']).next().unwrap_or(ty).to_owned();
    let parts: Vec<&str> = key.split('|').collect();
    match parts.as_slice() {
        ["P", path, name] if name.contains('.') => (*name).to_owned(),
        ["P", path, name] => format!("{}.{name}", path.rsplit('/').next().unwrap_or(path)),
        ["Q", ty, name] => match strip(name).as_str() {
            "<init>" => format!("new {}", simple(ty)),
            n => format!("{}.{n}", simple(ty)),
        },
        ["L" | "S" | "U", name] => strip(name),
        _ => match key.rsplit_once('#') {
            Some((class, name)) => {
                format!("{}.{}", simple(class.rsplit('|').next().unwrap_or(class)), strip(name))
            }
            None => strip(key.rsplit('|').next().unwrap_or(key)),
        },
    }
}

fn ordinal(n: u16) -> String {
    match n {
        0 => "first".into(),
        1 => "second".into(),
        2 => "third".into(),
        3 => "fourth".into(),
        _ => format!("argument {}", n + 1),
    }
}

fn message(found: &Found) -> (String, String) {
    let callee = short(&found.callee);
    let name = &found.name;
    let through = if found.through.is_empty() {
        String::new()
    } else {
        let names: Vec<String> = found.through.iter().map(|t| format!("`{}`", short(t))).collect();
        format!(", through {}", names.join(" and "))
    };
    match (found.kind, found.when) {
        (EventKind::UseAfterFree, _) => (
            format!("`{name}` is used after `{callee}` freed it"),
            format!("`{callee}` frees the memory its argument points to on every path that returns"),
        ),
        (EventKind::DoubleFree, _) => (
            format!("`{name}` is freed again after `{callee}` freed it"),
            format!("`{callee}` frees the memory its argument points to on every path that returns"),
        ),
        (EventKind::Leak, _) => (
            format!("the memory `{callee}` allocated for `{name}` is not freed on this path"),
            format!("`{callee}` returns a new allocation on every path that does not return null"),
        ),
        (EventKind::DivZero, None) if name.is_empty() => (
            format!("the result of `{callee}` divides here, and it can be 0"),
            format!("`{callee}` returns 0 on some path, and nothing here checks the result"),
        ),
        (EventKind::OutOfBounds, None) if name.is_empty() => (
            format!("the result of `{callee}` is used as an index here, and it can be -1"),
            format!("`{callee}` returns -1 when it finds nothing, and nothing here checks the result"),
        ),
        (EventKind::DivZero, None) => (
            format!("`{name}` divides here, and `{callee}` can return 0"),
            format!("`{callee}` returns 0 on some path, and nothing here checks the result"),
        ),
        (EventKind::OutOfBounds, None) => (
            format!("`{name}` is used as an index here, and `{callee}` can return -1"),
            format!("`{callee}` returns -1 on some path, and nothing here checks the result"),
        ),
        (EventKind::DivZero, Some(Cond::Zero(p))) => (
            format!("`{callee}` divides by its {} argument, which is 0 here", ordinal(p)),
            format!(
                "the division is on every path through `{callee}`{through} and nothing there checks the divisor"
            ),
        ),
        (EventKind::OutOfBounds, Some(Cond::Negative(p))) => (
            format!("`{callee}` uses its {} argument as an index, and it is negative here", ordinal(p)),
            format!(
                "the index is used on every path through `{callee}`{through} and nothing there checks it"
            ),
        ),
        (EventKind::OutOfBounds, Some(Cond::PastEnd { index, array })) => (
            format!(
                "`{callee}` indexes its {} argument with its {}, which is the length of the array here",
                ordinal(array),
                ordinal(index)
            ),
            format!(
                "the last valid index is one less than the length; the index is used on every path through `{callee}`{through}"
            ),
        ),
        (kind, when) => (format!("{kind:?} {when:?}"), String::new()),
    }
}

impl ProjectRule for DeepRule {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let count = u32::try_from(summary.flows.len()).unwrap_or(u32::MAX);
        let any =
            (0..summary.flows.len()).any(|i| summary.flow_key(&summary.flows[i]).starts_with(KEY_PREFIX));
        if !any {
            return;
        }
        let file = cx.file();
        let found = {
            let mut env = ProjectEnv {
                cx,
                resolve: self.resolve,
                same_file_first: self.same_file_first,
                decoded: HashMap::new(),
            };
            Eval::new(&mut env).findings(file, count, &[self.kind])
        };
        for f in found {
            let (text, note) = message(&f);
            let mut report = cx.report(f.anchor, text);
            if !note.is_empty() {
                report = report.note(note);
            }
            report.emit();
        }
    }
}
