//! The second phase of a check: rules that read the declarations of the whole project.
//!
//! After every file has been analyzed, the summaries of the files whose packs extract them
//! are gathered: from the first phase when it ran, else from memory or the store, and only
//! as a last resort by parsing the file again. They are merged per family into a
//! [`Project`], and the rules of the second phase run on each file that enables any. The
//! outcome of a file is stored under its own summary and its rules; it is reused while
//! every dependency it recorded has the same fingerprint in the new view, so an edit inside
//! a body checks no other file again.
//!
//! When no file the second phase reads has changed, its result as a whole is kept under the
//! paths, contents and rules of those files: a check with nothing changed takes the findings
//! from there and neither loads every summary, builds the views, nor looks up and validates
//! the outcome of every file. It is also kept under the summaries of those files: after an
//! edit that leaves every summary as it was, only the prints at the head of the summaries
//! are read, and the findings come from there without views or outcomes.
//!
//! The work of the rules on a view has a budget in proportion to the files of the view
//! ([`limit`]). It is counted where it does not depend on the threads: the work of each
//! file, kept with its outcome, and the work done once for all files, such as solving a
//! function, counted once by whoever does it first. Past the budget none of the findings of
//! the view are reported, with a note, rather than those of the files that came first.

use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tx0_config::{Effective, Level, ParamValue};
use tx0_diagnostics::{Finding, Severity, Span};
use tx0_fingerprint::{Domain, Fingerprint, StableHasher, varint};
use tx0_project::{DepMemo, Family, Outcome, Project, ProjectFile, Summary};
use tx0_rule::{Analysis, LanguagePack};

use crate::{Checker, Phase, Request};

static SUMMARY_DOMAIN: Domain = Domain::new("tx0 check summary v1");

/// Kept under the key of a summary when the file has none, which no summary encodes to.
const NO_SUMMARY: &[u8] = b"tx0 no summary";
static OUTCOME_DOMAIN: Domain = Domain::new("tx0 check second phase v2");
static PHASE_DOMAIN: Domain = Domain::new("tx0 check second phase result v2");
static PHASE_PRINT_DOMAIN: Domain = Domain::new("tx0 check second phase result by summaries v1");
static RULES_DOMAIN: Domain = Domain::new("tx0 check second phase rules v1");

/// Entries kept in memory before the memory starts over, as for analyses.
const MEMORY_LIMIT: usize = 200_000;

/// Steps the rules of the second phase may take on one view at least. On 195 real trees
/// (rel-0.1.1b, tier all) the most was 20 million (the JDK, 52,961 files), and the most
/// per file 594: this leaves 50 times that and more.
const VIEW_STEPS: u64 = 1 << 30;
/// And per file of the view, for larger ones: over 27 times the most per file seen.
const VIEW_STEPS_PER_FILE: u64 = 1 << 14;

/// The budget of the rules of the second phase on a view of `files` files: what the checker
/// was given, or `TX0_SECOND_PHASE_STEPS` says (for tests of the command line), or one in
/// proportion to the files.
fn limit(checker: &Checker, files: usize) -> u64 {
    static SET: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let set = || *SET.get_or_init(|| std::env::var("TX0_SECOND_PHASE_STEPS").ok()?.trim().parse().ok());
    checker.second_phase_steps.or_else(set).unwrap_or_else(|| {
        VIEW_STEPS.max(VIEW_STEPS_PER_FILE.saturating_mul(u64::try_from(files).unwrap_or(u64::MAX)))
    })
}

/// The languages of a family, for the note on a view past its budget.
fn languages(family: Family) -> &'static str {
    match family {
        Family::Java => "Java",
        Family::Ecma => "JavaScript and TypeScript",
        Family::Go => "Go",
        Family::Python => "Python",
        Family::C => "C and C++",
        Family::Php => "PHP",
        Family::CSharp => "C#",
    }
}

/// Kept under the key of a view whose rules went past their budget, so that a check of
/// the same view with outcomes reused, which counts only the work of the files it checks
/// again, makes the same decision.
const PAST_BUDGET: &[u8] = b"tx0 second phase past its budget";

/// The key of what the rules of the second phase do on a view: the view, the files they
/// check and their rules, and the budget.
fn view_key(
    checker: &Checker,
    request: &Request<'_>,
    files: &[File<'_>],
    todo: &[usize],
    print: Fingerprint,
    limit: u64,
) -> Fingerprint {
    let mut rules = RulesPrints::default();
    let mut h = StableHasher::new("tx0 check second phase view v1");
    h.write(request.build);
    h.write(&print);
    h.write(&limit);
    h.write(&todo.len());
    for &i in todo {
        let file = &files[i];
        h.write(file.path);
        h.write(&rules.print(&checker.packs[file.input.pack], &file.input.rules));
    }
    h.finish()
}

/// Summaries and outcomes of this process, by cache key.
#[derive(Debug, Default)]
pub(crate) struct Memory {
    summaries: Mutex<HashMap<Fingerprint, Arc<Summary>>>,
    outcomes: Mutex<HashMap<Fingerprint, Arc<Outcome>>>,
}

/// What the second phase needs to know about a file the first phase checked.
#[derive(Debug)]
pub(crate) struct Input {
    pub(crate) pack: usize,
    pub(crate) content: Fingerprint,
    /// The summary, if the first phase extracted it.
    pub(crate) summary: Option<Arc<Summary>>,
    /// The rules of the second phase enabled for the file, by index in the pack.
    pub(crate) rules: Arc<[(usize, Effective)]>,
}

/// Counts of the second phase, for `--timings` and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SecondPhase {
    /// Files in the project views.
    pub files: usize,
    /// Summaries extracted by the first phase of this check.
    pub extracted: usize,
    /// Summaries read from memory or the store.
    pub cached: usize,
    /// Summaries that needed the file to be parsed again.
    pub reparsed: usize,
    /// Files whose rules of the second phase ran.
    pub rechecked: usize,
    /// Files whose outcome was reused.
    pub reused: usize,
    /// Type declarations in the views.
    pub types: usize,
    /// Memory of the summaries and the views, in bytes, roughly.
    pub bytes: usize,
    /// Steps the rules took on the views, those of reused outcomes included, and their
    /// budget; both summed over the views (see [`limit`]).
    pub work: u64,
    pub limit: u64,
    /// Views whose rules went past their budget, so that none of their findings are given.
    pub past_budget: usize,
    /// Files of the second phase whose summary could not be had because they could not be
    /// read; while there are any, the result as a whole is not kept.
    pub unread: usize,
    /// Time spent getting the summaries, building the views, finding the outcomes of the
    /// files and adding their findings.
    pub summaries_time: Duration,
    pub views_time: Duration,
    pub outcomes_time: Duration,
    pub findings_time: Duration,
}

