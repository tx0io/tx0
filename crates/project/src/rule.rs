//! Rules of the second phase: they read the project view, and what they read is recorded.
//!
//! A [`ProjectRule`] checks one file, like a rule of the first phase, but it sees the
//! summaries of all files of its family through a [`ProjectContext`]. Every question it asks
//! that reaches beyond the file's own summary, such as what a type name means, what the
//! supertypes of a type are or what a module exports, is recorded as a [`DepKey`] with the
//! fingerprint of the answer. The [`Outcome`] of a file keeps these dependencies with its
//! findings.
//!
//! An outcome is reused while the file's own summary is unchanged (its fingerprint is part
//! of the cache key) and every recorded dependency still has the same fingerprint, which
//! [`still_valid`] checks against the current view. Editing a body changes no summary, so
//! no other file is checked again; changing a signature invalidates exactly the outcomes
//! that read that declaration.
//!
//! Findings refer to the file by the index of an [`Anchor`](crate::summary::Anchor) rather
//! than by position, and positions are filled in from the current summary when the outcome
//! is rendered. An outcome thus stays valid when code above a declaration moves.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, RwLock};

use tx0_config::{ParamValue, RuleInfo};
use tx0_diagnostics::{Finding, INTERNAL_RULE, Label, Severity, Span, identity};
use tx0_fingerprint::{Domain, Fingerprint, StableHasher};

use crate::encode::Reader;
use crate::modules::ExportSet;
use crate::summary::{Import, NONE, Summary, TypeDecl};
use crate::view::{Project, Resolved, TypeId};

/// A check that reads the project view. See the [module documentation](self).
pub trait ProjectRule: Send + Sync {
    /// Reports findings in the file of `cx`. Like a rule of the first phase, a rule must
    /// depend only on what `cx` gives it.
    fn check_project(&self, cx: &mut ProjectContext<'_>);
}

/// What a dependency reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DepKind {
    /// A type declaration with its members: `index` is the declaration.
    Decl = 1,
    /// The resolved supertypes of a type declaration.
    Supers = 2,
    /// The direct subtypes of a type declaration.
    Subtypes = 3,
    /// What the type name `name` means inside the type `index` of the file.
    Resolve = 4,
    /// The files that import `index` of the file may mean.
    Targets = 5,
    /// What a module exports.
    Exports = 6,
    /// The imports of other files that may mean the file.
    Importers = 7,
    /// The cycle of imports the file is in.
    Cycle = 8,
    /// Whether a specifier that is not a relative path may name the file.
    Aliased = 9,
    /// Everything other files can see of the file.
    Interface = 10,
    /// The flow records with the key `name`, wherever they are: `path` is the file that
    /// asked.
    Flows = 11,
    /// The imports of the file.
    Imports = 12,
    /// The directories a Go import path `name` may mean. Like the kinds below, it does not
    /// depend on `path`, the file that asked.
    Package = 13,
    /// The declarations named after the `|` of `name` in the Go package directory before it.
    Declared = 14,
    /// The method set of the Go type `dir|Type` in `name`.
    MethodSet = 15,
    /// The Go types whose method set has the method `name`.
    Implementers = 16,
    /// The files that create values of the type `name`: `dir|Type` for Go, a qualified name
    /// for Java.
    Created = 17,
    /// The lambdas and anonymous classes for the Java type `name`, see
    /// [`crate::calls`].
    Functions = 18,
    /// The Java types of the project that name the type `name` outside the project as a
    /// direct supertype.
    ExternalSubtypes = 19,
}

impl DepKind {
    fn from_u32(n: u32) -> Option<Self> {
        Some(match n {
            1 => Self::Decl,
            2 => Self::Supers,
            3 => Self::Subtypes,
            4 => Self::Resolve,
            5 => Self::Targets,
            6 => Self::Exports,
            7 => Self::Importers,
            8 => Self::Cycle,
            9 => Self::Aliased,
            10 => Self::Interface,
            11 => Self::Flows,
            12 => Self::Imports,
            13 => Self::Package,
            14 => Self::Declared,
            15 => Self::MethodSet,
            16 => Self::Implementers,
            17 => Self::Created,
            18 => Self::Functions,
            19 => Self::ExternalSubtypes,
            _ => return None,
        })
    }
}

