//! `tx0 lsp`: a language server that reports findings in the editor as you type.
//!
//! Open documents are checked from the editor's buffer, so unsaved changes count, after
//! every change. Fixes are offered as quick fixes. Positions are exchanged in UTF-16 code
//! units, which every client supports.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use tx0_check::Checker;
use tx0_config::{Config, Effective, resolve};
use tx0_diagnostics::{Finding, LineIndex, Severity, Span};
use tx0_json::{Number, Value};
use tx0_rpc::{Error as RpcError, HeaderReader, Message, codes, write_header_framed};
use tx0_rule::{Rule, analyze_in, finish};

use crate::check::{CONFIG_FILE, load_config, server_checker};
use crate::{Context, Error};

struct Document {
    text: String,
    version: i64,
    findings: Vec<Finding>,
}

struct Server<'a> {
    context: &'a Context,
    checker: Checker,
    root: PathBuf,
    config: Config,
    documents: BTreeMap<String, Document>,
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
    input: impl BufRead,
    output: &mut dyn Write,
) -> Result<(), Error> {
    let io = |e| Error::Io(PathBuf::from("<lsp>"), e);
    let mut server = Server {
        context,
        checker: server_checker(),
        root: root.to_owned(),
        config: Config::default(),
        documents: BTreeMap::new(),
        shutting_down: false,
    };
    let mut reader = HeaderReader::new(input);
    while let Some(text) = reader.read().map_err(io)? {
        let started = std::time::Instant::now();
        let mut outgoing = Vec::new();
        let done = match Message::parse(&text) {
            Err(error) => {
                outgoing.push(Message::Response { id: None, result: Err(error) });
                false
            }
            Ok(Message::Request { id, method, params }) => {
                let result = server.request(&method, params.as_ref());
                outgoing.push(Message::Response { id: Some(id), result });
                false
            }
            Ok(Message::Notification { method, params }) => {
                if method == "exit" {
                    true
                } else {
                    outgoing.extend(server.notification(&method, params.as_ref()));
                    false
                }
            }
            Ok(Message::Response { .. }) => false,
        };
        for message in outgoing {
            write_header_framed(&mut &mut *output, &message.to_json()).map_err(io)?;
        }
        crate::release_after(started);
        if done {
            break;
        }
    }
    Ok(())
}

fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Object(members.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn num(n: u64) -> Value {
    Value::Number(Number::from(n))
}

fn text(s: &str) -> Value {
    Value::String(s.to_owned())
}

impl Server<'_> {
    fn request(&mut self, method: &str, params: Option<&Value>) -> Result<Value, RpcError> {
        match method {
            "initialize" => {
                if let Some(root) = params.and_then(root_of) {
                    self.root = root;
                }
                self.reload_config();
                let sync = obj(vec![
                    ("openClose", Value::Bool(true)),
                    ("change", num(1)),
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
                self.shutting_down = true;
                Ok(Value::Null)
            }
            "textDocument/codeAction" => Ok(self.code_actions(params)),
            _ if self.shutting_down => {
                Err(RpcError::new(codes::INVALID_REQUEST, "the server is shutting down"))
            }
            _ => Err(RpcError::new(codes::METHOD_NOT_FOUND, format!("unknown method `{method}`"))),
        }
    }

    fn notification(&mut self, method: &str, params: Option<&Value>) -> Vec<Message> {
        let document = params.and_then(|p| p.get("textDocument"));
        let uri = document.and_then(|d| d.get("uri")).and_then(Value::as_str).map(str::to_owned);
        match (method, uri) {
            ("textDocument/didOpen", Some(uri)) => {
                let document = document.expect("a uri comes from a document");
                let text = document.get("text").and_then(Value::as_str).unwrap_or("").to_owned();
                let version = document.get("version").and_then(Value::as_i64).unwrap_or(0);
                self.documents.insert(uri.clone(), Document { text, version, findings: Vec::new() });
                self.publish(&uri)
            }
            ("textDocument/didChange", Some(uri)) => {
                let version = document.and_then(|d| d.get("version")).and_then(Value::as_i64).unwrap_or(0);
                // Full synchronisation: the last change holds the whole text.
                let changes =
                    params.and_then(|p| p.get("contentChanges")).and_then(Value::as_array).unwrap_or(&[]);
                let Some(text) = changes.last().and_then(|c| c.get("text")).and_then(Value::as_str) else {
                    return Vec::new();
                };
                if let Some(open) = self.documents.get_mut(&uri) {
                    text.clone_into(&mut open.text);
                    open.version = version;
                }
                self.publish(&uri)
            }
            ("textDocument/didSave", Some(uri)) => {
                if uri.ends_with(&format!("/{CONFIG_FILE}")) {
                    self.reload_config();
                    let open: Vec<String> = self.documents.keys().cloned().collect();
                    open.iter().flat_map(|uri| self.publish(uri)).collect()
                } else {
                    Vec::new()
                }
            }
            ("textDocument/didClose", Some(uri)) => {
                self.documents.remove(&uri);
                vec![diagnostics_message(&uri, None, &[], "")]
            }
            _ => Vec::new(),
        }
    }

    fn reload_config(&mut self) {
        // A configuration with problems is reported by `tx0 check`; the editor keeps working
        // with the defaults rather than showing nothing.
        self.config = load_config(&self.root, &self.checker).unwrap_or_default();
    }

    /// Checks an open document and returns the diagnostics to publish.
    fn publish(&mut self, uri: &str) -> Vec<Message> {
        let Some(path) = path_of(uri, &self.root) else { return Vec::new() };
        let Some(document) = self.documents.get_mut(uri) else { return Vec::new() };
        let Some(pack) = self.checker.packs().iter().find(|p| p.handles(&path)) else { return Vec::new() };
        let effective = resolve(self.checker.catalog(), &self.config, &path);
        let rules: Vec<(&dyn Rule, &Effective)> = effective
            .iter()
            .filter_map(|e| pack.rules.iter().find(|r| r.info().id == e.rule).map(|r| (r.as_ref(), e)))
            .collect();
        let facts = tx0_check::project_facts(&self.root, &path, &rules);
        let report =
            finish(analyze_in(pack, &rules, &path, &document.text, &facts), &path, self.context.today);
        let mut findings = report.findings;
        findings.extend(report.problems);
        tx0_diagnostics::sort_findings(&mut findings);
        document.findings = findings;
        vec![diagnostics_message(uri, Some(document.version), &document.findings, &document.text)]
    }

    fn code_actions(&self, params: Option<&Value>) -> Value {
        let uri =
            params.and_then(|p| p.get("textDocument")).and_then(|d| d.get("uri")).and_then(Value::as_str);
        let Some(document) = uri.and_then(|u| self.documents.get(u)) else { return Value::Array(Vec::new()) };
        let uri = uri.unwrap_or_default();
        let index = LineIndex::new(&document.text);
        let wanted = params.and_then(|p| p.get("range")).and_then(|r| read_range(r, &index, &document.text));
        let mut actions = Vec::new();
        for finding in &document.findings {
            let Some(fix) = &finding.fix else { continue };
            if wanted.is_some_and(|w| finding.span.end < w.start || finding.span.start > w.end) {
                continue;
            }
            let edits = fix
                .edits
                .iter()
                .map(|e| {
                    obj(vec![
                        ("range", range(&index, &document.text, e.span)),
                        ("newText", text(&e.replacement)),
                    ])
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
}

fn diagnostics_message(uri: &str, version: Option<i64>, findings: &[Finding], text_of_file: &str) -> Message {
    let index = LineIndex::new(text_of_file);
    let ids = tx0_diagnostics::finding_ids(findings);
    let diagnostics = findings
        .iter()
        .zip(&ids)
        .map(|(f, id)| {
            let severity = match f.severity {
                Severity::Error => 1,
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
        obj(vec![("line", num(p.line.into())), ("character", num(p.column_utf16.into()))])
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

/// The local path of a `file://` URI.
fn file_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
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
