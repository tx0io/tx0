//! `tx0 mcp`: a tool server for coding agents, speaking the Model Context Protocol over
//! standard input and output.
//!
//! It offers three tools on the tree it was started for: `check` reports findings with
//! their fixes, `rules` lists the rules and whether they run on a path, and `explain` says
//! why a rule runs or not. Every call works on the current state of the files, and unchanged
//! files come from the cache, so an agent can call `check` after every edit.

use std::fmt::Write as _;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use tx0_config::{ParamValue, Reason, resolve_rule};
use tx0_json::Value;
use tx0_rpc::{Error as RpcError, LineReader, Message, codes, write_line_framed};

use crate::check::{check_tree, checker, load_config};
use crate::{Context, Error};

const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// Serves requests until the input ends.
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
    let root = std::fs::canonicalize(root).map_err(|e| Error::Io(root.to_owned(), e))?;
    let io = |e| Error::Io(PathBuf::from("<mcp>"), e);
    let mut reader = LineReader::new(input);
    while let Some(line) = reader.read().map_err(io)? {
        let reply = match Message::parse(&line) {
            Err(error) => Some(Message::Response { id: None, result: Err(error) }),
            Ok(Message::Request { id, method, params }) => {
                let result = handle(&root, context, &method, params.as_ref());
                Some(Message::Response { id: Some(id), result })
            }
            // Notifications such as `notifications/initialized` need no answer.
            Ok(Message::Notification { .. } | Message::Response { .. }) => None,
        };
        if let Some(reply) = reply {
            write_line_framed(&mut &mut *output, &reply.to_json()).map_err(io)?;
        }
    }
    Ok(())
}

fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Object(members.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn text(s: &str) -> Value {
    Value::String(s.to_owned())
}

fn handle(root: &Path, context: &Context, method: &str, params: Option<&Value>) -> Result<Value, RpcError> {
    match method {
        "initialize" => {
            let asked = params.and_then(|p| p.get("protocolVersion")).and_then(Value::as_str);
            let version = asked.filter(|v| PROTOCOL_VERSIONS.contains(v)).unwrap_or(PROTOCOL_VERSIONS[0]);
            Ok(obj(vec![
                ("protocolVersion", text(version)),
                ("capabilities", obj(vec![("tools", obj(vec![("listChanged", Value::Bool(false))]))])),
                (
                    "serverInfo",
                    obj(vec![("name", text("tx0")), ("version", text(env!("CARGO_PKG_VERSION")))]),
                ),
                (
                    "instructions",
                    text(
                        "Call `check` after changing files to see new findings and their fixes. Findings that existed before your change are not yours to fix unless asked.",
                    ),
                ),
            ]))
        }
        "ping" => Ok(obj(Vec::new())),
        "tools/list" => Ok(obj(vec![("tools", tools())])),
        "tools/call" => {
            let params = params.ok_or_else(|| RpcError::new(codes::INVALID_PARAMS, "missing params"))?;
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let arguments = params.get("arguments").cloned().unwrap_or(Value::Object(Vec::new()));
            let outcome = match name {
                "check" => call_check(root, context, &arguments),
                "rules" => call_rules(root, &arguments),
                "explain" => call_explain(root, &arguments),
                _ => return Err(RpcError::new(codes::INVALID_PARAMS, format!("unknown tool `{name}`"))),
            };
            // Failures of a tool are results the agent should see, not protocol errors.
            let (body, is_error) = match outcome {
                Ok(body) => (body, false),
                Err(message) => (message, true),
            };
            Ok(obj(vec![
                ("content", Value::Array(vec![obj(vec![("type", text("text")), ("text", text(&body))])])),
                ("isError", Value::Bool(is_error)),
            ]))
        }
        _ => Err(RpcError::new(codes::METHOD_NOT_FOUND, format!("unknown method `{method}`"))),
    }
}

fn schema(properties: Vec<(&str, &str)>, required: &[&str]) -> Value {
    let properties = properties.into_iter().map(|(name, description)| {
        (name, obj(vec![("type", text("string")), ("description", text(description))]))
    });
    obj(vec![
        ("type", text("object")),
        ("properties", obj(properties.collect())),
        ("required", Value::Array(required.iter().map(|r| text(r)).collect())),
    ])
}

fn tools() -> Value {
    let tool = |name: &str, description: &str, input: Value| {
        obj(vec![("name", text(name)), ("description", text(description)), ("inputSchema", input)])
    };
    Value::Array(vec![
        tool(
            "check",
            "Check the files and report findings, one JSON object per line, with fixes where a fix is known. Pass `path` to limit the report to a file or directory.",
            schema(vec![("path", "a file or directory relative to the root")], &[]),
        ),
        tool(
            "rules",
            "List the rules with their tier and level, and whether each runs on `path`.",
            schema(vec![("path", "a file relative to the root")], &[]),
        ),
        tool(
            "explain",
            "Say why a rule runs on a file or not, naming the lines of tx0.toml that decided it.",
            schema(
                vec![
                    ("rule", "a rule id such as tx0/go:self-assignment"),
                    ("path", "a file relative to the root"),
                ],
                &["rule", "path"],
            ),
        ),
    ])
}

fn argument<'a>(arguments: &'a Value, name: &str) -> Option<&'a str> {
    arguments.get(name).and_then(Value::as_str)
}