/// A question asked of the project view, in a form that stays meaningful across runs: files
/// by path, never by an index that depends on the other files.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DepKey {
    pub kind: DepKind,
    pub path: Arc<str>,
    pub index: u32,
    pub name: Box<str>,
}

/// One finding of the second phase, before it has a position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub rule: String,
    pub anchor: u32,
    pub message: String,
    pub notes: Vec<String>,
    /// Related places in the same file: anchors with what happens there.
    pub labels: Vec<(u32, String)>,
    /// Whether the identity counts the code at the anchor outside any symbol, see
    /// [`PendingReport::by_code`].
    pub by_code: bool,
}

/// What the rules of the second phase found in one file and what they read to find it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub deps: Vec<(DepKey, Fingerprint)>,
    pub findings: Vec<Pending>,
    /// The work the rules took on the file, as the budget counts it, without what they did
    /// for all files of the view ([`Project::shared_work`]): the same whichever thread and
    /// in whatever order the files were checked. A rule that ran out of its budget counts
    /// the whole budget.
    pub work: u64,
}

/// What a rule of the second phase sees while it checks one file.
pub struct ProjectContext<'a> {
    project: &'a Project,
    file: u32,
    rule: &'a RuleInfo,
    params: &'a BTreeMap<String, ParamValue>,
    deps: &'a mut BTreeMap<DepKey, Fingerprint>,
    findings: &'a mut Vec<Pending>,
    /// See [`ProjectContext::check_id`].
    check: u64,
}

/// The id of the next check of a file.
static NEXT_CHECK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl std::fmt::Debug for ProjectContext<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectContext")
            .field("path", &self.path())
            .field("rule", &self.rule.id)
            .finish_non_exhaustive()
    }
}

