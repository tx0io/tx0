//! `tx0 lsp` over standard input and output, as an editor drives it.

mod common;

use std::fmt::Write as _;

use common::{Project, array_at, at, json, str_at, u64_at};
use tx0_json::Value;

/// A session: the messages an editor sends, framed with `Content-Length` headers.
#[derive(Default)]
struct Session {
    input: String,
}

fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_json()
}

impl Session {
    fn raw(&mut self, body: &str) -> &mut Self {
        let _ = write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len());
        self
    }

    fn request(&mut self, id: u64, method: &str, params: &str) -> &mut Self {
        self.raw(&format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{params}}}"#))
    }

    fn notify(&mut self, method: &str, params: &str) -> &mut Self {
        self.raw(&format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#))
    }

    fn initialize(&mut self, project: &Project) -> &mut Self {
        let root = quoted(&project.uri(""));
        self.request(1, "initialize", &format!(r#"{{"rootUri":{root},"capabilities":{{}}}}"#))
            .notify("initialized", "{}")
    }

    fn open(&mut self, uri: &str, language: &str, text: &str) -> &mut Self {
        let params = format!(
            r#"{{"textDocument":{{"uri":{},"languageId":"{language}","version":1,"text":{}}}}}"#,
            quoted(uri),
            quoted(text)
        );
        self.notify("textDocument/didOpen", &params)
    }

    fn change(&mut self, uri: &str, version: u64, text: &str) -> &mut Self {
        let params = format!(
            r#"{{"textDocument":{{"uri":{},"version":{version}}},"contentChanges":[{{"text":{}}}]}}"#,
            quoted(uri),
            quoted(text)
        );
        self.notify("textDocument/didChange", &params)
    }

    fn shutdown(&mut self, id: u64) -> &mut Self {
        self.raw(&format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"shutdown"}}"#)).notify("exit", "{}")
    }

    /// Runs the server on the session and returns every message it sent.
    fn run(&self, project: &Project) -> Vec<Value> {
        let run = project.tx0_with_input(&["lsp"], self.input.as_bytes());
        assert_eq!(run.code, Some(0), "{run:?}");
        let mut reader = tx0_rpc::HeaderReader::new(run.stdout.as_bytes());
        let mut messages = Vec::new();
        while let Some(message) = reader.read().unwrap() {
            messages.push(json(&message));
        }
        messages
    }
}

fn response(messages: &[Value], id: u64) -> &Value {
    messages
        .iter()
        .find(|m| m.get("id").and_then(Value::as_u64) == Some(id))
        .unwrap_or_else(|| panic!("no response {id}"))
}

/// The diagnostics published for a document, in order.
fn published<'a>(messages: &'a [Value], uri: &str) -> Vec<&'a Value> {
    messages
        .iter()
        .filter(|m| m.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics"))
        .filter(|m| str_at(m, "params.uri") == uri)
        .collect()
}

/// The byte offset of an LSP position in UTF-16 code units.
fn offset(text: &str, position: &Value) -> usize {
    let line = usize::try_from(u64_at(position, "line")).unwrap();
    let character = usize::try_from(u64_at(position, "character")).unwrap();
    let start: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
    let mut units = 0;
    for (i, c) in text[start..].char_indices() {
        if units == character {
            return start + i;
        }
        units += c.len_utf16();
    }
    text.len()
}

const C_WITH_EMOJI: &str = "long f(void) {\n  /* 😀 */ return 10l;\n}\n";

