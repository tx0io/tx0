//! `tx0 lsp`: a language server that reports findings in the editor as you type.
//!
//! Open documents are checked from the editor's buffer, so unsaved changes count, after
//! every change. Fixes are offered as quick fixes. Positions are exchanged in UTF-16 code
//! units, which every client supports.
//!
//! Three threads share the work: one reads messages, one analyses documents, and the main
//! thread owns the documents and writes every message. A change replaces the text waiting
//! to be analysed for its document, so the analysis always takes the latest text, and edits
//! typed faster than it runs are not analysed one by one. Diagnostics are published for the
//! current text of a document only, so they never go back to an older version. Requests are
//! answered from the last analysis; a code action about a text whose analysis is not done
//! yet is answered when it is, without holding up other messages. Analyses are kept in
//! memory by content, so undoing an edit finds its result there.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{self, BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tx0_check::{Checker, Request};
use tx0_config::Config;
use tx0_diagnostics::{Finding, LineIndex, Severity, Span};
use tx0_json::build::{num, obj, text};
use tx0_json::{Number, Value};
use tx0_rpc::{Error as RpcError, HeaderReader, Id, Message, codes, write_header_framed};

use crate::check::{CONFIG_FILE, load_config, server_checker};
use crate::{Context, Error};

/// Documents whose last analysis took less than this are analysed as soon as they change.
const QUICK: Duration = Duration::from_millis(100);
/// The longest a change of a slow document waits for the next one.
const MAX_DELAY: Duration = Duration::from_millis(250);

/// How long a change waits for the next one before it is analysed, given how long the last
/// analysis of the document took: not at all for most documents, half an analysis for slow
/// ones, so that a slow document is not analysed for every key while typing goes on.
fn delay(cost: Duration) -> Duration {
    if cost < QUICK { Duration::ZERO } else { (cost / 2).min(MAX_DELAY) }
}

/// An open document as the main thread knows it.
struct Document {
    text: Arc<str>,
    version: i64,
    /// The analysis asked for the current text; results of earlier ones are stale.
    ticket: u64,
    /// The findings of the current text, once `analysed` equals `ticket`.
    findings: Vec<Finding>,
    analysed: Option<u64>,
}

/// A text for the analysis thread.
struct Job {
    uri: String,
    path: String,
    text: Arc<str>,
    version: i64,
    ticket: u64,
    since: Instant,
}

/// What the main thread and the analysis thread share.
#[derive(Default)]
struct Work {
    /// The latest text of each document that waits for analysis.
    latest: BTreeMap<String, Job>,
    /// Older texts that requests wait for, analysed first.
    asked: VecDeque<Job>,
    /// How long the last analysis of each document took.
    cost: HashMap<String, Duration>,
    config: Arc<Config>,
    root: Arc<PathBuf>,
    /// Jobs taken whose results the main thread has not received yet.
    taken: usize,
    /// Analyse without delay, to end the session.
    flush: bool,
    stop: bool,
}

impl Work {
    fn idle(&self) -> bool {
        self.latest.is_empty() && self.asked.is_empty() && self.taken == 0
    }

    /// The next job to analyse, or how long to wait for one to be due.
    fn take(&mut self, now: Instant) -> Result<Job, Option<Duration>> {
        if let Some(job) = self.asked.pop_front() {
            return Ok(job);
        }
        let due = |job: &Job| {
            if self.flush {
                job.since
            } else {
                job.since + delay(self.cost.get(&job.uri).copied().unwrap_or_default())
            }
        };
        let Some((at, uri)) = self.latest.values().map(|job| (due(job), job.uri.clone())).min() else {
            return Err(None);
        };
        if at > now {
            return Err(Some(at - now));
        }
        Ok(self.latest.remove(&uri).expect("the job was just seen"))
    }
}