/// Runs `f` with a context for questions about `file` outside any rule, as the call targets
/// of the file's functions ask them, and gives its result with what it read.
pub fn with_context<R>(
    project: &Project,
    file: u32,
    f: impl FnOnce(&mut ProjectContext<'_>) -> R,
) -> (R, Vec<(DepKey, Fingerprint)>) {
    static INFO: std::sync::OnceLock<RuleInfo> = std::sync::OnceLock::new();
    let info = INFO.get_or_init(|| RuleInfo {
        id: "tx0/core:calls".to_owned(),
        tier: tx0_config::Tier::Strict,
        level: tx0_config::Level::Off,
        tags: Vec::new(),
        params: Vec::new(),
        summary: String::new(),
        version: 1,
        depth: tx0_config::Depth::Project,
    });
    let params = BTreeMap::new();
    let mut deps = BTreeMap::new();
    let mut findings = Vec::new();
    let mut cx = ProjectContext {
        project,
        file,
        rule: info,
        params: &params,
        deps: &mut deps,
        findings: &mut findings,
        check: NEXT_CHECK.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
    };
    let out = f(&mut cx);
    (out, deps.into_iter().collect())
}

impl<'a> ProjectContext<'a> {
    /// What the rules keep under `name` for all files of this check, see [`Project::shared`].
    /// What a rule derives from it must depend only on what it reads through this context,
    /// so that its dependencies are recorded as if it had derived it alone.
    pub fn shared<T: std::any::Any + Send + Sync>(&self, name: &str, make: impl FnOnce() -> T) -> Arc<T> {
        self.project.shared(name, make)
    }

    /// Counts `units` of work done for all files of the check, such as solving a function
    /// once for every file that reaches it; see [`Project::add_shared_work`]. Whatever
    /// thread does a piece first counts it, the same amount, and no other.
    pub fn add_shared_work(&self, units: u64) {
        self.project.add_shared_work(units);
    }

    pub(crate) fn record(&mut self, kind: DepKind, file: u32, index: u32, name: &str) {
        // Every question to the view counts, as the work of the rules on the second phase.
        tx0_budget::check();
        let key = DepKey { kind, path: Arc::clone(self.project.path(file)), index, name: name.into() };
        if !self.deps.contains_key(&key) {
            let print = dep_print(self.project, &key);
            self.deps.insert(key, print);
        }
    }

    /// The index of the file being checked.
    #[must_use]
    pub fn file(&self) -> u32 {
        self.file
    }

    /// Whether the view holds every file of the project, so that what no file of it does,
    /// such as importing a name, is done by no file. A check of some files, such as the
    /// changed ones, sees only those.
    #[must_use]
    pub fn sees_whole_project(&self) -> bool {
        !self.project.partial()
    }

    #[must_use]
    pub fn path(&self) -> &'a str {
        self.project.path(self.file)
    }

    /// The summary of the file being checked.
    #[must_use]
    pub fn summary(&self) -> &'a Summary {
        self.project.summary(self.file)
    }

    /// The path of any file of the project.
    #[must_use]
    pub fn path_of(&self, file: u32) -> &'a str {
        self.project.path(file)
    }

    /// The whole summary of another file. Prefer the narrower questions below: this one
    /// makes the outcome depend on everything the file declares.
    pub fn summary_of(&mut self, file: u32) -> &'a Summary {
        if file != self.file {
            self.record(DepKind::Interface, file, 0, "");
        }
        self.project.summary(file)
    }

    /// The declarations and imports of any file: what other files can see of it and what
    /// it imports, as a type resolver needs them.
    pub fn summary_in(&mut self, file: u32) -> &'a Summary {
        if file != self.file {
            self.record(DepKind::Interface, file, 0, "");
            self.record(DepKind::Imports, file, 0, "");
        }
        self.project.summary(file)
    }

    /// The files an import of another file may mean.
    pub fn import_targets_in(&mut self, file: u32, import: u32) -> &'a [u32] {
        self.record(DepKind::Targets, file, import, "");
        self.project.import_targets(file, import)
    }

    /// The project view, for questions whose answers the caller records itself.
    pub(crate) fn view(&self) -> &'a Project {
        self.project
    }

    /// An integer parameter of the rule, as configured or by default.
    ///
    /// # Panics
    ///
    /// If the rule declares no integer parameter of that name, which is a bug in the rule.
    #[must_use]
    pub fn integer(&self, name: &str) -> i64 {
        match self.params.get(name) {
            Some(ParamValue::Integer(n)) => *n,
            _ => panic!("rule {} has no integer parameter `{name}`", self.rule.id),
        }
    }

    /// The type declaration `decl` of the file being checked.
    #[must_use]
    pub fn own_type(&self, decl: u32) -> TypeId {
        TypeId { file: self.file, decl }
    }

    /// What a type name as written means in this file inside the type `ctx`.
    pub fn resolve(&mut self, ctx: u32, written: &str) -> Resolved {
        self.resolve_in(self.file, ctx, written)
    }

    /// What a type name as written means in another file inside its type `ctx`.
    pub fn resolve_in(&mut self, file: u32, ctx: u32, written: &str) -> Resolved {
        let resolved = self.project.resolve(file, ctx, written);
        let key = DepKey {
            kind: DepKind::Resolve,
            path: Arc::clone(self.project.path(file)),
            index: ctx,
            name: written.into(),
        };
        // The print of a resolution is that of its result, so it is not resolved again.
        self.deps.entry(key).or_insert_with(|| resolved_print(self.project, &resolved));
        resolved
    }

    /// The summary and declaration of a type, with its members.
    pub fn decl(&mut self, t: TypeId) -> (&'a Summary, &'a TypeDecl) {
        if t.file != self.file {
            self.record(DepKind::Decl, t.file, t.decl, "");
        }
        self.project.decl(t)
    }

    pub fn qualified(&mut self, t: TypeId) -> &'a str {
        if t.file != self.file {
            self.record(DepKind::Decl, t.file, t.decl, "");
        }
        self.project.qualified(t)
    }

    /// Whether a resolved name is the type `qualified`, outside the project or in it.
    pub fn is_type(&mut self, resolved: &Resolved, qualified: &str) -> bool {
        if let Resolved::Type(t) = resolved
            && t.file != self.file
        {
            self.record(DepKind::Decl, t.file, t.decl, "");
        }
        resolved.is(self.project, qualified)
    }

    /// The supertypes of a type, resolved, in the order they are written.
    pub fn supertypes(&mut self, t: TypeId) -> &'a [Resolved] {
        self.record(DepKind::Supers, t.file, t.decl, "");
        self.project.supertypes(t)
    }

    /// The types that name `t` as a direct supertype.
    pub fn subtypes(&mut self, t: TypeId) -> &'a [TypeId] {
        self.record(DepKind::Subtypes, t.file, t.decl, "");
        self.project.subtypes(t)
    }

    /// Every type of the project that `t` extends or implements, directly or not, nearest
    /// first, if all of them are known: each supertype is a declaration of the project, or
    /// `java.lang.Object`. `None` if any is outside the project or unresolved, or if a type
    /// on the way has members that a tool adds or has syntax errors in its file.
    pub fn ancestors(&mut self, t: TypeId) -> Option<Vec<TypeId>> {
        let mut out: Vec<TypeId> = Vec::new();
        let mut queue = std::collections::VecDeque::from([t]);
        let mut seen = vec![t];
        while let Some(at) = queue.pop_front() {
            let (summary, decl) = self.decl(at);
            if decl.flags & crate::summary::flag::GENERATED_MEMBERS != 0
                || summary.has(crate::summary::flag::INCOMPLETE)
            {
                return None;
            }
            if at != t {
                out.push(at);
            }
            for s in self.supertypes(at) {
                match s {
                    Resolved::Type(st) => {
                        if !seen.contains(st) {
                            seen.push(*st);
                            queue.push_back(*st);
                        }
                    }
                    Resolved::External(q) if &**q == "java.lang.Object" => {}
                    Resolved::External(_) | Resolved::Unknown => return None,
                }
            }
            if seen.len() > 256 {
                return None;
            }
        }
        Some(out)
    }

    /// Every type of the project that extends or implements `t`, directly or not.
    pub fn descendants(&mut self, t: TypeId) -> Vec<TypeId> {
        let mut out = Vec::new();
        let mut queue = vec![t];
        while let Some(at) = queue.pop() {
            tx0_budget::check();
            for &s in self.subtypes(at) {
                if s != t && !out.contains(&s) {
                    out.push(s);
                    queue.push(s);
                }
            }
            if out.len() > 4096 {
                break;
            }
        }
        out
    }

    /// The files an import of this file may mean.
    pub fn import_targets(&mut self, import: u32) -> &'a [u32] {
        self.record(DepKind::Targets, self.file, import, "");
        self.project.import_targets(self.file, import)
    }

    /// What a module exports.
    pub fn exports(&mut self, file: u32) -> &'a ExportSet {
        self.record(DepKind::Exports, file, 0, "");
        self.project.exports(file)
    }

    /// The imports of other files that may mean `file`, with the import records.
    pub fn importers(&mut self, file: u32) -> Vec<(u32, &'a Import)> {
        self.record(DepKind::Importers, file, 0, "");
        let project = self.project;
        project.importers(file).iter().map(|&(f, i)| (f, &project.summary(f).imports[i as usize])).collect()
    }

    /// The text of a name in the summary of another file, for the records `importers`
    /// gives.
    #[must_use]
    pub fn str_of(&self, file: u32, s: crate::summary::Str) -> &'a str {
        self.project.summary(file).str(s)
    }

    pub fn possibly_aliased(&mut self, file: u32) -> bool {
        self.record(DepKind::Aliased, file, 0, "");
        self.project.possibly_aliased(file)
    }

    /// The modules in a cycle of imports with this file, if any.
    pub fn cycle(&mut self) -> Option<&'a [u32]> {
        self.record(DepKind::Cycle, self.file, 0, "");
        self.project.cycle(self.file)
    }

    /// The imports of this file that are evaluated with it, with the first file each may
    /// mean.
    pub fn import_edges(&mut self) -> Vec<(u32, u32)> {
        self.record(DepKind::Cycle, self.file, 0, "");
        self.project.import_edges(self.file)
    }

    /// The shortest chain of evaluated imports from `from` to this file, within the cycle
    /// of this file.
    pub fn import_path_back(&mut self, from: u32) -> Option<Vec<u32>> {
        self.record(DepKind::Cycle, self.file, 0, "");
        self.project.import_path(from, self.file)
    }

    /// The flow records with this key in any file of the project, as file and index in
    /// that file's summary.
    pub fn flows(&mut self, key: &str) -> &'a [(u32, u32)] {
        self.record(DepKind::Flows, self.file, 0, key);
        self.project.flows(key)
    }

    /// The key, interface and local part of a flow record. Reading a record of another
    /// file is covered by the dependency [`ProjectContext::flows`] records.
    #[must_use]
    pub fn flow(&self, file: u32, index: u32) -> Option<(&'a str, &'a [u8], &'a [u8])> {
        let summary = self.project.summary(file);
        let entry = summary.flows.get(index as usize)?;
        Some((summary.flow_key(entry), summary.flow_interface(entry), summary.flow_local(entry)))
    }

    /// The fingerprint of everything the second phase can read of a file, for caches keyed
    /// by content. Reading it records no dependency, so a rule must not let it change what
    /// it reports.
    #[must_use]
    pub fn content_print(&self, file: u32) -> Fingerprint {
        self.project.summary(file).print()
    }

    /// Distinguishes this check of a file from every other the process ran. The rules of one
    /// check run one after another on one thread and share the dependencies they record, so
    /// what one rule derived for the file, with the dependencies it recorded, may serve the
    /// next rule of the same check.
    #[must_use]
    pub fn check_id(&self) -> u64 {
        self.check
    }

    /// Starts a finding at an anchor of the file being checked.
    pub fn report(&mut self, anchor: u32, message: impl Into<String>) -> PendingReport<'_, 'a> {
        PendingReport {
            cx: self,
            anchor,
            message: message.into(),
            notes: Vec::new(),
            labels: Vec::new(),
            by_code: false,
        }
    }
}