fn describe(error: &Error) -> String {
    error.to_string().trim_end().to_owned()
}

fn call_check(root: &Path, context: &Context, arguments: &Value) -> Result<String, String> {
    let checked = check_tree(root, &checker(), context).map_err(|e| describe(&e))?;
    let scope = argument(arguments, "path").map(|p| p.trim_end_matches('/'));
    let within =
        |path: &str| scope.is_none_or(|s| s.is_empty() || path == s || path.starts_with(&format!("{s}/")));
    let findings: Vec<_> = checked.all.iter().filter(|f| within(&f.path)).cloned().collect();
    let mut body = tx0_diagnostics::json_lines(&findings, &checked.sources());
    let _ = writeln!(
        body,
        "{} findings; {} files checked, {} from the cache",
        findings.len(),
        checked.report.checked,
        checked.report.cached
    );
    Ok(body)
}

fn call_rules(root: &Path, arguments: &Value) -> Result<String, String> {
    let checker = checker();
    let config = load_config(root, &checker).map_err(|e| describe(&e))?;
    let path = argument(arguments, "path");
    let mut lines = Vec::new();
    for rule in checker.catalog().rules() {
        let runs =
            path.and_then(|p| resolve_rule(checker.catalog(), &config, p, &rule.id)).map(|e| e.enabled());
        let mut line = obj(vec![
            ("id", text(&rule.id)),
            ("tier", text(rule.tier.as_str())),
            ("level", text(rule.level.as_str())),
            ("summary", text(&rule.summary)),
        ]);
        if let (Some(runs), Value::Object(members)) = (runs, &mut line) {
            members.push(("runs".into(), Value::Bool(runs)));
        }
        lines.push(line.to_json());
    }
    Ok(lines.join("\n") + "\n")
}

fn call_explain(root: &Path, arguments: &Value) -> Result<String, String> {
    let (Some(rule), Some(path)) = (argument(arguments, "rule"), argument(arguments, "path")) else {
        return Err("`rule` and `path` are required".into());
    };
    let checker = checker();
    let config = load_config(root, &checker).map_err(|e| describe(&e))?;
    let effective = resolve_rule(checker.catalog(), &config, path, rule)
        .ok_or_else(|| format!("no rule `{rule}` is installed"))?;
    let mut out = format!("{rule} on {path}: {}\n", effective.level.as_str());
    for reason in &effective.because {
        let line = match reason {
            Reason::Tier { rule_tier, configured, at } => {
                let place = at
                    .map_or_else(|| "by default".to_owned(), |at| format!("at line {} of tx0.toml", at.line));
                format!("the rule is in tier `{rule_tier}`, the project uses `{configured}` ({place})")
            }
            Reason::Preset { name, at } => format!("preset `{name}` includes it (line {})", at.line),
            Reason::Rule { pattern, at } => format!("`{pattern}` in [rules] (line {})", at.line),
            Reason::Override { pattern, at, override_at } => {
                format!("`{pattern}` in the override at line {} (line {})", override_at.line, at.line)
            }
            Reason::Excluded { glob } => format!("the file matches `{glob}` in exclude"),
        };
        let _ = writeln!(out, "  {line}");
    }
    for (name, value) in &effective.params {
        let value = match value {
            ParamValue::Integer(n) => n.to_string(),
            ParamValue::Bool(b) => b.to_string(),
            ParamValue::String(s) => format!("{s:?}"),
            ParamValue::List(items) => format!("{items:?}"),
        };
        let _ = writeln!(out, "  parameter {name} = {value}");
    }
    Ok(out)
}