#[derive(Default)]
struct Shared {
    work: Mutex<Work>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The result of one analysis. `findings` is `None` when no language pack handles the
/// document or the analysis failed: then nothing is published.
struct Analysed {
    job: Job,
    findings: Option<Vec<Finding>>,
    failed: bool,
}

enum Event {
    Message(Result<Message, RpcError>),
    End(Option<io::Error>),
    Analysed(Analysed),
}

/// A code action that waits for the analysis of the text it is about.
struct Waiting {
    id: Id,
    uri: String,
    ticket: u64,
    params: Option<Value>,
}

struct Server {
    checker: Arc<Checker>,
    root: PathBuf,
    shared: Arc<Shared>,
    documents: BTreeMap<String, Document>,
    tickets: u64,
    waiting: Vec<Waiting>,
    /// The id of `shutdown` while the last analyses finish.
    shutdown: Option<Id>,
    /// The session ends once the waiting analyses are published.
    draining: bool,
    shutting_down: bool,
}

/// Serves one client until it sends `exit` or the input ends.
///
/// # Errors
///
/// When reading the input or writing the output fails.
pub fn serve(
    root: &Path,
    context: &Context,
    input: impl BufRead + Send + 'static,
    output: &mut dyn Write,
) -> Result<(), Error> {
    let checker = Arc::new(server_checker());
    let shared = Arc::new(Shared::default());
    shared.lock().root = Arc::new(root.to_owned());
    let (events, received) = channel();
    spawn_reader(input, events.clone());
    spawn_analysis(Arc::clone(&checker), Arc::clone(&shared), context.clone(), events);
    let mut server = Server {
        checker,
        root: root.to_owned(),
        shared,
        documents: BTreeMap::new(),
        tickets: 0,
        waiting: Vec::new(),
        shutdown: None,
        draining: false,
        shutting_down: false,
    };
    let result = server.run(&received, output);
    server.shared.lock().stop = true;
    server.shared.wake.notify_all();
    result.map_err(|e| Error::Io(PathBuf::from("<lsp>"), e))
}

/// Reads messages on a thread of its own, so that the server answers while the next message
/// has not arrived. The thread ends with the input.
fn spawn_reader(input: impl BufRead + Send + 'static, events: Sender<Event>) {
    thread::spawn(move || {
        let mut reader = HeaderReader::new(input);
        loop {
            let event = match reader.read() {
                Ok(Some(text)) => Event::Message(Message::parse(&text)),
                Ok(None) => Event::End(None),
                Err(error) => Event::End(Some(error)),
            };
            let end = matches!(event, Event::End(_));
            if events.send(event).is_err() || end {
                return;
            }
        }
    });
}

/// Analyses one job at a time until told to stop.
fn spawn_analysis(checker: Arc<Checker>, shared: Arc<Shared>, context: Context, events: Sender<Event>) {
    thread::spawn(move || {
        loop {
            let (job, config, root) = {
                let mut work = shared.lock();
                loop {
                    if work.stop {
                        return;
                    }
                    match work.take(Instant::now()) {
                        Ok(job) => {
                            work.taken += 1;
                            break (job, Arc::clone(&work.config), Arc::clone(&work.root));
                        }
                        Err(Some(wait)) => {
                            work = shared
                                .wake
                                .wait_timeout(work, wait)
                                .unwrap_or_else(PoisonError::into_inner)
                                .0;
                        }
                        Err(None) => work = shared.wake.wait(work).unwrap_or_else(PoisonError::into_inner),
                    }
                }
            };
            let start = Instant::now();
            let outcome =
                catch_unwind(AssertUnwindSafe(|| analyse(&checker, &context, &root, &config, &job)));
            let elapsed = start.elapsed();
            shared.lock().cost.insert(job.uri.clone(), elapsed);
            let result = match outcome {
                Ok(findings) => Analysed { job, findings, failed: false },
                Err(_) => Analysed { job, findings: None, failed: true },
            };
            if events.send(Event::Analysed(result)).is_err() {
                return;
            }
            crate::release_after(start);
        }
    });
}

/// The findings of a job, or `None` when no language pack handles its document.
fn analyse(
    checker: &Checker,
    context: &Context,
    root: &Path,
    config: &Config,
    job: &Job,
) -> Option<Vec<Finding>> {
    if !checker.handles(&job.path) {
        return None;
    }
    let request = Request {
        root,
        files: &[],
        config,
        // The store is left to `tx0 check`, which may be writing it.
        cache: None,
        today: context.today,
        threads: 1,
        build: crate::BUILD,
        measures: false,
    };
    // No result: every rule is off for this document.
    let Some(report) = checker.check_text(&request, &job.path, &job.text) else { return Some(Vec::new()) };
    Some(crate::check::merged(report.findings, report.problems))
}

fn uri_of(params: Option<&Value>) -> Option<&str> {
    params.and_then(|p| p.get("textDocument")).and_then(|d| d.get("uri")).and_then(Value::as_str)
}

impl Server {
    fn run(&mut self, events: &Receiver<Event>, output: &mut dyn Write) -> io::Result<()> {
        let mut outgoing = Vec::new();
        // The input ended or `exit` came: end once the waiting analyses are published.
        let mut ending = false;
        while let Ok(event) = events.recv() {
            match event {
                Event::End(Some(error)) => return Err(error),
                Event::End(None) => {
                    self.drain();
                    ending = true;
                }
                Event::Message(Err(error)) => {
                    outgoing.push(Message::Response { id: None, result: Err(error) });
                }
                Event::Message(Ok(Message::Request { id, method, params })) if !ending => {
                    self.request(id, &method, params, &mut outgoing);
                }
                Event::Message(Ok(Message::Notification { method, .. })) if method == "exit" => {
                    // A client sends `exit` after the answer to `shutdown`, so only a client
                    // that did not wait finds analyses still running.
                    if !self.draining {
                        return Ok(());
                    }
                    ending = true;
                }
                Event::Message(Ok(Message::Notification { method, params })) if !ending => {
                    self.notification(&method, params.as_ref(), &mut outgoing);
                }
                Event::Message(_) => {}
                Event::Analysed(result) => self.analysed(result, &mut outgoing),
            }
            let idle = self.answer_shutdown(&mut outgoing);
            for message in outgoing.drain(..) {
                write_header_framed(&mut &mut *output, &message.to_json())?;
            }
            if ending && idle {
                break;
            }
        }
        Ok(())
    }