impl Memory {
    fn get_summary(&self, key: Fingerprint) -> Option<Arc<Summary>> {
        self.summaries.lock().expect("summary memory").get(&key).cloned()
    }

    pub(crate) fn put_summary(&self, key: Fingerprint, summary: &Arc<Summary>) {
        let mut memory = self.summaries.lock().expect("summary memory");
        if memory.len() >= MEMORY_LIMIT {
            memory.clear();
        }
        memory.insert(key, Arc::clone(summary));
    }

    fn get_outcome(&self, key: Fingerprint) -> Option<Arc<Outcome>> {
        self.outcomes.lock().expect("outcome memory").get(&key).cloned()
    }

    fn put_outcome(&self, key: Fingerprint, outcome: &Arc<Outcome>) {
        let mut memory = self.outcomes.lock().expect("outcome memory");
        if memory.len() >= MEMORY_LIMIT {
            memory.clear();
        }
        memory.insert(key, Arc::clone(outcome));
    }
}

/// The key of a file's summary: it depends on the content and the pack, not on the rules.
pub(crate) fn summary_key(
    request: &Request<'_>,
    pack: &LanguagePack,
    path: &str,
    content: Fingerprint,
    flows: bool,
) -> Fingerprint {
    let mut h = SUMMARY_DOMAIN.hasher();
    h.write(request.build);
    h.write(pack.language.name);
    h.write(&pack.language.version);
    h.write(&tx0_project::ENCODING_VERSION);
    h.write(path);
    h.write(&content);
    h.write(&flows);
    h.finish()
}

/// Keeps a summary the first phase extracted.
pub(crate) fn remember_summary(
    checker: &Checker,
    request: &Request<'_>,
    key: Fingerprint,
    summary: &Arc<Summary>,
) {
    checker.project.put_summary(key, summary);
    if let Some(cache) = request.cache {
        cache.offer(key, &summary.encode());
    }
}

/// The summary of `text` as the content of `path`: from memory or the store, else made from
/// the text, never from the file on disk, which may hold another version. `None` when the
/// file has none.
pub(crate) fn summary_of_text(
    checker: &Checker,
    request: &Request<'_>,
    pack: &LanguagePack,
    path: &str,
    content: Fingerprint,
    text: &str,
) -> Option<Arc<Summary>> {
    let flows = checker.wants_flows(request.config);
    let key = summary_key(request, pack, path, content, flows);
    match known_summary(checker, request, key) {
        Known::Summary(summary) => return Some(summary),
        Known::Absent => return None,
        Known::Unknown => {}
    }
    // A pack that panics on the text has reported it in the first phase; it then has no
    // summary.
    let summary = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        tx0_budget::scope(|| tx0_rule::summarize(pack, path, text, flows))
    }))
    .ok()
    .flatten()?;
    let summary = Arc::new(summary);
    remember_summary(checker, request, key, &summary);
    Some(summary)
}

/// A file as the second phase sees it.
pub(crate) struct File<'o> {
    pub(crate) path: &'o str,
    pub(crate) input: &'o Input,
    pub(crate) analysis: &'o mut Analysis,
}

