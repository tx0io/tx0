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
//!
//! What a session holds is bounded, whatever the client sends: the messages read but not
//! handled yet ([`QUEUED_BYTES`]; past that the reader waits, so a client that stops reading
//! answers is slowed down rather than filling the memory), the open documents
//! ([`DOCUMENT_BYTES`], [`MAX_DOCUMENTS`]; past that the document changed least recently is
//! no longer checked until it changes again, and the client is told), the requests waiting
//! for an analysis ([`MAX_WAITING`], [`ASKED_BYTES`]; past that the oldest is answered with
//! `ContentModified`) and the diagnostics of one publish ([`MAX_DIAGNOSTICS`], with one more
//! that says how many are not shown).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{self, BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tx0_check::{Checker, Request};
use tx0_config::Config;
use tx0_diagnostics::{Finding, LineIndex, Severity, Span};
use tx0_json::build::{num, obj, text};
use tx0_json::{Number, Value};
use tx0_rpc::{Error as RpcError, HeaderReader, Id, Message, codes, write_header_framed};
use tx0_rule::LanguagePack;

use crate::check::{CONFIG_FILE, load_config, server_checker};
use crate::fix::SyntaxGuard;
use crate::{Context, Error};

/// Documents whose last analysis took less than this are analysed as soon as they change.
const QUICK: Duration = Duration::from_millis(100);
/// The longest a change of a slow document waits for the next one.
const MAX_DELAY: Duration = Duration::from_millis(250);

/// Bytes of messages read and not handled yet past which the reader waits. One message is
/// always taken, however large ([`tx0_rpc::MAX_MESSAGE`] bounds it).
pub(crate) const QUEUED_BYTES: usize = 64 << 20;
/// Bytes of the texts of open documents past which the one changed least recently is no
/// longer kept.
pub(crate) const DOCUMENT_BYTES: usize = 256 << 20;
/// Open documents kept at most, by the same rule.
pub(crate) const MAX_DOCUMENTS: usize = 10_000;
/// Code actions waiting for an analysis at most; past that the oldest is answered with
/// `ContentModified`.
pub(crate) const MAX_WAITING: usize = 64;
/// Bytes of older texts kept for the code actions that wait for them, by the same rule.
pub(crate) const ASKED_BYTES: usize = 64 << 20;
/// Diagnostics published for one document at most, in the order of the findings; one more
/// says how many are not shown.
pub(crate) const MAX_DIAGNOSTICS: usize = 1_000;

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
    /// The findings of the current text that have a fix, once `analysed` equals `ticket`:
    /// what code actions need.
    findings: Vec<Finding>,
    analysed: Option<u64>,
    /// When the document was last opened or changed, by the count of such events, to tell
    /// the one changed least recently.
    touched: u64,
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
    /// Bytes of the texts in `asked`.
    asked_bytes: usize,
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
            self.asked_bytes -= job.text.len();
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

/// The events for the main thread, in order. Messages count with their size: while those
/// queued hold [`QUEUED_BYTES`], the reader waits for room, and so does a client that
/// writes faster than the server handles its messages, or that does not read the answers.
/// Results of analyses never wait.
#[derive(Default)]
struct Queue {
    state: Mutex<Queued>,
    ready: Condvar,
    room: Condvar,
}