#[test]
fn diagnostics_use_utf16_columns_and_quick_fixes_edit_correctly() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let uri = project.uri("a.c");
    let fixed = C_WITH_EMOJI.replace("10l", "10L");
    let messages = Session::default()
        .initialize(&project)
        .open(&uri, "c", C_WITH_EMOJI)
        .request(2, "textDocument/codeAction", &format!(
            r#"{{"textDocument":{{"uri":{}}},"range":{{"start":{{"line":1,"character":0}},"end":{{"line":1,"character":22}}}},"context":{{"diagnostics":[]}}}}"#,
            quoted(&uri)
        ))
        .request(3, "textDocument/codeAction", &format!(
            r#"{{"textDocument":{{"uri":{}}},"range":{{"start":{{"line":0,"character":0}},"end":{{"line":0,"character":3}}}}}}"#,
            quoted(&uri)
        ))
        .change(&uri, 2, &fixed)
        .shutdown(9)
        .run(&project);

    let capabilities = at(response(&messages, 1), "result.capabilities");
    assert_eq!(str_at(capabilities, "positionEncoding"), "utf-16");
    assert_eq!(u64_at(capabilities, "textDocumentSync.change"), 1, "full synchronisation");

    let diagnostics = published(&messages, &uri);
    assert_eq!(diagnostics.len(), 2, "after open and after the change");
    let first = array_at(diagnostics[0], "params.diagnostics");
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(str_at(&first[0], "code"), "tx0/c:lowercase-long-suffix");
    assert_eq!(u64_at(&first[0], "severity"), 2);
    assert_eq!(str_at(&first[0], "source"), "tx0");
    let id = str_at(&first[0], "data.id");
    assert!(tx0_diagnostics::is_well_formed(id), "the id that tx0 check prints: {id}");
    assert_eq!(u64_at(diagnostics[0], "params.version"), 1);

    // The emoji is four bytes, one character and two UTF-16 code units.
    let line = C_WITH_EMOJI.lines().nth(1).unwrap();
    let byte_column = line.find("10l").unwrap();
    let utf16_column = line[..byte_column].encode_utf16().count();
    assert_ne!(utf16_column, byte_column);
    assert_ne!(utf16_column, line[..byte_column].chars().count());
    let start = at(&first[0], "range.start");
    assert_eq!((u64_at(start, "line"), u64_at(start, "character")), (1, utf16_column as u64));
    let range = at(&first[0], "range");
    let span = offset(C_WITH_EMOJI, at(range, "start"))..offset(C_WITH_EMOJI, at(range, "end"));
    assert_eq!(&C_WITH_EMOJI[span], "10l");

    let actions = response(&messages, 2).get("result").unwrap().as_array().unwrap();
    assert_eq!(actions.len(), 1, "{actions:?}");
    assert_eq!(str_at(&actions[0], "kind"), "quickfix");
    // Preferred are safe fixes, which only rules of tier default have.
    assert_eq!(at(&actions[0], "isPreferred").as_bool(), Some(false));
    let edits = at(&actions[0], "edit.changes").get(&uri).unwrap().as_array().unwrap();
    let mut text = C_WITH_EMOJI.to_owned();
    for edit in edits.iter().rev() {
        let span = offset(&text, at(edit, "range.start"))..offset(&text, at(edit, "range.end"));
        text.replace_range(span, str_at(edit, "newText"));
    }
    assert_eq!(text, fixed);

    let elsewhere = response(&messages, 3).get("result").unwrap().as_array().unwrap();
    assert!(elsewhere.is_empty(), "no fix touches the first line: {elsewhere:?}");

    assert!(array_at(diagnostics[1], "params.diagnostics").is_empty(), "the change fixed it");
    assert_eq!(u64_at(diagnostics[1], "params.version"), 2);
    assert!(at(response(&messages, 9), "result").is_null());
}

/// A server that answers while the test runs, for steps that depend on its replies.
struct Live {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    messages: std::sync::mpsc::Receiver<Value>,
}

impl Live {
    fn start(project: &Project) -> Self {
        use std::process::Stdio;
        let mut child =
            project.command().arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = std::io::BufReader::new(child.stdout.take().unwrap());
        let (send, messages) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = tx0_rpc::HeaderReader::new(stdout);
            while let Ok(Some(message)) = reader.read() {
                if send.send(json(&message)).is_err() {
                    break;
                }
            }
        });
        Self { child, stdin, messages }
    }

    fn send(&mut self, session: &mut Session) {
        use std::io::Write;
        self.stdin.write_all(std::mem::take(&mut session.input).as_bytes()).unwrap();
        self.stdin.flush().unwrap();
    }

    /// The next diagnostics published for `uri`, skipping other messages.
    fn diagnostics(&self, uri: &str) -> Vec<Value> {
        loop {
            let message =
                self.messages.recv_timeout(std::time::Duration::from_secs(10)).expect("diagnostics");
            if published(std::slice::from_ref(&message), uri).len() == 1 {
                return array_at(&message, "params.diagnostics").to_vec();
            }
        }
    }

    /// The response to the request `id`, skipping other messages.
    #[cfg(target_os = "linux")]
    fn answer(&self, id: u64) -> Value {
        loop {
            let message = self.messages.recv_timeout(std::time::Duration::from_secs(60)).expect("answer");
            if message.get("id").and_then(Value::as_u64) == Some(id) {
                return message;
            }
        }
    }

    /// Resident memory of the server in bytes.
    #[cfg(target_os = "linux")]
    fn resident(&self) -> usize {
        let status = std::fs::read_to_string(format!("/proc/{}/status", self.child.id())).unwrap();
        let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:")).unwrap();
        line.trim().trim_end_matches("kB").trim().parse::<usize>().unwrap() * 1024
    }

    fn finish(mut self) {
        let mut session = Session::default();
        session.shutdown(99);
        self.send(&mut session);
        assert!(self.child.wait().unwrap().success());
    }
}