/// Runs the second phase and adds its findings to the analyses of the files.
pub(crate) fn run(
    checker: &Checker,
    request: &Request<'_>,
    files: &mut [File<'_>],
    progress: Option<&crate::Progress>,
    skipped: &mut Vec<crate::Skipped>,
) -> SecondPhase {
    let mut stats = SecondPhase::default();
    let families: Vec<Family> = {
        let mut f: Vec<Family> = files
            .iter()
            .filter(|f| !f.input.rules.is_empty())
            .filter_map(|f| family_of(&checker.packs[f.input.pack]))
            .collect();
        f.sort_unstable();
        f.dedup();
        f
    };
    if families.is_empty() {
        return stats;
    }
    let wanted: Vec<usize> = (0..files.len())
        .filter(|&i| family_of(&checker.packs[files[i].input.pack]).is_some_and(|f| families.contains(&f)))
        .collect();
    let key = phase_key(checker, request, files, &wanted);
    let started = Instant::now();
    if let Some(kept) = kept_result(checker, request, files, key) {
        stats.cached += kept.summaries;
        stats.reused += kept.reused;
        for (i, summary, outcome) in kept.findings {
            add_findings(checker, &mut files[i], &summary, &outcome);
        }
        stats.outcomes_time += started.elapsed();
        return stats;
    }
    // After an edit that left every summary as it was, as most edits inside a body do, the
    // result is the one kept under the summaries.
    if take_by_prints(checker, request, files, &wanted, key, &mut stats) {
        return stats;
    }
    let started = Instant::now();
    let summaries = gather(checker, request, files, &wanted, &mut stats, progress);
    stats.summaries_time += started.elapsed();
    let print_key = (stats.unread == 0).then(|| {
        let by_path: HashMap<&str, &Arc<Summary>> = summaries.iter().map(|(p, s)| (&**p, s)).collect();
        print_key(checker, request, files, &wanted, |n| by_path.get(files[wanted[n]].path).map(|s| s.print()))
    });
    // The result as a whole, for the next check with nothing changed: the number of files
    // checked, and the outcomes that have findings, by path.
    let mut result: (usize, Vec<(usize, Arc<Outcome>)>) = (0, Vec::new());
    for family in families {
        let started = Instant::now();
        let members: Vec<ProjectFile> = summaries
            .iter()
            .filter(|(_, s)| s.family == family)
            .map(|(path, s)| ProjectFile { path: Arc::clone(path), summary: Arc::clone(s) })
            .collect();
        stats.bytes += members.iter().map(|m| m.summary.heap_size()).sum::<usize>();
        if let Some(progress) = progress {
            progress.set_phase(Phase::Linking);
        }
        let print = project_print(family, &members);
        let project = Project::new(family, members).with_partial(request.partial);
        stats.files += project.files().len();
        stats.types += project.type_count();
        stats.bytes += project.heap_size();
        stats.views_time += started.elapsed();
        let started = Instant::now();
        let memo = DepMemo::with_capacity(project.files().len() * 4);
        let todo = to_check(checker, files, &project, family);
        if let Some(progress) = progress {
            progress.set_phase(Phase::CrossFile);
            progress.set_step_total(todo.len());
        }
        let view = (&project, print, family);
        let outcomes =
            within_budget(checker, request, files, &todo, view, &memo, &mut stats, progress, skipped);
        stats.outcomes_time += started.elapsed();
        let started = Instant::now();
        result.0 += todo.len();
        let Some(outcomes) = outcomes else { continue };
        for (i, outcome) in todo.into_iter().zip(outcomes) {
            let file = &mut files[i];
            let Some(index) = project.file_of(file.path) else { continue };
            add_findings(checker, file, project.summary(index), &outcome);
            if !outcome.findings.is_empty() {
                result.1.push((i, outcome));
            }
        }
        stats.findings_time += started.elapsed();
    }
    // A view past its budget is checked again by the next check, which then finds it marked
    // so; a result kept as a whole would not hold the note.
    if stats.past_budget > 0 {
        return stats;
    }
    if stats.unread == 0 {
        keep_result(request, files, key, &result);
    }
    if let Some(print_key) = print_key {
        keep_result(request, files, print_key, &result);
    }
    stats
}

/// The key of the result of the second phase by what it reads of the files: the path,
/// language and rules of every file it covers, and the print of its summary, which is all
/// the views and outcomes depend on. Unlike [`phase_key`], it holds across edits that leave
/// every summary as it was; findings are placed by the summaries of this check.
fn print_key(
    checker: &Checker,
    request: &Request<'_>,
    files: &[File<'_>],
    wanted: &[usize],
    print: impl Fn(usize) -> Option<Fingerprint>,
) -> Fingerprint {
    let mut rules = RulesPrints::default();
    let mut h = PHASE_PRINT_DOMAIN.hasher();
    h.write(request.build);
    if request.partial {
        h.write("partial view");
    }
    h.write(&tx0_project::ENCODING_VERSION);
    h.write(&wanted.len());
    for (n, &i) in wanted.iter().enumerate() {
        let file = &files[i];
        let pack = &checker.packs[file.input.pack];
        h.write(pack.language.name);
        h.write(&pack.language.version);
        h.write(file.path);
        h.write(&print(n));
        h.write(&rules.print(pack, &file.input.rules));
    }
    h.finish()
}

/// The summary print of each of the files `wanted`, in their order, from the summary the
/// first phase extracted, else from memory, else from the head of the stored summary; `None`
/// as soon as one is not at hand without parsing the file.
fn gather_prints(
    checker: &Checker,
    request: &Request<'_>,
    files: &[File<'_>],
    wanted: &[usize],
) -> Option<Vec<Option<Fingerprint>>> {
    let flows = checker.wants_flows(request.config);
    let next = AtomicUsize::new(0);
    let missing = std::sync::atomic::AtomicBool::new(false);
    let threads = request.threads.clamp(1, wanted.len().max(1));
    // `Some(None)` for a file known to have no summary.
    let print_of = |n: usize| -> Option<Option<Fingerprint>> {
        let file = &files[wanted[n]];
        if let Some(summary) = &file.input.summary {
            return Some(Some(summary.print()));
        }
        let pack = &checker.packs[file.input.pack];
        let key = summary_key(request, pack, file.path, file.input.content, flows);
        if let Some(summary) = checker.project.get_summary(key) {
            return Some(Some(summary.print()));
        }
        let read =
            |bytes: &[u8]| if bytes == NO_SUMMARY { Some(None) } else { Summary::print_of(bytes).map(Some) };
        request.cache?.get_with(key, read).ok().flatten().flatten()
    };
    let parts: Vec<Vec<(usize, Option<Fingerprint>)>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    while !missing.load(Ordering::Relaxed) {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if n >= wanted.len() {
                            break;
                        }
                        match print_of(n) {
                            Some(print) => done.push((n, print)),
                            None => missing.store(true, Ordering::Relaxed),
                        }
                    }
                    done
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("summary threads do not panic")).collect()
    });
    if missing.into_inner() {
        return None;
    }
    let mut all: Vec<(usize, Option<Fingerprint>)> = parts.into_iter().flatten().collect();
    all.sort_unstable_by_key(|(n, _)| *n);
    (all.len() == wanted.len()).then(|| all.into_iter().map(|(_, p)| p).collect())
}