#[derive(Default)]
struct Queued {
    events: VecDeque<(Event, usize)>,
    bytes: usize,
    /// The main thread is gone; what comes is dropped.
    closed: bool,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Queued> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues an event of `bytes`, waiting while the queue is full; false once the main
    /// thread is gone.
    fn push(&self, event: Event, bytes: usize) -> bool {
        let mut state = self.lock();
        while bytes > 0 && state.bytes > 0 && state.bytes + bytes > QUEUED_BYTES && !state.closed {
            state = self.room.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
        if state.closed {
            return false;
        }
        state.bytes += bytes;
        state.events.push_back((event, bytes));
        drop(state);
        self.ready.notify_one();
        true
    }

    /// The next event, waiting for one.
    fn pop(&self) -> Event {
        let mut state = self.lock();
        loop {
            if let Some((event, bytes)) = state.events.pop_front() {
                state.bytes -= bytes;
                drop(state);
                if bytes > 0 {
                    self.room.notify_all();
                }
                return event;
            }
            state = self.ready.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Lets the other threads go: nothing is queued from now on.
    fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        state.events.clear();
        state.bytes = 0;
        drop(state);
        self.room.notify_all();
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
    /// Bytes of the texts of `documents`.
    document_bytes: usize,
    /// Counts openings and changes, for [`Document::touched`].
    touches: u64,
    /// Hashes of the documents let go for the budget, the latest [`MAX_DOCUMENTS`], so that
    /// their next change opens them again; in the order they went.
    evicted: HashSet<u64>,
    evicted_order: VecDeque<u64>,
    tickets: u64,
    waiting: VecDeque<Waiting>,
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
    let queue = Arc::new(Queue::default());
    spawn_reader(input, Arc::clone(&queue));
    spawn_analysis(Arc::clone(&checker), Arc::clone(&shared), context.clone(), Arc::clone(&queue));
    let mut server = Server {
        checker,
        root: root.to_owned(),
        shared,
        documents: BTreeMap::new(),
        document_bytes: 0,
        touches: 0,
        evicted: HashSet::new(),
        evicted_order: VecDeque::new(),
        tickets: 0,
        waiting: VecDeque::new(),
        shutdown: None,
        draining: false,
        shutting_down: false,
    };
    let result = server.run(&queue, output);
    queue.close();
    server.shared.lock().stop = true;
    server.shared.wake.notify_all();
    result.map_err(|e| Error::Io(PathBuf::from("<lsp>"), e))
}

/// Reads messages on a thread of its own, so that the server answers while the next message
/// has not arrived. The thread ends with the input.
fn spawn_reader(input: impl BufRead + Send + 'static, queue: Arc<Queue>) {
    thread::spawn(move || {
        let mut reader = HeaderReader::new(input);
        loop {
            let (event, bytes) = match reader.read() {
                // A parsed message holds about as much as its text.
                Ok(Some(text)) => (Event::Message(Message::parse(&text)), text.len()),
                Ok(None) => (Event::End(None), 0),
                Err(error) => (Event::End(Some(error)), 0),
            };
            let end = matches!(event, Event::End(_));
            if !queue.push(event, bytes) || end {
                return;
            }
        }
    });
}

/// Analyses one job at a time until told to stop.
fn spawn_analysis(checker: Arc<Checker>, shared: Arc<Shared>, context: Context, queue: Arc<Queue>) {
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
            if !queue.push(Event::Analysed(result), 0) {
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
        partial: true,
    };
    // No result: every rule is off for this document.
    let Some(report) = checker.check_text(&request, &job.path, &job.text) else { return Some(Vec::new()) };
    Some(crate::check::merged(report.findings, report.problems))
}

/// A hash of a URI, to remember documents by in little room.
fn uri_hash(uri: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    uri.hash(&mut hasher);
    hasher.finish()
}

fn uri_of(params: Option<&Value>) -> Option<&str> {
    params.and_then(|p| p.get("textDocument")).and_then(|d| d.get("uri")).and_then(Value::as_str)
}

impl Server {
    fn run(&mut self, queue: &Queue, output: &mut dyn Write) -> io::Result<()> {
        let mut outgoing = Vec::new();
        // The input ended or `exit` came: end once the waiting analyses are published.
        let mut ending = false;
        loop {
            match queue.pop() {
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
                        if self.waiting.len() >= MAX_WAITING {
                            self.give_up(0, out);
                        }
                        self.waiting.push_back(Waiting { id, uri, ticket, params });
                        return;
                    }
                    Some(document) => Ok(code_actions(
                        self.checker.packs(),
                        &uri,
                        &document.text,
                        &document.findings,
                        params.as_ref(),
                    )),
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
                let waiting = self.unwait(at);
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
                self.open(&uri, text, version, out);
                self.enqueue(&[uri], out);
            }
            "textDocument/didChange" => {
                let version = document.and_then(|d| d.get("version")).and_then(Value::as_i64).unwrap_or(0);
                // Full synchronisation: the last change holds the whole text.
                let changes =
                    params.and_then(|p| p.get("contentChanges")).and_then(Value::as_array).unwrap_or(&[]);
                let Some(text) = changes.last().and_then(|c| c.get("text")).and_then(Value::as_str) else {
                    return;
                };
                // A document no longer kept for its size comes back with its whole text; one
                // never opened is not checked.
                if !self.documents.contains_key(&uri) && !self.unevict(&uri) {
                    return;
                }
                self.open(&uri, text.into(), version, out);
                self.enqueue(&[uri], out);
            }
            "textDocument/didSave" if uri.ends_with(&format!("/{CONFIG_FILE}")) => {
                self.reload_config();
                let open: Vec<String> = self.documents.keys().cloned().collect();
                self.enqueue(&open, out);
            }
            "textDocument/didClose" => {
                self.unevict(&uri);
                self.close(&uri, out);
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

    /// Makes `text` the text of the document at `uri`, opening it if it is not open, and
    /// keeps the open documents within [`DOCUMENT_BYTES`] and [`MAX_DOCUMENTS`].
    fn open(&mut self, uri: &str, content: Arc<str>, version: i64, out: &mut Vec<Message>) {
        self.touches += 1;
        self.document_bytes += content.len();
        if let Some(open) = self.documents.get_mut(uri) {
            self.document_bytes -= open.text.len();
            open.text = content;
            open.version = version;
            open.touched = self.touches;
        } else {
            let touched = self.touches;
            let open =
                Document { text: content, version, ticket: 0, findings: Vec::new(), analysed: None, touched };
            self.documents.insert(uri.to_owned(), open);
        }
        while self.documents.len() > 1
            && (self.document_bytes > DOCUMENT_BYTES || self.documents.len() > MAX_DOCUMENTS)
        {
            let Some(oldest) = self.documents.iter().min_by_key(|(_, d)| d.touched).map(|(u, _)| u.clone())
            else {
                break;
            };
            let message = format!(
                "tx0 stopped checking {oldest}: the open documents hold more than {} MiB or number more \
                 than {MAX_DOCUMENTS}; it is checked again when it changes",
                DOCUMENT_BYTES >> 20
            );
            let params = obj(vec![("type", num(2u8)), ("message", text(&message))]);
            out.push(Message::Notification { method: "window/logMessage".into(), params: Some(params) });
            self.close(&oldest, out);
            let hash = uri_hash(&oldest);
            if self.evicted.insert(hash) {
                self.evicted_order.push_back(hash);
            }
            while self.evicted_order.len() > MAX_DOCUMENTS {
                let gone = self.evicted_order.pop_front().expect("more than the limit");
                self.evicted.remove(&gone);
            }
        }
    }

    /// Whether the document at `uri` was let go for the budget of open documents, and is no
    /// longer counted so.
    fn unevict(&mut self, uri: &str) -> bool {
        let hash = uri_hash(uri);
        if !self.evicted.remove(&hash) {
            return false;
        }
        self.evicted_order.retain(|h| *h != hash);
        true
    }

    /// Forgets a document: its diagnostics are cleared and the code actions about it
    /// answered with none.
    fn close(&mut self, uri: &str, out: &mut Vec<Message>) {
        if let Some(document) = self.documents.remove(uri) {
            self.document_bytes -= document.text.len();
        }
        {
            let mut work = self.shared.lock();
            work.latest.remove(uri);
            work.cost.remove(uri);
        }
        out.push(diagnostics_message(uri, None, &[], ""));
        // Nothing to fix in a closed document.
        while let Some(at) = self.waiting.iter().position(|w| w.uri == uri) {
            let waiting = self.unwait(at);
            out.push(Message::Response { id: Some(waiting.id), result: Ok(Value::Array(Vec::new())) });
        }
    }

    /// Takes a request off the waiting ones, and the older text it waited for when no other
    /// request waits for that.
    fn unwait(&mut self, at: usize) -> Waiting {
        let waiting = self.waiting.remove(at).expect("a waiting request");
        if !self.waiting.iter().any(|w| w.ticket == waiting.ticket) {
            let mut work = self.shared.lock();
            if let Some(job) = work.asked.iter().position(|j| j.ticket == waiting.ticket) {
                let job = work.asked.remove(job).expect("an asked job");
                work.asked_bytes -= job.text.len();
            }
        }
        waiting
    }

    /// Answers a waiting request with `ContentModified`, as the protocol has a server do
    /// when it does not answer for a text that has changed.
    fn give_up(&mut self, at: usize, out: &mut Vec<Message>) {
        let waiting = self.unwait(at);
        let error = RpcError::new(
            codes::CONTENT_MODIFIED,
            "the document changed; too many requests waited for older texts",
        );
        out.push(Message::Response { id: Some(waiting.id), result: Err(error) });
    }

    /// Hands the current text of documents to the analysis thread. A text that waited and
    /// that no request is about is replaced.
    fn enqueue(&mut self, uris: &[String], out: &mut Vec<Message>) {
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
                work.asked_bytes += replaced.text.len();
                work.asked.push_back(replaced);
            }
        }
        // Past the bytes for older texts, the requests that wait for the oldest are given up.
        let mut oldest = Vec::new();
        while work.asked_bytes > ASKED_BYTES && work.asked.len() > 1 {
            let job = work.asked.pop_front().expect("more than one asked job");
            work.asked_bytes -= job.text.len();
            oldest.push(job.ticket);
        }
        drop(work);
        self.shared.wake.notify_all();
        for ticket in oldest {
            while let Some(at) = self.waiting.iter().position(|w| w.ticket == ticket) {
                self.give_up(at, out);
            }
        }
    }

    /// Publishes a result for the current text of its document and answers the requests
    /// that waited for it.
    fn analysed(&mut self, result: Analysed, out: &mut Vec<Message>) {
        let Analysed { job, findings, failed } = result;
        let mut work = self.shared.lock();
        work.taken -= 1;
        let Some(document) = self.documents.get_mut(&job.uri) else {
            // Closed meanwhile: the time its analysis took is not needed any more.
            work.cost.remove(&job.uri);
            return;
        };
        drop(work);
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
        let (answered, rest): (VecDeque<Waiting>, VecDeque<Waiting>) =
            std::mem::take(&mut self.waiting).into_iter().partition(|w| w.ticket == job.ticket);
        self.waiting = rest;
        for waiting in answered {
            let actions =
                code_actions(self.checker.packs(), &job.uri, &job.text, &findings, waiting.params.as_ref());
            out.push(Message::Response { id: Some(waiting.id), result: Ok(actions) });
        }
        if current {
            // Code actions are all that asks for them later.
            document.findings = findings.into_iter().filter(|f| f.fix.is_some()).collect();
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

/// The quick fixes of the findings of `text` within the range a request asks about. A fix
/// that would add syntax errors to the document is not offered.
fn code_actions(
    packs: &[LanguagePack],
    uri: &str,
    text_of_file: &str,
    findings: &[Finding],
    params: Option<&Value>,
) -> Value {
    let index = LineIndex::new(text_of_file);
    let wanted = params.and_then(|p| p.get("range")).and_then(|r| read_range(r, &index, text_of_file));
    let mut actions = Vec::new();
    let mut guard = None;
    for finding in findings {
        let Some(fix) = &finding.fix else { continue };
        if wanted.is_some_and(|w| finding.span.end < w.start || finding.span.start > w.end) {
            continue;
        }
        let guard = guard.get_or_insert_with(|| SyntaxGuard::new(packs, &finding.path, text_of_file));
        if guard.rejects(&fix.edits) {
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

/// The diagnostics of a document: the first [`MAX_DIAGNOSTICS`] findings, and past those one
/// more at the start of the file that says how many are not shown.
fn diagnostics_message(uri: &str, version: Option<i64>, findings: &[Finding], text_of_file: &str) -> Message {
    let index = LineIndex::new(text_of_file);
    let ids = tx0_diagnostics::finding_ids(findings);
    let shown = findings.len().min(MAX_DIAGNOSTICS);
    let mut diagnostics: Vec<Value> = findings[..shown]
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
    if findings.len() > shown {
        let message = format!(
            "tx0 shows the first {shown} of {} findings in this file; `tx0 check` lists all",
            findings.len()
        );
        diagnostics.push(obj(vec![
            ("range", range(&index, text_of_file, Span::new(0, 0))),
            ("severity", num(3u8)),
            ("source", text("tx0")),
            ("message", text(&message)),
        ]));
    }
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

#[cfg(test)]
mod action_tests {
    use tx0_diagnostics::{Applicability, Edit, Finding, Fix, Severity, Span};

    use super::code_actions;

    fn finding(edit: Edit) -> Finding {
        Finding {
            rule: "tx0/go:x".into(),
            severity: Severity::Warning,
            path: "p.go".into(),
            span: Span::new(0, 1),
            message: String::new(),
            labels: Vec::new(),
            notes: Vec::new(),
            fix: Some(Fix {
                description: "change it".into(),
                applicability: Applicability::Unsafe,
                edits: vec![edit],
            }),
            identity: tx0_diagnostics::identity("tx0/go:x", "", "", 0),
        }
    }

    #[test]
    fn fixes_that_would_break_the_syntax_are_not_offered() {
        let text = "package p\n\nfunc f(a string, b ...string) {}\n";
        let close = u32::try_from(text.find(") {").unwrap()).unwrap();
        let a = u32::try_from(text.find("a string").unwrap()).unwrap();
        let findings = [
            finding(Edit { span: Span::new(close, close + 1), replacement: String::new() }),
            finding(Edit { span: Span::new(a, a + 1), replacement: "x".into() }),
        ];
        let checker = crate::check::checker();
        let actions = code_actions(checker.packs(), "file:///p.go", text, &findings, None);
        let tx0_json::Value::Array(actions) = actions else { panic!("not a list: {actions:?}") };
        assert_eq!(actions.len(), 1, "{actions:?}");
        assert!(format!("{:?}", actions[0]).contains("\"x\""), "{actions:?}");
    }
}