/// A finding of the second phase being built.
#[must_use = "a report is added only by `emit`"]
pub struct PendingReport<'c, 'a> {
    cx: &'c mut ProjectContext<'a>,
    anchor: u32,
    message: String,
    notes: Vec<String>,
    labels: Vec<(u32, String)>,
    by_code: bool,
}

impl std::fmt::Debug for PendingReport<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingReport").field("message", &self.message).finish_non_exhaustive()
    }
}

impl PendingReport<'_, '_> {
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// Adds a related place of the same file.
    pub fn label(mut self, anchor: u32, message: impl Into<String>) -> Self {
        self.labels.push((anchor, message.into()));
        self
    }

    /// Counts the code at the anchor in the identity of a finding outside any symbol, as
    /// on a PHP page or at the top of a module, for a rule whose message is the same for
    /// many places: a flow of input to a sink. Inside a symbol the symbol and the message
    /// tell the findings apart, as before.
    pub fn by_code(mut self) -> Self {
        self.by_code = true;
        self
    }

    pub fn emit(self) {
        let rule = self.cx.rule.id.clone();
        self.cx.findings.push(Pending {
            rule,
            anchor: self.anchor,
            message: self.message,
            notes: self.notes,
            labels: self.labels,
            by_code: self.by_code,
        });
    }
}