    fn request(&mut self, id: Id, method: &str, params: Option<Value>, out: &mut Vec<Message>) {
        let result = match method {
            "initialize" => {
                if let Some(root) = params.as_ref().and_then(root_of) {
                    self.root = root;
                }
                self.reload_config();
                let sync = obj(vec![
                    ("openClose", Value::Bool(true)),
                    ("change", num(1u8)),
                    ("save", obj(vec![("includeText", Value::Bool(false))])),
                ]);
                Ok(obj(vec![
                    (
                        "capabilities",
                        obj(vec![
                            ("positionEncoding", text("utf-16")),
                            ("textDocumentSync", sync),
                            ("codeActionProvider", Value::Bool(true)),
                        ]),
                    ),
                    (
                        "serverInfo",
                        obj(vec![("name", text("tx0")), ("version", text(env!("CARGO_PKG_VERSION")))]),
                    ),
                ]))
            }
            "shutdown" => {
                // Answered once the waiting analyses are published.
                self.shutting_down = true;
                self.shutdown = Some(id);
                self.drain();
                return;
            }
            "textDocument/codeAction" => {
                let uri = uri_of(params.as_ref()).unwrap_or_default().to_owned();
                match self.documents.get(&uri) {
                    Some(document) if document.analysed != Some(document.ticket) => {
                        let ticket = document.ticket;
                        self.waiting.push(Waiting { id, uri, ticket, params });
                        return;
                    }
                    Some(document) => {
                        Ok(code_actions(&uri, &document.text, &document.findings, params.as_ref()))
                    }
                    None => Ok(Value::Array(Vec::new())),
                }
            }
            _ if self.shutting_down => {
                Err(RpcError::new(codes::INVALID_REQUEST, "the server is shutting down"))
            }
            _ => Err(RpcError::new(codes::METHOD_NOT_FOUND, format!("unknown method `{method}`"))),
        };
        out.push(Message::Response { id: Some(id), result });
    }