#[test]
fn changes_saves_and_closes_update_the_diagnostics() {
    let project = Project::new();
    let go = project.uri("main.go");
    let p = project.uri("p.go");
    let bad = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
    let redundant =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    let mut server = Live::start(&project);
    let mut session = Session::default();
    session.initialize(&project).open(&go, "go", "package main\n");
    server.send(&mut session);
    assert!(server.diagnostics(&go).is_empty());

    session.change(&go, 2, bad);
    server.send(&mut session);
    assert_eq!(server.diagnostics(&go).len(), 1);

    session.open(&p, "go", redundant);
    server.send(&mut session);
    assert!(server.diagnostics(&p).is_empty(), "redundant-break is not in the default tier");

    // Saving another file changes nothing; saving the configuration reloads it.
    project.write("tx0.toml", common::ALL_TIER);
    let save = |uri: &str| format!(r#"{{"textDocument":{{"uri":{}}}}}"#, quoted(uri));
    session.notify("textDocument/didSave", &save(&project.uri("other.go")));
    session.notify("textDocument/didSave", &save(&project.uri("tx0.toml")));
    server.send(&mut session);
    assert_eq!(server.diagnostics(&go).len(), 1);
    let after = server.diagnostics(&p);
    assert_eq!(after.len(), 1);
    assert_eq!(str_at(&after[0], "code"), "tx0/go:redundant-break");

    // A broken configuration leaves the server on the defaults.
    project.write("tx0.toml", "tier = \"bogus\"\n");
    session.notify("textDocument/didSave", &save(&project.uri("tx0.toml")));
    server.send(&mut session);
    assert_eq!(server.diagnostics(&go).len(), 1);
    assert!(server.diagnostics(&p).is_empty());

    session.notify("textDocument/didClose", &save(&go));
    server.send(&mut session);
    assert!(server.diagnostics(&go).is_empty(), "closing clears the diagnostics");
    server.finish();
}

#[test]
fn documents_outside_the_root_or_of_no_language_are_left_alone() {
    let project = Project::new();
    let outside = common::file_uri(&project.outside("elsewhere/main.go"));
    let messages = Session::default()
        .initialize(&project)
        .open(&outside, "go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n}\n")
        // Every text file is checked for secrets; an image is of no language and no text.
        .open(&project.uri("logo.png"), "plaintext", "x = x\n")
        .open("untitled:Untitled-1", "go", "package main\n")
        .change(&project.uri("never-opened.go"), 3, "package main\n")
        .shutdown(2)
        .run(&project);
    let notifications: Vec<&Value> = messages.iter().filter(|m| m.get("method").is_some()).collect();
    assert!(notifications.is_empty(), "{notifications:?}");
}

#[test]
fn the_root_comes_from_workspace_folders_with_escapes() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let escaped = project.uri("").replace("/repo", "/r%65po");
    let uri = project.uri("a.c");
    let messages = Session::default()
        .request(
            1,
            "initialize",
            &format!(
                r#"{{"rootUri":"file:///nowhere","workspaceFolders":[{{"uri":{},"name":"repo"}}]}}"#,
                quoted(&escaped)
            ),
        )
        .open(&uri, "c", C_WITH_EMOJI)
        .shutdown(2)
        .run(&project);
    let diagnostics = published(&messages, &uri);
    assert_eq!(array_at(diagnostics[0], "params.diagnostics").len(), 1, "tx0.toml of the folder is read");
}