/// Takes the result kept under the summaries of the files: it needs their prints, read from
/// the head of each, and the whole summaries of the files with findings alone. Whether it
/// was there.
fn take_by_prints(
    checker: &Checker,
    request: &Request<'_>,
    files: &mut [File<'_>],
    wanted: &[usize],
    key: Fingerprint,
    stats: &mut SecondPhase,
) -> bool {
    let started = Instant::now();
    let Some(prints) = gather_prints(checker, request, files, wanted) else { return false };
    let print_key = print_key(checker, request, files, wanted, |n| prints[n]);
    stats.summaries_time += started.elapsed();
    let started = Instant::now();
    let flows = checker.wants_flows(request.config);
    let kept = request.cache.and_then(|cache| cache.get(print_key).ok().flatten()).and_then(|bytes| {
        decode_result(&bytes, files, |i| {
            let file = &files[i];
            if let Some(summary) = &file.input.summary {
                return Some(Arc::clone(summary));
            }
            let pack = &checker.packs[file.input.pack];
            cached_summary(checker, request, summary_key(request, pack, file.path, file.input.content, flows))
        })
    });
    if let Some(kept) = kept {
        stats.extracted += wanted.iter().filter(|&&i| files[i].input.summary.is_some()).count();
        stats.cached += kept.findings.len();
        stats.reused += kept.reused;
        let mut result = (kept.reused, Vec::with_capacity(kept.findings.len()));
        for (i, summary, outcome) in kept.findings {
            add_findings(checker, &mut files[i], &summary, &outcome);
            result.1.push((i, Arc::new(outcome)));
        }
        keep_result(request, files, key, &result);
        stats.outcomes_time += started.elapsed();
        return true;
    }
    false
}

/// The key of the result of the second phase: everything it depends on, which is the path,
/// language, content and rules of every file whose summary it reads. Summaries follow from
/// contents, the views from the summaries, and outcomes from the views and the rules.
fn phase_key(checker: &Checker, request: &Request<'_>, files: &[File<'_>], wanted: &[usize]) -> Fingerprint {
    let mut rules = RulesPrints::default();
    let mut h = PHASE_DOMAIN.hasher();
    h.write(request.build);
    if request.partial {
        h.write("partial view");
    }
    h.write(&tx0_project::ENCODING_VERSION);
    h.write(&wanted.len());
    for &i in wanted {
        let file = &files[i];
        let pack = &checker.packs[file.input.pack];
        h.write(pack.language.name);
        h.write(&pack.language.version);
        h.write(file.path);
        h.write(&file.input.content);
        h.write(&rules.print(pack, &file.input.rules));
    }
    h.finish()
}

/// A result of the second phase kept by an earlier check, with the summaries its findings
/// are placed by.
struct Kept {
    /// Files whose outcome the result holds, with findings or not.
    reused: usize,
    /// Summaries read to place the findings.
    summaries: usize,
    findings: Vec<(usize, Arc<Summary>, Outcome)>,
}