    fn notification(&mut self, method: &str, params: Option<&Value>, out: &mut Vec<Message>) {
        if method == "$/cancelRequest" {
            let id = params.and_then(|p| p.get("id")).and_then(|id| match id {
                Value::String(s) => Some(Id::String(s.clone())),
                other => other.as_i64().map(Id::Number),
            });
            if let Some(at) = id.and_then(|id| self.waiting.iter().position(|w| w.id == id)) {
                let waiting = self.waiting.remove(at);
                let error = RpcError::new(codes::REQUEST_CANCELLED, "the request was cancelled");
                out.push(Message::Response { id: Some(waiting.id), result: Err(error) });
            }
            return;
        }
        let document = params.and_then(|p| p.get("textDocument"));
        let Some(uri) = uri_of(params).map(str::to_owned) else { return };
        match method {
            "textDocument/didOpen" => {
                let text = document.and_then(|d| d.get("text")).and_then(Value::as_str).unwrap_or("").into();
                let version = document.and_then(|d| d.get("version")).and_then(Value::as_i64).unwrap_or(0);
                let open = Document { text, version, ticket: 0, findings: Vec::new(), analysed: None };
                self.documents.insert(uri.clone(), open);
                self.enqueue(&[uri]);
            }
            "textDocument/didChange" => {
                let version = document.and_then(|d| d.get("version")).and_then(Value::as_i64).unwrap_or(0);
                // Full synchronisation: the last change holds the whole text.
                let changes =
                    params.and_then(|p| p.get("contentChanges")).and_then(Value::as_array).unwrap_or(&[]);
                let Some(text) = changes.last().and_then(|c| c.get("text")).and_then(Value::as_str) else {
                    return;
                };
                if let Some(open) = self.documents.get_mut(&uri) {
                    open.text = text.into();
                    open.version = version;
                }
                self.enqueue(&[uri]);
            }
            "textDocument/didSave" if uri.ends_with(&format!("/{CONFIG_FILE}")) => {
                self.reload_config();
                let open: Vec<String> = self.documents.keys().cloned().collect();
                self.enqueue(&open);
            }
            "textDocument/didClose" => {
                self.documents.remove(&uri);
                self.shared.lock().latest.remove(&uri);
                out.push(diagnostics_message(&uri, None, &[], ""));
                // Nothing to fix in a closed document.
                for waiting in self.waiting.extract_if(.., |w| w.uri == uri) {
                    out.push(Message::Response {
                        id: Some(waiting.id),
                        result: Ok(Value::Array(Vec::new())),
                    });
                }
            }
            _ => {}
        }
    }

    fn reload_config(&mut self) {
        // A configuration with problems is reported by `tx0 check`; the editor keeps working
        // with the defaults rather than showing nothing.
        let config = load_config(&self.root, &self.checker).unwrap_or_default();
        let mut work = self.shared.lock();
        work.config = Arc::new(config);
        work.root = Arc::new(self.root.clone());
    }

    /// Hands the current text of documents to the analysis thread. A text that waited and
    /// that no request is about is replaced.
    fn enqueue(&mut self, uris: &[String]) {
        let now = Instant::now();
        let mut work = self.shared.lock();
        for uri in uris {
            let Some(document) = self.documents.get_mut(uri) else { continue };
            self.tickets += 1;
            document.ticket = self.tickets;
            let Some(path) = path_of(uri, &self.root) else {
                // Outside the root: nothing to analyse and nothing to wait for.
                document.analysed = Some(document.ticket);
                continue;
            };
            let job = Job {
                uri: uri.clone(),
                path,
                text: Arc::clone(&document.text),
                version: document.version,
                ticket: self.tickets,
                since: now,
            };
            if let Some(replaced) = work.latest.insert(uri.clone(), job)
                && self.waiting.iter().any(|w| w.ticket == replaced.ticket)
            {
                work.asked.push_back(replaced);
            }
        }
        drop(work);
        self.shared.wake.notify_all();
    }

    /// Publishes a result for the current text of its document and answers the requests
    /// that waited for it.
    fn analysed(&mut self, result: Analysed, out: &mut Vec<Message>) {
        let Analysed { job, findings, failed } = result;
        self.shared.lock().taken -= 1;
        let Some(document) = self.documents.get_mut(&job.uri) else { return };
        let current = document.ticket == job.ticket;
        let asked = self.waiting.iter().any(|w| w.ticket == job.ticket);
        if !current && !asked {
            return;
        }
        if failed {
            let message = format!("tx0 could not check {}", job.uri);
            let params = obj(vec![("type", num(1u8)), ("message", text(&message))]);
            out.push(Message::Notification { method: "window/logMessage".into(), params: Some(params) });
        }
        let publish = findings.is_some();
        let findings = findings.unwrap_or_default();
        if publish {
            out.push(diagnostics_message(&job.uri, Some(job.version), &findings, &job.text));
        }
        for waiting in self.waiting.extract_if(.., |w| w.ticket == job.ticket) {
            let actions = code_actions(&job.uri, &job.text, &findings, waiting.params.as_ref());
            out.push(Message::Response { id: Some(waiting.id), result: Ok(actions) });
        }
        if current {
            document.findings = findings;
            document.analysed = Some(job.ticket);
        }
    }

    /// Analyses what waits without delay, so that the session can end.
    fn drain(&mut self) {
        self.draining = true;
        self.shared.lock().flush = true;
        self.shared.wake.notify_all();
    }

