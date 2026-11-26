//! Analyses as JSON, for the cache.
//!
//! The encoding is private to the cache: its domain is part of every cache key, so a change
//! here starts a new namespace instead of misreading old entries.

use tx0_diagnostics::suppress::{Date, Directive, Problem, Reach};
use tx0_diagnostics::{Applicability, Edit, Finding, Fix, Label, Severity, Span};
use tx0_fingerprint::Fingerprint;
use tx0_json::{Number, Value};
use tx0_rule::Analysis;

pub(crate) const DOMAIN: &str = "tx0 check analysis v1";

fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Object(members.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn num(n: impl Into<u64>) -> Value {
    Value::Number(Number::from(n.into()))
}

fn text(s: &str) -> Value {
    Value::String(s.to_owned())
}

fn span(s: Span) -> Value {
    Value::Array(vec![num(s.start), num(s.end)])
}

fn list<T>(items: &[T], f: impl Fn(&T) -> Value) -> Value {
    Value::Array(items.iter().map(f).collect())
}

pub(crate) fn analysis(a: &Analysis) -> String {
    obj(vec![
        ("findings", list(&a.findings, finding)),
        ("lines", list(&a.lines, |l| num(*l))),
        ("directives", list(&a.directives, directive)),
        ("problems", list(&a.problems, problem)),
        ("syntax_errors", num(a.syntax_errors as u64)),
    ])
    .to_json()
}

fn finding(f: &Finding) -> Value {
    obj(vec![
        ("rule", text(&f.rule)),
        ("severity", text(f.severity.as_str())),
        ("path", text(&f.path)),
        ("span", span(f.span)),
        ("message", text(&f.message)),
        ("labels", list(&f.labels, |l| obj(vec![("span", span(l.span)), ("message", text(&l.message))]))),
        ("notes", list(&f.notes, |n| text(n))),
        (
            "fix",
            f.fix.as_ref().map_or(Value::Null, |fix| {
                obj(vec![
                    ("description", text(&fix.description)),
                    ("applicability", text(fix.applicability.as_str())),
                    (
                        "edits",
                        list(&fix.edits, |e| {
                            obj(vec![("span", span(e.span)), ("replacement", text(&e.replacement))])
                        }),
                    ),
                ])
            }),
        ),
        ("identity", text(&f.identity.to_hex())),
    ])
}

fn directive(d: &Directive) -> Value {
    obj(vec![
        ("rules", list(&d.rules, |r| text(r))),
        ("reason", d.reason.as_deref().map_or(Value::Null, text)),
        ("until", d.until.map_or(Value::Null, |u| text(&u.to_string()))),
        (
            "reach",
            match d.reach {
                Reach::File => Value::Null,
                Reach::Line(line) => num(line),
            },
        ),
        ("span", span(d.span)),
    ])
}

fn problem(p: &Problem) -> Value {
    match p {
        Problem::Malformed { span: s, message } => {
            obj(vec![("kind", text("malformed")), ("span", span(*s)), ("message", text(message))])
        }
        Problem::MissingReason { span: s } => obj(vec![("kind", text("missing-reason")), ("span", span(*s))]),
        Problem::Expired { span: s, until } => {
            obj(vec![("kind", text("expired")), ("span", span(*s)), ("until", text(&until.to_string()))])
        }
        Problem::Unused { span: s } => obj(vec![("kind", text("unused")), ("span", span(*s))]),
    }
}

/// Reads what [`analysis`] wrote. Anything else gives `None`, and the file is analysed again.
pub(crate) fn decode(json: &str) -> Option<Analysis> {
    let v = tx0_json::parse(json).ok()?;
    Some(Analysis {
        findings: items(v.get("findings")?, read_finding)?,
        lines: items(v.get("lines")?, |l| u32::try_from(l.as_u64()?).ok())?,
        directives: items(v.get("directives")?, read_directive)?,
        problems: items(v.get("problems")?, read_problem)?,
        syntax_errors: usize::try_from(v.get("syntax_errors")?.as_u64()?).ok()?,
    })
}

fn items<T>(v: &Value, f: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    v.as_array()?.iter().map(f).collect()
}

fn read_span(v: &Value) -> Option<Span> {
    let [start, end] = v.as_array()? else { return None };
    let (start, end) = (u32::try_from(start.as_u64()?).ok()?, u32::try_from(end.as_u64()?).ok()?);
    (start <= end).then(|| Span::new(start, end))
}

fn string(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_owned)
}

fn read_finding(v: &Value) -> Option<Finding> {
    let severity = match v.get("severity")?.as_str()? {
        "error" => Severity::Error,
        "warning" => Severity::Warning,
        "note" => Severity::Note,
        _ => return None,
    };
    let fix = match v.get("fix")? {
        Value::Null => None,
        fix => Some(Fix {
            description: string(fix, "description")?,
            applicability: match fix.get("applicability")?.as_str()? {
                "safe" => Applicability::Safe,
                "unsafe" => Applicability::Unsafe,
                "suggestion" => Applicability::Suggestion,
                _ => return None,
            },
            edits: items(fix.get("edits")?, |e| {
                Some(Edit { span: read_span(e.get("span")?)?, replacement: string(e, "replacement")? })
            })?,
        }),
    };
    Some(Finding {
        rule: string(v, "rule")?,
        severity,
        path: string(v, "path")?,
        span: read_span(v.get("span")?)?,
        message: string(v, "message")?,
        labels: items(v.get("labels")?, |l| {
            Some(Label { span: read_span(l.get("span")?)?, message: string(l, "message")? })
        })?,
        notes: items(v.get("notes")?, |n| n.as_str().map(str::to_owned))?,
        fix,
        identity: Fingerprint::from_hex(v.get("identity")?.as_str()?)?,
    })
}

fn read_directive(v: &Value) -> Option<Directive> {
    Some(Directive {
        rules: items(v.get("rules")?, |r| r.as_str().map(str::to_owned))?,
        reason: match v.get("reason")? {
            Value::Null => None,
            reason => Some(reason.as_str()?.to_owned()),
        },
        until: match v.get("until")? {
            Value::Null => None,
            until => Some(Date::parse(until.as_str()?)?),
        },
        reach: match v.get("reach")? {
            Value::Null => Reach::File,
            line => Reach::Line(u32::try_from(line.as_u64()?).ok()?),
        },
        span: read_span(v.get("span")?)?,
    })
}

fn read_problem(v: &Value) -> Option<Problem> {
    let span = read_span(v.get("span")?)?;
    Some(match v.get("kind")?.as_str()? {
        "malformed" => Problem::Malformed { span, message: string(v, "message")? },
        "missing-reason" => Problem::MissingReason { span },
        "expired" => Problem::Expired { span, until: Date::parse(v.get("until")?.as_str()?)? },
        "unused" => Problem::Unused { span },
        _ => return None,
    })
}