/// The result kept under `key`, if there is one and every summary it needs can be had
/// without parsing; else the second phase runs as usual.
fn kept_result(
    checker: &Checker,
    request: &Request<'_>,
    files: &[File<'_>],
    key: Fingerprint,
) -> Option<Kept> {
    let bytes = request.cache?.get(key).ok().flatten()?;
    let flows = checker.wants_flows(request.config);
    let mut summaries = 0;
    let mut kept = decode_result(&bytes, files, |i| {
        let file = &files[i];
        if let Some(summary) = &file.input.summary {
            return Some(Arc::clone(summary));
        }
        let pack = &checker.packs[file.input.pack];
        summaries += 1;
        cached_summary(checker, request, summary_key(request, pack, file.path, file.input.content, flows))
    })?;
    kept.summaries = summaries;
    Some(kept)
}

/// A result as [`keep_result`] keeps it, with the findings placed by the summary `summary`
/// gives for each file; `None` if it cannot be read or a summary is missing.
fn decode_result(
    bytes: &[u8],
    files: &[File<'_>],
    mut summary: impl FnMut(usize) -> Option<Arc<Summary>>,
) -> Option<Kept> {
    let mut rest = bytes;
    let reused = usize::try_from(varint::take(&mut rest)?).ok()?;
    let count = varint::take(&mut rest)?;
    let index: HashMap<&str, usize> = files.iter().enumerate().map(|(i, f)| (f.path, i)).collect();
    let mut kept = Kept { reused, summaries: 0, findings: Vec::new() };
    for _ in 0..count {
        let path = std::str::from_utf8(take_bytes(&mut rest)?).ok()?;
        let outcome = Outcome::decode(take_bytes(&mut rest)?)?;
        let i = *index.get(path)?;
        kept.findings.push((i, summary(i)?, outcome));
    }
    rest.is_empty().then_some(kept)
}

/// Keeps the result of the second phase under `key`. Failing to keep it only makes the
/// next check slower.
fn keep_result(
    request: &Request<'_>,
    files: &[File<'_>],
    key: Fingerprint,
    result: &(usize, Vec<(usize, Arc<Outcome>)>),
) {
    let Some(cache) = request.cache else { return };
    let mut bytes = Vec::new();
    varint::put(&mut bytes, u64::try_from(result.0).unwrap_or(u64::MAX));
    varint::put(&mut bytes, u64::try_from(result.1.len()).unwrap_or(u64::MAX));
    for (i, outcome) in &result.1 {
        put_bytes(&mut bytes, files[*i].path.as_bytes());
        put_bytes(&mut bytes, &outcome.encode());
    }
    cache.offer(key, &bytes);
}

/// The files of `family` whose rules of the second phase run on the view `project`.
fn to_check(checker: &Checker, files: &[File<'_>], project: &Project, family: Family) -> Vec<usize> {
    (0..files.len())
        .filter(|&i| {
            !files[i].input.rules.is_empty()
                && family_of(&checker.packs[files[i].input.pack]) == Some(family)
                && project.file_of(files[i].path).is_some()
        })
        .collect()
}

/// The outcomes of the files `todo` of a view, or `None` with a note in `skipped` if its
/// rules go past their budget ([`limit`]), now or as an earlier check of the same view found.
#[allow(clippy::too_many_arguments)]
fn within_budget(
    checker: &Checker,
    request: &Request<'_>,
    files: &[File<'_>],
    todo: &[usize],
    (project, print, family): (&Project, Fingerprint, Family),
    memo: &DepMemo,
    stats: &mut SecondPhase,
    progress: Option<&crate::Progress>,
    skipped: &mut Vec<crate::Skipped>,
) -> Option<Vec<Arc<Outcome>>> {
    let limit = limit(checker, project.files().len());
    let view = view_key(checker, request, files, todo, print, limit);
    stats.limit = stats.limit.saturating_add(limit);
    let mut past = past_budget(checker, request, view);
    let mut outcomes = None;
    if !past {
        let all = check_files(checker, request, files, todo, (project, print), memo, stats, progress);
        let work = all.iter().fold(project.shared_work(), |sum, o| sum.saturating_add(o.work));
        stats.work = stats.work.saturating_add(work);
        if work > limit {
            mark_past_budget(checker, request, view);
            past = true;
        } else {
            outcomes = Some(all);
        }
    }
    if past {
        stats.past_budget += 1;
        let reason = crate::Skip::CrossFile(languages(family), project.files().len(), limit);
        skipped.push(crate::Skipped { path: String::new(), reason });
    }
    outcomes
}

/// Whether an earlier check found the rules of the second phase past their budget on the
/// view of key `view`.
fn past_budget(checker: &Checker, request: &Request<'_>, view: Fingerprint) -> bool {
    checker.project.get_outcome(view).is_some()
        || request.cache.and_then(|cache| cache.get(view).ok().flatten()).is_some_and(|b| b == PAST_BUDGET)
}

fn mark_past_budget(checker: &Checker, request: &Request<'_>, view: Fingerprint) {
    checker.project.put_outcome(view, &Arc::new(Outcome::default()));
    if let Some(cache) = request.cache {
        cache.offer(view, PAST_BUDGET);
    }
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    varint::put(out, u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    out.extend_from_slice(bytes);
}

fn take_bytes<'b>(bytes: &mut &'b [u8]) -> Option<&'b [u8]> {
    let len = usize::try_from(varint::take(bytes)?).ok()?;
    let (head, rest) = (bytes.get(..len)?, bytes.get(len..)?);
    *bytes = rest;
    Some(head)
}

fn family_of(pack: &LanguagePack) -> Option<Family> {
    pack.summarize?;
    let name = pack.language.name;
    Some(match name {
        "java" => Family::Java,
        "go" => Family::Go,
        "python" => Family::Python,
        "c" => Family::C,
        "php" => Family::Php,
        "csharp" => Family::CSharp,
        _ => Family::Ecma,
    })
}

/// The summaries of every file of the given families, in the order of `files`.
fn gather(
    checker: &Checker,
    request: &Request<'_>,
    files: &[File<'_>],
    wanted: &[usize],
    stats: &mut SecondPhase,
    progress: Option<&crate::Progress>,
) -> Vec<(Arc<str>, Arc<Summary>)> {
    if let Some(progress) = progress {
        progress.set_phase(Phase::Summaries);
        progress.set_step_total(wanted.len());
    }
    let flows = checker.wants_flows(request.config);
    let next = AtomicUsize::new(0);
    let extracted = AtomicUsize::new(0);
    let cached = AtomicUsize::new(0);
    let reparsed = AtomicUsize::new(0);
    let unread = AtomicUsize::new(0);
    let threads = request.threads.clamp(1, wanted.len().max(1));
    let parts: Vec<Vec<(usize, Arc<Summary>)>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    let mut counted = 0;
                    loop {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if let Some(progress) = progress {
                            counted += 1;
                            if counted == 32 || n >= wanted.len() {
                                progress.add_step(counted);
                                counted = 0;
                            }
                        }
                        let Some(&i) = wanted.get(n) else { return done };
                        let file = &files[i];
                        if let Some(summary) = &file.input.summary {
                            extracted.fetch_add(1, Ordering::Relaxed);
                            done.push((i, Arc::clone(summary)));
                            continue;
                        }
                        let pack = &checker.packs[file.input.pack];
                        let key = summary_key(request, pack, file.path, file.input.content, flows);
                        match known_summary(checker, request, key) {
                            Known::Summary(summary) => {
                                cached.fetch_add(1, Ordering::Relaxed);
                                done.push((i, summary));
                                continue;
                            }
                            Known::Absent => continue,
                            Known::Unknown => {}
                        }
                        let full = request.root.join(file.path);
                        let small = fs::metadata(&full).is_ok_and(|m| m.len() <= crate::MAX_FILE_BYTES);
                        let Some(text) = small.then(|| fs::read_to_string(&full).ok()).flatten() else {
                            unread.fetch_add(1, Ordering::Relaxed);
                            continue;
                        };
                        // A pack that panics on the file has reported it in the first phase;
                        // the file then has no summary.
                        let summary = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            tx0_budget::scope(|| tx0_rule::summarize(pack, file.path, &text, flows))
                        }))
                        .ok()
                        .flatten();
                        if let Some(summary) = summary {
                            reparsed.fetch_add(1, Ordering::Relaxed);
                            let summary = Arc::new(summary);
                            remember_summary(checker, request, key, &summary);
                            done.push((i, summary));
                        } else if let Some(cache) = request.cache {
                            // Kept, so that the next check neither parses the file again nor
                            // misses the prints of every summary for want of this one.
                            cache.offer(key, NO_SUMMARY);
                        }
                    }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("summary threads do not panic")).collect()
    });
    let mut all: Vec<(usize, Arc<Summary>)> = parts.into_iter().flatten().collect();
    all.sort_by_key(|(i, _)| *i);
    stats.extracted += extracted.into_inner();
    stats.cached += cached.into_inner();
    stats.reparsed += reparsed.into_inner();
    stats.unread += unread.into_inner();
    all.into_iter().map(|(i, s)| (Arc::from(files[i].path), s)).collect()
}