    /// Answers `shutdown` once nothing waits for analysis, and says whether nothing does.
    fn answer_shutdown(&mut self, out: &mut Vec<Message>) -> bool {
        if !self.draining || !self.shared.lock().idle() {
            return false;
        }
        if let Some(id) = self.shutdown.take() {
            out.push(Message::Response { id: Some(id), result: Ok(Value::Null) });
        }
        true
    }
}

/// The quick fixes of the findings of `text` within the range a request asks about.
fn code_actions(uri: &str, text_of_file: &str, findings: &[Finding], params: Option<&Value>) -> Value {
    let index = LineIndex::new(text_of_file);
    let wanted = params.and_then(|p| p.get("range")).and_then(|r| read_range(r, &index, text_of_file));
    let mut actions = Vec::new();
    for finding in findings {
        let Some(fix) = &finding.fix else { continue };
        if wanted.is_some_and(|w| finding.span.end < w.start || finding.span.start > w.end) {
            continue;
        }
        let edits = fix
            .edits
            .iter()
            .map(|e| {
                obj(vec![("range", range(&index, text_of_file, e.span)), ("newText", text(&e.replacement))])
            })
            .collect();
        let changes = Value::Object(vec![(uri.to_owned(), Value::Array(edits))]);
        actions.push(obj(vec![
            ("title", text(&fix.description)),
            ("kind", text("quickfix")),
            ("isPreferred", Value::Bool(fix.applicability == tx0_diagnostics::Applicability::Safe)),
            ("edit", obj(vec![("changes", changes)])),
        ]));
    }
    Value::Array(actions)
}

fn diagnostics_message(uri: &str, version: Option<i64>, findings: &[Finding], text_of_file: &str) -> Message {
    let index = LineIndex::new(text_of_file);
    let ids = tx0_diagnostics::finding_ids(findings);
    let diagnostics = findings
        .iter()
        .zip(&ids)
        .map(|(f, id)| {
            let severity = match f.severity {
                Severity::Error => 1u8,
                Severity::Warning => 2,
                Severity::Note => 3,
            };
            let related = f
                .labels
                .iter()
                .map(|l| {
                    let location =
                        obj(vec![("uri", text(uri)), ("range", range(&index, text_of_file, l.span))]);
                    obj(vec![("location", location), ("message", text(&l.message))])
                })
                .collect();
            let mut message = f.message.clone();
            for note in &f.notes {
                message.push('\n');
                message.push_str(note);
            }
            obj(vec![
                ("range", range(&index, text_of_file, f.span)),
                ("severity", num(severity)),
                ("code", text(&f.rule)),
                ("source", text("tx0")),
                ("message", text(&message)),
                ("relatedInformation", Value::Array(related)),
                ("data", obj(vec![("id", text(id))])),
            ])
        })
        .collect();
    let mut params = vec![("uri", text(uri)), ("diagnostics", Value::Array(diagnostics))];
    if let Some(version) = version {
        params.push(("version", Value::Number(Number::from(version))));
    }
    Message::Notification { method: "textDocument/publishDiagnostics".into(), params: Some(obj(params)) }
}

fn range(index: &LineIndex, text_of_file: &str, span: Span) -> Value {
    let position = |offset| {
        let p = index.position(text_of_file, offset);
        obj(vec![("line", num(p.line)), ("character", num(p.column_utf16))])
    };
    obj(vec![("start", position(span.start)), ("end", position(span.end))])
}

/// The byte span of an LSP range, if it lies within the text.
fn read_range(value: &Value, index: &LineIndex, text_of_file: &str) -> Option<Span> {
    let offset = |position: &Value| -> Option<u32> {
        let line = u32::try_from(position.get("line")?.as_u64()?).ok()?;
        let character = position.get("character")?.as_u64()?;
        let (start, end) = index.line_range(line)?;
        let line_text = text_of_file.get(start as usize..end as usize)?;
        let mut units = 0;
        for (i, c) in line_text.char_indices() {
            if units >= character {
                return Some(start + u32::try_from(i).ok()?);
            }
            units += c.len_utf16() as u64;
        }
        Some(end)
    };
    let (start, end) = (offset(value.get("start")?)?, offset(value.get("end")?)?);
    (start <= end).then(|| Span::new(start, end))
}

fn root_of(params: &Value) -> Option<PathBuf> {
    let uri = params
        .get("workspaceFolders")
        .and_then(Value::as_array)
        .and_then(|folders| folders.first())
        .and_then(|f| f.get("uri"))
        .or_else(|| params.get("rootUri"))
        .and_then(Value::as_str)?;
    file_path(uri)
}

/// The local path of a `file://` URI. The authority is empty or `localhost` for a local
/// file (`file:///home/x`, `file://localhost/home/x`); on Windows another host names a share
/// (`file://server/share/x` is `\\server\share\x`), which other systems cannot open.
fn file_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let (host, rest) = match rest.find('/') {
        Some(slash) => rest.split_at(slash),
        None => (rest, ""),
    };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let path = String::from_utf8(out).ok()?;
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return (cfg!(windows) && !path.is_empty())
            .then(|| PathBuf::from(format!(r"\\{host}{}", path.replace('/', r"\"))));
    }
    // `file:///C:/dir` names `C:/dir` on Windows; the slash before the drive is the URI's.
    let drive = path.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic) && path.get(2..3) == Some(":");
    if cfg!(windows) && path.starts_with('/') && drive {
        return Some(PathBuf::from(&path[1..]));
    }
    Some(PathBuf::from(path))
}

/// The path of a document relative to the root, separated by `/`.
fn path_of(uri: &str, root: &Path) -> Option<String> {
    let path = file_path(uri)?;
    let relative = path.strip_prefix(root).ok()?;
    Some(relative.to_str()?.replace('\\', "/"))
}

#[cfg(test)]
mod uri_tests {
    use std::path::{Path, PathBuf};

    use super::{file_path, path_of};

    #[test]
    fn local_file_uris_become_paths_with_escapes_decoded() {
        if cfg!(windows) {
            assert_eq!(file_path("file:///C:/work/a.go"), Some(PathBuf::from("C:/work/a.go")));
            // VS Code writes the drive letter in lower case and escapes the colon.
            assert_eq!(file_path("file:///c%3A/work/a%20b.go"), Some(PathBuf::from("c:/work/a b.go")));
            assert_eq!(file_path("file://localhost/C:/work/a.go"), Some(PathBuf::from("C:/work/a.go")));
        } else {
            assert_eq!(file_path("file:///home/u/a%20b.go"), Some(PathBuf::from("/home/u/a b.go")));
            assert_eq!(file_path("file://localhost/home/u/a.go"), Some(PathBuf::from("/home/u/a.go")));
            assert_eq!(file_path("file://LOCALHOST/home/u/a.go"), Some(PathBuf::from("/home/u/a.go")));
            // A drive-like start is an ordinary directory here.
            assert_eq!(file_path("file:///C:/a.go"), Some(PathBuf::from("/C:/a.go")));
        }
        assert_eq!(file_path("file:///tmp/%E2%9C%93.go"), file_path("file:///tmp/\u{2713}.go"));
        assert_eq!(file_path("untitled:Untitled-1"), None);
        assert_eq!(file_path("file:///a%2"), None, "a cut escape");
        assert_eq!(file_path("file:///a%zz"), None);
        assert_eq!(file_path("file:///a%FF"), None, "not UTF-8");
    }

    #[test]
    fn a_host_names_a_share_on_windows_and_nothing_elsewhere() {
        let share = file_path("file://server/share/dir/a.go");
        if cfg!(windows) {
            assert_eq!(share, Some(PathBuf::from(r"\\server\share\dir\a.go")));
            let root = file_path("file://server/share/dir").unwrap();
            assert_eq!(path_of("file://server/share/dir/sub/a.go", &root).as_deref(), Some("sub/a.go"));
        } else {
            assert_eq!(share, None, "a file on another machine is not a local path");
        }
        assert_eq!(file_path("file://server"), None);
    }

    #[test]
    fn documents_are_named_relative_to_the_root_with_slashes() {
        let (root, inside, outside) = if cfg!(windows) {
            ("C:/work", "file:///c%3A/work/src/a.go", "file:///C:/other/a.go")
        } else {
            ("/work", "file:///work/src/a.go", "file:///other/a.go")
        };
        assert_eq!(path_of(inside, Path::new(root)).as_deref(), Some("src/a.go"));
        assert_eq!(path_of(outside, Path::new(root)), None);
        assert_eq!(path_of("untitled:Untitled-1", Path::new(root)), None);
    }
}