#[test]
fn malformed_and_unknown_messages_get_errors_and_the_server_goes_on() {
    let project = Project::new();
    let uri = project.uri("main.go");
    let messages = Session::default()
        .initialize(&project)
        .raw("{not json")
        .raw(r#"{"jsonrpc":"1.0","id":5,"method":"initialize"}"#)
        .raw("[1,2]")
        .request(6, "textDocument/hover", "{}")
        .raw(r#"{"jsonrpc":"2.0","id":99,"result":null}"#)
        .notify("$/cancelRequest", r#"{"id":6}"#)
        .notify("textDocument/didOpen", "{}")
        .request(7, "textDocument/codeAction", "{}")
        .open(&uri, "go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n")
        .raw(r#"{"jsonrpc":"2.0","id":8,"method":"shutdown"}"#)
        .request(10, "textDocument/hover", "{}")
        .notify("exit", "{}")
        .request(11, "textDocument/hover", "{}")
        .run(&project);

    let errors: Vec<(Option<u64>, i64)> = messages
        .iter()
        .filter_map(|m| {
            let code = m.get("error")?.get("code")?.as_i64()?;
            Some((m.get("id").and_then(Value::as_u64), code))
        })
        .collect();
    assert_eq!(
        errors,
        [(None, -32_700), (None, -32_600), (None, -32_600), (Some(6), -32_601), (Some(10), -32_600),]
    );
    for error in messages.iter().filter(|m| m.get("error").is_some()) {
        assert_eq!(str_at(error, "jsonrpc"), "2.0");
        assert!(!str_at(error, "error.message").is_empty());
        assert!(error.get("id").is_some(), "an unreadable request is answered with a null id");
    }
    assert_eq!(array_at(response(&messages, 7), "result").len(), 0);
    assert_eq!(published(&messages, &uri).len(), 1, "the server kept working");
    assert!(messages.iter().all(|m| m.get("id").and_then(Value::as_u64) != Some(11)), "nothing after exit");
}

#[test]
fn broken_framing_ends_the_server_with_an_error() {
    let project = Project::new();
    let run = project.tx0_with_input(&["lsp"], b"Content-Type: text/plain\r\n\r\n{}");
    assert_eq!(run.code, Some(3), "{run:?}");
    assert!(run.stderr.contains("missing Content-Length header"), "{}", run.stderr);

    let cut = project.tx0_with_input(&["lsp"], b"Content-Length: 100\r\n\r\n{\"jsonrpc\"");
    assert_eq!(cut.code, Some(3), "{cut:?}");

    let empty = project.tx0_with_input(&["lsp"], b"");
    assert_eq!(empty.code, Some(0), "input that ends between messages ends the session");
}

/// Each change of a document that grows reads a longer message than the one before, which the
/// thread that reads them hands on to be freed. The memory stays as large as what the server
/// holds, however long the session.
#[cfg(target_os = "linux")]
#[test]
fn memory_stays_flat_over_thousands_of_changes_to_a_growing_document() {
    let project = Project::new();
    // Of no language: the reading and handing on of the texts is what is measured.
    let uri = project.uri("logo.png");
    let mut server = Live::start(&project);
    let mut session = Session::default();
    session.initialize(&project).open(&uri, "plaintext", "x");
    server.send(&mut session);
    let range = r#""range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}}"#;
    let action =
        format!(r#"{{"textDocument":{{"uri":{}}},{range},"context":{{"diagnostics":[]}}}}"#, quoted(&uri));
    // From 1 KiB to about 220 KiB, through every size in between.
    let mut text = "x".repeat(1024);
    let mut warm = 0;
    for i in 1..=5000u64 {
        let more = text.len() / 1000 + 1;
        text.extend((0..more).map(|k| if k % 40 == 39 { '\n' } else { 'x' }));
        session.change(&uri, i + 1, &text);
        if i % 50 == 0 {
            // A request about the current text is answered once it has been handled.
            session.request(i, "textDocument/codeAction", &action);
            server.send(&mut session);
            server.answer(i);
        }
        if i == 500 {
            warm = server.resident();
        }
    }
    let after = server.resident();
    assert!(after < warm + (5 << 20), "{} KiB after 500 changes, {} KiB after 5000", warm >> 10, after >> 10);
    server.finish();
}

/// The URI of a path as VS Code writes it: on Windows with the drive letter in lower case
/// and the colon escaped (`file:///c%3A/work`), elsewhere with the `localhost` authority
/// that some clients send.
fn editor_uri(project: &Project, rel: &str) -> String {
    let uri = project.uri(rel);
    if cfg!(windows) {
        let rest = uri.strip_prefix("file:///").unwrap();
        let (drive, path) = rest.split_once(':').unwrap();
        format!("file:///{}%3A{path}", drive.to_ascii_lowercase())
    } else {
        uri.replacen("file://", "file://localhost", 1)
    }
}

#[test]
fn uris_in_the_form_editors_write_them_are_analysed() {
    let project = Project::new();
    // Only a configuration read from the root reports this rule: the root must be found.
    project.write("tx0.toml", common::ALL_TIER);
    let root = editor_uri(&project, "");
    let uri = editor_uri(&project, "src/a.c");
    let messages = Session::default()
        .request(1, "initialize", &format!(r#"{{"rootUri":{},"capabilities":{{}}}}"#, quoted(&root)))
        .notify("initialized", "{}")
        .open(&uri, "c", C_WITH_EMOJI)
        .shutdown(2)
        .run(&project);
    let diagnostics = published(&messages, &uri);
    assert!(!diagnostics.is_empty(), "{messages:?}");
    let found = array_at(diagnostics.last().unwrap(), "params.diagnostics");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(str_at(&found[0], "code"), "tx0/c:lowercase-long-suffix");
}