fn cached_summary(checker: &Checker, request: &Request<'_>, key: Fingerprint) -> Option<Arc<Summary>> {
    match known_summary(checker, request, key) {
        Known::Summary(summary) => Some(summary),
        Known::Absent | Known::Unknown => None,
    }
}

/// What memory or the store know of the summary of a file.
enum Known {
    Summary(Arc<Summary>),
    /// An earlier check found that the file has none.
    Absent,
    Unknown,
}

fn known_summary(checker: &Checker, request: &Request<'_>, key: Fingerprint) -> Known {
    if let Some(summary) = checker.project.get_summary(key) {
        return Known::Summary(summary);
    }
    let Some(bytes) = request.cache.and_then(|cache| cache.get(key).ok().flatten()) else {
        return Known::Unknown;
    };
    if bytes == NO_SUMMARY {
        return Known::Absent;
    }
    match Summary::decode(&bytes) {
        Some(summary) => {
            let summary = Arc::new(summary);
            checker.project.put_summary(key, &summary);
            Known::Summary(summary)
        }
        None => Known::Unknown,
    }
}

/// The outcomes of the files `todo`, reused where their dependencies are unchanged.
#[allow(clippy::too_many_arguments)]
fn check_files(
    checker: &Checker,
    request: &Request<'_>,
    files: &[File<'_>],
    todo: &[usize],
    (project, print): (&Project, Fingerprint),
    memo: &DepMemo,
    stats: &mut SecondPhase,
    progress: Option<&crate::Progress>,
) -> Vec<Arc<Outcome>> {
    let next = AtomicUsize::new(0);
    let reused = AtomicUsize::new(0);
    let rechecked = AtomicUsize::new(0);
    let threads = request.threads.clamp(1, todo.len().max(1));
    let parts: Vec<Vec<(usize, Arc<Outcome>)>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    let mut counted = 0;
                    loop {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if let Some(progress) = progress {
                            counted += 1;
                            if counted == 32 || n >= todo.len() {
                                progress.add_step(counted);
                                counted = 0;
                            }
                        }
                        let Some(&i) = todo.get(n) else { return done };
                        let file = &files[i];
                        let Some(index) = project.file_of(file.path) else { continue };
                        let pack = &checker.packs[file.input.pack];
                        let key = outcome_key(request, pack, file, project.summary(index));
                        let remembered = checker.project.get_outcome(key);
                        let valid = |o: &Arc<Outcome>| tx0_project::still_valid(project, o, memo);
                        let found = remembered.filter(valid).or_else(|| {
                            // An outcome valid with this very project needs no look at its
                            // dependencies, which is what a check after an edit that left
                            // every summary as it was would spend most of its time on.
                            if let Some(known) = pointed_outcome(request, key, print) {
                                checker.project.put_outcome(key, &known);
                                return Some(known);
                            }
                            let (stored, answers) = stored_outcome(request, key, project, memo)?;
                            let stored = Some(stored).filter(valid)?;
                            checker.project.put_outcome(key, &stored);
                            point(request, key, print, answers);
                            Some(stored)
                        });
                        if let Some(outcome) = found {
                            reused.fetch_add(1, Ordering::Relaxed);
                            done.push((n, outcome));
                            continue;
                        }
                        let rules: Vec<tx0_project::Configured<'_>> = file
                            .input
                            .rules
                            .iter()
                            .filter_map(|(r, e)| {
                                let rule = pack.rules.get(*r)?;
                                Some((rule.project()?, rule.info(), &e.params))
                            })
                            .collect();
                        let outcome = Arc::new(tx0_project::check_file(project, index, &rules));
                        rechecked.fetch_add(1, Ordering::Relaxed);
                        checker.project.put_outcome(key, &outcome);
                        if let Some(answers) = store_outcome(request, key, project, memo, &outcome) {
                            point(request, key, print, answers);
                        }
                        done.push((n, outcome));
                    }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("second phase threads do not panic")).collect()
    });
    let mut all: Vec<(usize, Arc<Outcome>)> = parts.into_iter().flatten().collect();
    all.sort_by_key(|(n, _)| *n);
    stats.reused += reused.into_inner();
    stats.rechecked += rechecked.into_inner();
    all.into_iter().map(|(_, o)| o).collect()
}