/// A rule of the second phase with its metadata and parameters, as configured for a file.
pub type Configured<'r> = (&'r dyn ProjectRule, &'r RuleInfo, &'r BTreeMap<String, ParamValue>);

/// Runs the rules of the second phase on one file of the project.
#[must_use]
pub fn check_file(project: &Project, file: u32, rules: &[Configured<'_>]) -> Outcome {
    let mut deps = BTreeMap::new();
    let mut findings = Vec::new();
    let mut work = 0u64;
    let check = NEXT_CHECK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    for (rule, info, params) in rules {
        let before = findings.len();
        // Each rule has the time budget of a file here, which it gives up as a failure.
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tx0_budget::scope(|| {
                let mut cx = ProjectContext {
                    project,
                    file,
                    rule: info,
                    params,
                    deps: &mut deps,
                    findings: &mut findings,
                    check,
                };
                rule.check_project(&mut cx);
                work += tx0_budget::spent() - tx0_budget::spent_aside();
            });
        }));
        // A rule that fails on one file loses its findings there; the other rules and
        // files go on.
        if let Err(payload) = ran {
            if tx0_budget::is_exceeded(&*payload) {
                work += tx0_budget::FILE_STEPS;
            }
            findings.truncate(before);
            let reason = tx0_budget::exceeded(&*payload)
                .map_or_else(|| tx0_diagnostics::panic_text(&*payload), str::to_owned);
            findings.push(Pending {
                rule: INTERNAL_RULE.to_owned(),
                anchor: NONE,
                message: tx0_diagnostics::failure_message(&info.id, &reason),
                notes: Vec::new(),
                labels: Vec::new(),
                by_code: false,
            });
        }
    }
    Outcome { deps: deps.into_iter().collect(), findings, work }
}

