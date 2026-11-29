//! The memory of `tx0 lsp` over a long session, measured on the child process: many open
//! documents, a client that stops reading the answers, documents opened and closed by the
//! thousand, a code action after every change, and a document with thousands of findings.
//! Each session must stay below its own cap, polled while it runs; without the bounds of
//! the server each would grow with what the client sends.

mod common;

use std::fmt::Write as _;
use std::io::{BufReader, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use common::{Project, json, str_at};
use tx0_json::Value;

/// Past this a session is ended at once, whatever its own cap: far above what a bounded
/// server takes, far below what the machine has.
const HARD_CAP: u64 = 1536 << 20;

/// A running `tx0 lsp` with a watchdog on its resident set.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    messages: Arc<Mutex<Vec<Value>>>,
    peak: Arc<AtomicU64>,
    done: Arc<AtomicBool>,
    killed: Arc<AtomicBool>,
    watchdog: Option<JoinHandle<()>>,
}

fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_json()
}

fn kill(pid: u32) {
    #[cfg(unix)]
    let _ = std::process::Command::new("kill").args(["-KILL", &pid.to_string()]).status();
    #[cfg(windows)]
    let _ = std::process::Command::new("taskkill").args(["/F", "/T", "/PID", &pid.to_string()]).status();
}

impl Server {
    /// Starts the server on the project; with `read`, every message it sends is collected,
    /// without, its output is never read.
    fn start(project: &Project, read: bool) -> Self {
        let mut child = project
            .command()
            .args(["lsp"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let messages = Arc::new(Mutex::new(Vec::new()));
        if read {
            let stdout = child.stdout.take().unwrap();
            let messages = Arc::clone(&messages);
            thread::spawn(move || {
                let mut reader = tx0_rpc::HeaderReader::new(BufReader::new(stdout));
                while let Ok(Some(message)) = reader.read() {
                    messages.lock().unwrap().push(json(&message));
                }
            });
        }
        let (peak, done, killed) =
            (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let pid = child.id();
        let watchdog = {
            let (peak, done, killed) = (Arc::clone(&peak), Arc::clone(&done), Arc::clone(&killed));
            thread::spawn(move || {
                while !done.load(Ordering::Relaxed) {
                    if let Some(rss) = tx0_sys::usage::resident(pid) {
                        peak.fetch_max(rss, Ordering::Relaxed);
                        if rss > HARD_CAP {
                            killed.store(true, Ordering::Relaxed);
                            kill(pid);
                            return;
                        }
                    }
                    thread::sleep(Duration::from_millis(20));
                }
            })
        };
        let mut server =
            Self { stdin: child.stdin.take(), child, messages, peak, done, killed, watchdog: Some(watchdog) };
        let root = quoted(&project.uri(""));
        server.request(1, "initialize", &format!(r#"{{"rootUri":{root},"capabilities":{{}}}}"#));
        server.notify("initialized", "{}");
        server
    }

    fn send(&mut self, body: &str) -> bool {
        let Some(stdin) = &mut self.stdin else { return false };
        stdin
            .write_all(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes())
            .and_then(|()| stdin.write_all(body.as_bytes()))
            .and_then(|()| stdin.flush())
            .is_ok()
    }

    fn request(&mut self, id: u64, method: &str, params: &str) -> bool {
        self.send(&format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{params}}}"#))
    }

    fn notify(&mut self, method: &str, params: &str) -> bool {
        self.send(&format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#))
    }

    fn open(&mut self, uri: &str, text: &str) -> bool {
        let params = format!(
            r#"{{"textDocument":{{"uri":{},"languageId":"x","version":1,"text":{}}}}}"#,
            quoted(uri),
            quoted(text)
        );
        self.notify("textDocument/didOpen", &params)
    }

    fn change(&mut self, uri: &str, version: u64, text: &str) -> bool {
        let params = format!(
            r#"{{"textDocument":{{"uri":{},"version":{version}}},"contentChanges":[{{"text":{}}}]}}"#,
            quoted(uri),
            quoted(text)
        );
        self.notify("textDocument/didChange", &params)
    }

    fn close(&mut self, uri: &str) -> bool {
        self.notify("textDocument/didClose", &format!(r#"{{"textDocument":{{"uri":{}}}}}"#, quoted(uri)))
    }

    fn rss(&self) -> u64 {
        tx0_sys::usage::resident(self.child.id()).unwrap_or(0)
    }

    /// Waits until `done` holds for the messages so far, at most `limit`.
    fn wait_for(&self, limit: Duration, done: impl Fn(&[Value]) -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < limit {
            if done(&self.messages.lock().unwrap()) {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// Ends the session, politely when the server still reads, and returns the messages
    /// and the peak of the resident set.
    fn finish(mut self) -> (Vec<Value>, u64) {
        if self.request(999_999, "shutdown", "null") {
            self.notify("exit", "{}");
        }
        drop(self.stdin.take());
        let start = Instant::now();
        while self.child.try_wait().ok().flatten().is_none() && start.elapsed() < Duration::from_secs(60) {
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.done.store(true, Ordering::Relaxed);
        if let Some(watchdog) = self.watchdog.take() {
            watchdog.join().unwrap();
        }
        let killed = self.killed.load(Ordering::Relaxed);
        let peak = self.peak.load(Ordering::Relaxed);
        assert!(!killed, "the server reached {} MiB and was ended", HARD_CAP >> 20);
        // The reader ends with the output.
        thread::sleep(Duration::from_millis(100));
        let messages = std::mem::take(&mut *self.messages.lock().unwrap());
        (messages, peak)
    }
}

fn method_is<'a>(messages: &'a [Value], method: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    messages.iter().filter(move |m| m.get("method").and_then(Value::as_str) == Some(method))
}

/// Python with `functions` functions of several findings each, and a comment of `pad`
/// bytes.
fn python(functions: usize, pad: usize) -> String {
    let mut text = String::new();
    for i in 0..functions {
        let _ =
            write!(text, "def f{i}(x):\n    try:\n        return x == None\n    except:\n        pass\n\n");
    }
    text.push('#');
    text.push_str(&"x".repeat(pad));
    text.push('\n');
    text
}

fn mib(bytes: u64) -> u64 {
    bytes >> 20
}

#[test]
fn open_documents_are_kept_within_their_budget() {
    let project = Project::new();
    let mut server = Server::start(&project, true);
    // 600 MiB of text in 2,400 documents, more than twice the budget of 256 MiB.
    let text = "x".repeat(256 << 10);
    for i in 0..2_400 {
        assert!(server.open(&project.uri(&format!("d{i:05}.txt")), &text));
    }
    let last = project.uri("d02399.txt");
    // The documents changed least recently are no longer kept, and the client is told.
    assert!(server.wait_for(Duration::from_secs(120), |m| {
        method_is(m, "window/logMessage")
            .filter(|m| str_at(m, "params.message").contains("stopped checking"))
            .count()
            >= 1_000
    }));
    // The newest is still open: a code action about it is answered.
    let params = format!(r#"{{"textDocument":{{"uri":{}}},"context":{{"diagnostics":[]}}}}"#, quoted(&last));
    assert!(server.request(2, "textDocument/codeAction", &params));
    assert!(server.wait_for(Duration::from_secs(60), |m| {
        m.iter().any(|m| m.get("id").and_then(Value::as_u64) == Some(2))
    }));
    // A document let go comes back with its next change.
    let first = project.uri("d00000.txt");
    assert!(server.change(&first, 5, "x = 1\n"));
    assert!(server.wait_for(Duration::from_secs(60), |m| {
        method_is(m, "textDocument/publishDiagnostics").any(|m| {
            str_at(m, "params.uri") == first
                && m.get("params").and_then(|p| p.get("version")).and_then(Value::as_i64) == Some(5)
        })
    }));
    let (messages, peak) = server.finish();
    let stopped: Vec<&str> = method_is(&messages, "window/logMessage")
        .map(|m| str_at(m, "params.message"))
        .filter(|m| m.contains("stopped checking"))
        .collect();
    assert!(stopped[0].contains("d00000.txt"), "the oldest goes first: {}", stopped[0]);
    assert!(stopped.iter().all(|m| !m.contains("d02399.txt")));
    eprintln!("2,400 documents of 256 KiB: peak {} MiB, {} no longer kept", mib(peak), stopped.len());
    assert!(peak < 450 << 20, "the server took {} MiB for 600 MiB of documents", mib(peak));
}

#[test]
fn a_client_that_stops_reading_is_slowed_down() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let mut server = Server::start(&project, false);
    let uri = project.uri("a.py");
    // The diagnostics of the first text are more than a pipe holds, so the server's output
    // blocks once they are published; the changes keep coming, 500 MiB of them.
    assert!(server.open(&uri, &python(500, 0)));
    thread::sleep(Duration::from_secs(15));
    let text = python(1, 256 << 10);
    let stdin = server.stdin.take().unwrap();
    let sent = Arc::new(AtomicU64::new(0));
    let writer = {
        let (sent, text, uri) = (Arc::clone(&sent), text.clone(), uri.clone());
        thread::spawn(move || {
            let mut stdin = stdin;
            for version in 2..2_002u64 {
                let body = format!(
                    r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":{{"uri":{},"version":{version}}},"contentChanges":[{{"text":{}}}]}}}}"#,
                    quoted(&uri),
                    quoted(&format!("{text}#{version}\n"))
                );
                let framed = format!("Content-Length: {}\r\n\r\n{body}", body.len());
                if stdin.write_all(framed.as_bytes()).is_err() {
                    return;
                }
                sent.fetch_add(framed.len() as u64, Ordering::Relaxed);
            }
        })
    };
    // The writer blocks once the server waits for room; it is let go when the server ends.
    let start = Instant::now();
    while !writer.is_finished() && start.elapsed() < Duration::from_secs(20) {
        thread::sleep(Duration::from_millis(50));
    }
    let rss = server.rss();
    let sent = sent.load(Ordering::Relaxed);
    let (_, peak) = server.finish();
    let _ = writer.join();
    eprintln!(
        "client not reading: {} MiB sent, resident {} MiB, peak {} MiB",
        mib(sent),
        mib(rss),
        mib(peak)
    );
    assert!(peak < 300 << 20, "the server took {} MiB while its output was not read", mib(peak));
}

#[test]
fn closed_documents_leave_nothing_behind() {
    let project = Project::new();
    let mut server = Server::start(&project, true);
    let long = "n".repeat(32 << 10);
    let mut after_first = 0;
    let mut published = 0;
    for cycle in 0..6 {
        let uris: Vec<String> = (0..400).map(|i| project.uri(&format!("{long}{cycle}-{i}.py"))).collect();
        for uri in &uris {
            assert!(server.open(uri, "x = 1\n"));
        }
        // Each analysed before it is closed, so that the time it took was noted.
        published += uris.len();
        assert!(server.wait_for(Duration::from_secs(120), |m| {
            method_is(m, "textDocument/publishDiagnostics").count() >= published
        }));
        for uri in &uris {
            assert!(server.close(uri));
        }
        published += uris.len();
        assert!(server.wait_for(Duration::from_secs(60), |m| {
            method_is(m, "textDocument/publishDiagnostics").count() >= published
        }));
        if cycle == 0 {
            after_first = server.rss();
        }
    }
    let last = server.rss();
    let (_, peak) = server.finish();
    eprintln!(
        "2,400 documents with 32 KiB names opened and closed: {} MiB after the first 400, {} MiB after all, peak {} MiB",
        mib(after_first),
        mib(last),
        mib(peak)
    );
    assert!(
        last < after_first + (40 << 20),
        "{} MiB after the first cycle, {} MiB after six",
        mib(after_first),
        mib(last)
    );
}

#[test]
fn code_actions_on_old_texts_are_answered_and_bounded() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let mut server = Server::start(&project, true);
    let uri = project.uri("a.py");
    let text = python(200, 256 << 10);
    assert!(server.open(&uri, &text));
    let requests = 1_500u64;
    for i in 0..requests {
        assert!(server.change(&uri, i + 2, &format!("{text}#{i}\n")));
        let params = format!(
            r#"{{"textDocument":{{"uri":{}}},"range":{{"start":{{"line":0,"character":0}},"end":{{"line":0,"character":0}}}},"context":{{"diagnostics":[]}}}}"#,
            quoted(&uri)
        );
        assert!(server.request(100 + i, "textDocument/codeAction", &params));
    }
    let answered = |m: &[Value]| {
        m.iter()
            .filter(|m| {
                m.get("id").and_then(Value::as_u64).is_some_and(|id| (100..100 + requests).contains(&id))
            })
            .count()
    };
    assert!(server.wait_for(Duration::from_secs(240), |m| answered(m) as u64 == requests));
    let (messages, peak) = server.finish();
    let modified = messages
        .iter()
        .filter(|m| m.get("error").and_then(|e| e.get("code")).and_then(Value::as_i64) == Some(-32_801))
        .count();
    eprintln!("{requests} code actions on changing text: {modified} given up, peak {} MiB", mib(peak));
    assert!(peak < 300 << 20, "the server took {} MiB for requests on old texts", mib(peak));
}

#[test]
fn diagnostics_of_one_document_are_capped_with_a_note() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let mut server = Server::start(&project, true);
    let uri = project.uri("a.py");
    assert!(server.open(&uri, &python(600, 0)));
    assert!(
        server
            .wait_for(Duration::from_secs(120), |m| method_is(m, "textDocument/publishDiagnostics").count()
                >= 1)
    );
    let (messages, _) = server.finish();
    let publish = method_is(&messages, "textDocument/publishDiagnostics").next().unwrap();
    let diagnostics =
        publish.get("params").and_then(|p| p.get("diagnostics")).and_then(Value::as_array).unwrap();
    assert_eq!(diagnostics.len(), 1_001);
    let note = str_at(&diagnostics[1_000], "message");
    assert!(note.starts_with("tx0 shows the first 1000 of "), "{note}");
    assert!(note.ends_with(" findings in this file; `tx0 check` lists all"), "{note}");
}