// The store never replaces an entry, so an outcome cannot live under its key alone: a file
// whose summary is unchanged gets a new outcome when something it read changed. The key
// holds a manifest instead, the questions the file's rules asked the first time, and the
// outcome lives under the key and the current answers to those questions. Whatever is found
// there is still checked against the dependencies it recorded itself.

fn manifest_key(key: Fingerprint) -> Fingerprint {
    static DOMAIN: Domain = Domain::new("tx0 check second phase manifest v1");
    let mut h = DOMAIN.hasher();
    h.write(&key);
    h.finish()
}

fn answers_key(key: Fingerprint, manifest: &Outcome, project: &Project, memo: &DepMemo) -> Fingerprint {
    static DOMAIN: Domain = Domain::new("tx0 check second phase answers v1");
    let mut h = DOMAIN.hasher();
    h.write(&key);
    h.write(&manifest.deps.len());
    for (dep, _) in &manifest.deps {
        h.write(&memo.print(project, dep));
    }
    h.finish()
}

/// The outcome stored under `key` and the current answers to its manifest, with the key of
/// those answers.
fn stored_outcome(
    request: &Request<'_>,
    key: Fingerprint,
    project: &Project,
    memo: &DepMemo,
) -> Option<(Arc<Outcome>, Fingerprint)> {
    let cache = request.cache?;
    let manifest = Outcome::decode(&cache.get(manifest_key(key)).ok().flatten()?)?;
    let at = answers_key(key, &manifest, project, memo);
    Some((Arc::new(Outcome::decode(&cache.get(at).ok().flatten()?)?), at))
}

/// The print of a project: the paths and summaries of its files, positions left out, which is
/// everything the dependencies of outcomes are read from.
fn project_print(family: Family, members: &[ProjectFile]) -> Fingerprint {
    let mut h = StableHasher::new("tx0 check second phase project v1");
    h.write(&(family as u32));
    h.write(&members.len());
    for member in members {
        h.write(&*member.path);
        h.write(&member.summary.print());
    }
    h.finish()
}

/// Where the answers of the outcome of `key` are stored that were current with the project
/// of print `print`: every dependency of that outcome reads the project, so with the same
/// project the same answers hold and the outcome is valid without asking again.
fn pointer_key(key: Fingerprint, print: Fingerprint) -> Fingerprint {
    let mut h = StableHasher::new("tx0 check second phase pointer v1");
    h.write(&key);
    h.write(&print);
    h.finish()
}

/// Records that the outcome of `key` under `answers` is valid with the project of `print`.
fn point(request: &Request<'_>, key: Fingerprint, print: Fingerprint, answers: Fingerprint) {
    if let Some(cache) = request.cache {
        cache.offer(pointer_key(key, print), answers.as_bytes());
    }
}

/// The outcome of `key` that was valid with the project of `print`, if one was recorded.
fn pointed_outcome(request: &Request<'_>, key: Fingerprint, print: Fingerprint) -> Option<Arc<Outcome>> {
    let cache = request.cache?;
    let bytes = cache.get(pointer_key(key, print)).ok().flatten()?;
    let answers = Fingerprint::from_bytes(<[u8; 32]>::try_from(bytes.as_slice()).ok()?);
    Some(Arc::new(Outcome::decode(&cache.get(answers).ok().flatten()?)?))
}

fn store_outcome(
    request: &Request<'_>,
    key: Fingerprint,
    project: &Project,
    memo: &DepMemo,
    outcome: &Outcome,
) -> Option<Fingerprint> {
    let cache = request.cache?;
    let stored = cache.get(manifest_key(key)).ok().flatten().and_then(|b| Outcome::decode(&b));
    let manifest = stored.unwrap_or_else(|| {
        let manifest = Outcome { deps: outcome.deps.clone(), findings: Vec::new(), work: 0 };
        cache.offer(manifest_key(key), &manifest.encode());
        manifest
    });
    let answers = answers_key(key, &manifest, project, memo);
    cache.offer(answers, &outcome.encode());
    Some(answers)
}

/// The key of a file's outcome: its summary, positions left out, and its rules.
fn outcome_key(
    request: &Request<'_>,
    pack: &LanguagePack,
    file: &File<'_>,
    summary: &Summary,
) -> Fingerprint {
    let mut h = OUTCOME_DOMAIN.hasher();
    h.write(request.build);
    if request.partial {
        h.write("partial view");
    }
    h.write(pack.language.name);
    h.write(&pack.language.version);
    h.write(file.path);
    h.write(&summary.print());
    write_rules(&mut h, pack, &file.input.rules);
    h.finish()
}