/// Fingerprints of dependencies, computed once per view and shared by all files.
///
/// Every thread that checks files of the second phase looks up each dependency of each
/// outcome here, so a single lock over the map made the threads queue for it: on a tree of
/// 28,000 Java files, most of a check's processor time went to waiting on that lock. The map
/// is split into shards by the key's hash, each behind a lock that readers share.
#[derive(Debug)]
pub struct DepMemo(Box<[RwLock<HashMap<DepKey, Fingerprint, FnvBuild>>]>);

/// Keys hash with FNV-1a: they are short and come from the project itself, and the hash is
/// computed for every dependency of every outcome.
type FnvBuild = std::hash::BuildHasherDefault<crate::summary::Fnv>;

/// Shards of a [`DepMemo`]: enough that threads rarely meet on one.
const MEMO_SHARDS: usize = 64;

impl Default for DepMemo {
    fn default() -> Self {
        Self((0..MEMO_SHARDS).map(|_| RwLock::default()).collect())
    }
}

impl DepMemo {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A memo with room for about `dependencies` dependencies, so that its maps do not grow
    /// step by step while every thread waits on them; a project's files ask a few each.
    #[must_use]
    pub fn with_capacity(dependencies: usize) -> Self {
        let each = dependencies.div_ceil(MEMO_SHARDS);
        Self(
            (0..MEMO_SHARDS)
                .map(|_| RwLock::new(HashMap::with_capacity_and_hasher(each, FnvBuild::default())))
                .collect(),
        )
    }

    /// The fingerprint of a dependency in `project`, computed once.
    ///
    /// # Panics
    ///
    /// If another thread panicked while it held the memo.
    #[must_use]
    pub fn print(&self, project: &Project, key: &DepKey) -> Fingerprint {
        let shard = &self.0[shard_of(key)];
        if let Some(known) = shard.read().expect("dependency memo").get(key) {
            return *known;
        }
        let now = dep_print(project, key);
        shard.write().expect("dependency memo").insert(key.clone(), now);
        now
    }
}

/// The shard of a [`DepMemo`] that holds `key`, from the high bits of its hash, which the
/// maps of the shards use least.
#[allow(clippy::cast_possible_truncation)]
fn shard_of(key: &DepKey) -> usize {
    use std::hash::BuildHasher;
    ((FnvBuild::default().hash_one(key) >> 40) as usize) % MEMO_SHARDS
}

/// Whether every dependency of an outcome still has the fingerprint it was recorded with.
///
/// # Panics
///
/// If another thread panicked while it held the memo.
#[must_use]
pub fn still_valid(project: &Project, outcome: &Outcome, memo: &DepMemo) -> bool {
    outcome.deps.iter().all(|(key, print)| memo.print(project, key) == *print)
}

/// Turns the pending findings of an outcome into findings at the positions of the current
/// summary, each with the zero-based line it starts on. A finding's identity is made of the
/// rule, the symbol around the anchor and the message, which hold no positions.
#[must_use]
pub fn render(
    summary: &Summary,
    path: &str,
    outcome: &Outcome,
    severity_of: impl Fn(&str) -> Option<Severity>,
) -> Vec<(Finding, u32)> {
    let mut occurrences: BTreeMap<(&str, &str, String), u32> = BTreeMap::new();
    let mut out = Vec::new();
    for pending in &outcome.findings {
        let failed = pending.rule == INTERNAL_RULE;
        let Some(severity) = (if failed { Some(Severity::Warning) } else { severity_of(&pending.rule) })
        else {
            continue;
        };
        // A failure is reported at the start of the file, as in the first phase.
        let (start, end, line, symbol) = match summary.anchor(pending.anchor) {
            Some(anchor) => (anchor.start, anchor.end, anchor.line, summary.str(anchor.symbol)),
            None if failed => (0, 0, 0, ""),
            None => continue,
        };
        // Outside any symbol, as in a PHP page or at the top of a module, the rule and the
        // message are the same for the flows of many files; the text at the anchor tells
        // them apart, as the reported code does for the findings of one file.
        let text = summary
            .anchor(pending.anchor)
            .filter(|_| pending.by_code && symbol.is_empty())
            .map(|a| format!("{} {:016x}", pending.message, a.text));
        let message = text.as_deref().unwrap_or(&pending.message);
        let occurrence = occurrences.entry((&pending.rule, symbol, message.to_owned())).or_insert(0);
        let id = identity(&pending.rule, symbol, message, *occurrence);
        *occurrence += 1;
        out.push((
            Finding {
                rule: pending.rule.clone(),
                severity,
                path: path.to_owned(),
                span: Span::new(start, end),
                message: pending.message.clone(),
                labels: pending
                    .labels
                    .iter()
                    .filter_map(|(a, message)| {
                        let a = summary.anchor(*a)?;
                        Some(Label { span: Span::new(a.start, a.end), message: message.clone() })
                    })
                    .collect(),
                notes: pending.notes.clone(),
                fix: None,
                identity: id,
            },
            line,
        ));
    }
    out
}

/// Where the flow records with a key are and what their interfaces say.
fn flows_print(project: &Project, h: &mut StableHasher, key: &str) {
    let found = project.flows(key);
    h.write(&found.len());
    for &(f, i) in found {
        let s = project.summary(f);
        h.write(&**project.path(f));
        if let Some(entry) = s.flows.get(i as usize) {
            h.write(s.flow_interface(entry));
        }
    }
}

static DEPENDENCY: Domain = Domain::new("tx0 project dependency v1");

/// The [`dep_print`] of a resolution in a file of the project, given its result.
fn resolved_print(project: &Project, resolved: &Resolved) -> Fingerprint {
    let mut h = DEPENDENCY.hasher();
    h.write(&(DepKind::Resolve as u32));
    h.write(&1u8);
    project.hash_resolved(&mut h, resolved);
    h.finish()
}

/// The [`dep_print`] of the cycle of a file, if it is in one. What is hashed depends on the
/// cycle only, so all its members share the print, which is made once.
fn cycle_print(project: &Project, file: u32) -> Option<Fingerprint> {
    let modules = project.modules.as_ref()?;
    modules.cycle_print(file, |members| {
        let mut h = DEPENDENCY.hasher();
        h.write(&(DepKind::Cycle as u32));
        h.write(&1u8);
        h.write(&members.len());
        for &m in members {
            h.write(&**project.path(m));
            for (_, t) in modules.edges(project, m) {
                if members.binary_search(&t).is_ok() {
                    h.write(&**project.path(t));
                }
            }
            h.write(&u8::MAX);
        }
        h.finish()
    })
}

/// See [`Project::dep_print`].
pub(crate) fn dep_print(project: &Project, dep: &DepKey) -> Fingerprint {
    let mut h = DEPENDENCY.hasher();
    h.write(&(dep.kind as u32));
    if crate::calls::is_call_kind(dep.kind) {
        crate::calls::print(project, dep, &mut h);
        return h.finish();
    }
    let Some(file) = project.file_of(&dep.path) else {
        h.write(&0u8);
        return h.finish();
    };
    h.write(&1u8);
    if dep.kind == DepKind::Flows {
        flows_print(project, &mut h, &dep.name);
        return h.finish();
    }
    let summary = project.summary(file);
    let decl = (dep.index as usize) < summary.types.len();
    let t = TypeId { file, decl: dep.index };
    match dep.kind {
        DepKind::Decl if decl => {
            h.write(project.qualified(t));
            h.write(&summary.type_print(dep.index));
        }
        DepKind::Supers if decl => {
            let supers = project.supertypes(t);
            h.write(&supers.len());
            for s in supers {
                project.hash_resolved(&mut h, s);
            }
        }
        DepKind::Subtypes if decl => {
            let subs = project.subtypes(t);
            h.write(&subs.len());
            for s in subs {
                h.write(&**project.path(s.file));
                h.write(&s.decl);
            }
        }
        DepKind::Decl | DepKind::Supers | DepKind::Subtypes => h.write(&2u8),
        DepKind::Resolve => return resolved_print(project, &project.resolve(file, dep.index, &dep.name)),
        DepKind::Targets => {
            let targets = project.import_targets(file, dep.index);
            h.write(&targets.len());
            for &t in targets {
                h.write(&**project.path(t));
            }
        }
        DepKind::Exports => {
            let set = project.exports(file);
            h.write(&set.open);
            h.write(&set.names.len());
            for n in &set.names {
                h.write(&**n);
            }
        }
        DepKind::Importers => {
            let mut list: Vec<(&str, &str, &str, u32)> = project
                .importers(file)
                .iter()
                .map(|&(f, i)| {
                    let s = project.summary(f);
                    let import = &s.imports[i as usize];
                    (&**project.path(f), s.str(import.name), s.str(import.local), import.flags)
                })
                .collect();
            list.sort_unstable();
            h.write(&list.len());
            for (p, n, l, f) in list {
                h.write(p);
                h.write(n);
                h.write(l);
                h.write(&f);
            }
        }
        DepKind::Cycle => match cycle_print(project, file) {
            Some(print) => return print,
            None => h.write(&0u8),
        },
        DepKind::Aliased => h.write(&project.possibly_aliased(file)),
        DepKind::Interface => h.write(&summary.interface_print()),
        DepKind::Imports => h.write(&summary.imports_print()),
        // Answered above.
        _ => {}
    }
    h.finish()
}