/// The prints of the rules of the second phase of files, as [`write_rules`] writes them,
/// made once for the files that share them: files of the same selection share one list.
#[derive(Default)]
struct RulesPrints(HashMap<(usize, *const (usize, Effective)), Fingerprint>);

impl RulesPrints {
    fn print(&mut self, pack: &LanguagePack, rules: &Arc<[(usize, Effective)]>) -> Fingerprint {
        let at = (std::ptr::from_ref(pack).addr(), rules.as_ptr());
        *self.0.entry(at).or_insert_with(|| {
            let mut h = RULES_DOMAIN.hasher();
            write_rules(&mut h, pack, rules);
            h.finish()
        })
    }
}

/// The rules of the second phase of a file and their configuration, as part of a key.
fn write_rules(h: &mut StableHasher, pack: &LanguagePack, rules: &[(usize, Effective)]) {
    h.write(&rules.len());
    for (r, effective) in rules {
        let Some(rule) = pack.rules.get(*r) else { continue };
        h.write(effective.rule.as_str());
        h.write(&rule.info().version);
        h.write(effective.level.as_str());
        h.write(&effective.params.len());
        for (name, value) in &effective.params {
            h.write(name);
            match value {
                ParamValue::Integer(n) => h.write(&(0u8, *n)),
                ParamValue::Bool(b) => h.write(&(1u8, *b)),
                ParamValue::String(s) => h.write(&(2u8, s)),
                ParamValue::List(items) => h.write(&(3u8, items)),
            }
        }
    }
}

/// Adds the findings of an outcome to the analysis of its file, keeping findings and their
/// lines in the order of findings.
fn add_findings(checker: &Checker, file: &mut File<'_>, summary: &Summary, outcome: &Outcome) {
    if outcome.findings.is_empty() {
        return;
    }
    let pack = &checker.packs[file.input.pack];
    let severity_of = |rule: &str| -> Option<Severity> {
        let (_, effective) =
            file.input.rules.iter().find(|(r, _)| pack.rules.get(*r).is_some_and(|x| x.info().id == rule))?;
        match effective.level {
            Level::Off => None,
            Level::Note => Some(Severity::Note),
            Level::Warning => Some(Severity::Warning),
            Level::Error => Some(Severity::Error),
        }
    };
    let rendered = tx0_project::render(summary, file.path, outcome, severity_of);
    let analysis = &mut *file.analysis;
    let mut pairs: Vec<(Finding, u32)> =
        std::mem::take(&mut analysis.findings).into_iter().zip(std::mem::take(&mut analysis.lines)).collect();
    let flows: Vec<(Span, Vec<u32>)> =
        rendered.iter().filter_map(|(f, _)| taint_weaknesses(checker, f).map(|w| (f.span, w))).collect();
    if !flows.is_empty() {
        pairs.retain(|(f, _)| !same_sink(checker, f, &flows));
    }
    pairs.extend(rendered);
    pairs.sort_by(|a, b| {
        (a.0.path.as_str(), a.0.span, a.0.rule.as_str(), a.0.identity).cmp(&(
            b.0.path.as_str(),
            b.0.span,
            b.0.rule.as_str(),
            b.0.identity,
        ))
    });
    for (finding, line) in pairs {
        analysis.findings.push(finding);
        analysis.lines.push(line);
    }
}

/// The weaknesses of a finding that follows input to a sink: one of a security rule that
/// follows values across functions, with the place the input enters. A finding of the
/// first phase on the same sink says less, so [`same_sink`] drops it.
fn taint_weaknesses(checker: &Checker, finding: &Finding) -> Option<Vec<u32>> {
    if finding.labels.is_empty() {
        return None;
    }
    let info = checker.rule(&finding.rule)?;
    if info.depth != tx0_config::Depth::Deep {
        return None;
    }
    let weaknesses = security_weaknesses(&info.tags)?;
    (!weaknesses.is_empty()).then_some(weaknesses)
}

/// The weaknesses (CWE numbers) a security rule names, with code injection (95) counted as
/// the code injection it is a kind of (94); `None` for rules outside security.
fn security_weaknesses(tags: &[String]) -> Option<Vec<u32>> {
    if !tags.iter().any(|t| t == "security") {
        return None;
    }
    let mut weaknesses: Vec<u32> = tags
        .iter()
        .filter_map(|t| t.strip_prefix("cwe-")?.parse::<u32>().ok())
        .map(|n| if n == 95 { 94 } else { n })
        .collect();
    weaknesses.sort_unstable();
    weaknesses.dedup();
    Some(weaknesses)
}

/// Whether `finding`, of a rule that looks at one place, marks the sink that one of `flows`
/// (spans of findings that follow input, with their weaknesses) already reports: about the
/// same weakness, with one span inside the other. The finding with the path from the input
/// stays; reporting both would count one problem twice.
fn same_sink(checker: &Checker, finding: &Finding, flows: &[(Span, Vec<u32>)]) -> bool {
    let nested =
        |a: Span, b: Span| (a.start <= b.start && b.end <= a.end) || (b.start <= a.start && a.end <= b.end);
    if !flows.iter().any(|(span, _)| nested(*span, finding.span)) {
        return false;
    }
    let Some(info) = checker.rule(&finding.rule) else { return false };
    if info.depth == tx0_config::Depth::Deep {
        return false;
    }
    let Some(weaknesses) = security_weaknesses(&info.tags) else { return false };
    flows
        .iter()
        .any(|(span, flow)| nested(*span, finding.span) && flow.iter().any(|w| weaknesses.contains(w)))
}