impl Outcome {
    /// The outcome as bytes, for the cache: little-endian words and length-prefixed text.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"tx0x");
        out.extend_from_slice(&self.work.to_le_bytes());
        let word = |out: &mut Vec<u8>, n: usize| {
            out.extend_from_slice(&u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes());
        };
        let text = |out: &mut Vec<u8>, s: &str| {
            word(out, s.len());
            out.extend_from_slice(s.as_bytes());
            while !out.len().is_multiple_of(4) {
                out.push(0);
            }
        };
        word(&mut out, self.deps.len());
        for (key, print) in &self.deps {
            word(&mut out, key.kind as usize);
            word(&mut out, key.index as usize);
            text(&mut out, &key.path);
            text(&mut out, &key.name);
            out.extend_from_slice(print.as_bytes());
        }
        word(&mut out, self.findings.len());
        for f in &self.findings {
            word(&mut out, f.anchor as usize);
            text(&mut out, &f.rule);
            text(&mut out, &f.message);
            word(&mut out, f.notes.len());
            for n in &f.notes {
                text(&mut out, n);
            }
            word(&mut out, f.labels.len());
            for (a, m) in &f.labels {
                word(&mut out, *a as usize);
                text(&mut out, m);
            }
            word(&mut out, usize::from(f.by_code));
        }
        out
    }

    /// An outcome from bytes written by [`Outcome::encode`], or `None`.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.get(..4)? != b"tx0x" {
            return None;
        }
        let work = u64::from_le_bytes(bytes.get(4..12)?.try_into().ok()?);
        let mut r = Reader::new(bytes.get(12..)?);
        let text =
            |r: &mut Reader<'_>| -> Option<String> { String::from_utf8(r.bytes_padded()?.to_vec()).ok() };
        let n = r.u32()? as usize;
        let mut deps = Vec::with_capacity(n.min(1 << 16));
        for _ in 0..n {
            let kind = DepKind::from_u32(r.u32()?)?;
            let index = r.u32()?;
            let path: Arc<str> = text(&mut r)?.into();
            let name = text(&mut r)?.into_boxed_str();
            let print = r.print()?;
            deps.push((DepKey { kind, path, index, name }, print));
        }
        let n = r.u32()? as usize;
        let mut findings = Vec::with_capacity(n.min(1 << 16));
        for _ in 0..n {
            let anchor = r.u32()?;
            let rule = text(&mut r)?;
            let message = text(&mut r)?;
            let k = r.u32()? as usize;
            let mut notes = Vec::with_capacity(k.min(64));
            for _ in 0..k {
                notes.push(text(&mut r)?);
            }
            let k = r.u32()? as usize;
            let mut labels = Vec::with_capacity(k.min(64));
            for _ in 0..k {
                let a = r.u32()?;
                labels.push((a, text(&mut r)?));
            }
            let by_code = match r.u32()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            findings.push(Pending { rule, anchor, message, notes, labels, by_code });
        }
        r.done().then_some(Self { deps, findings, work })
    }
}
