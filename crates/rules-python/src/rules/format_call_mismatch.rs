use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{Args, callee_last};
use crate::syntax::{string_value, unparen};

/// `"{} and {}".format(a)`, `"{name}".format(nmae=x)`: `str.format` raises when its
/// literal template and the arguments written next to it do not fit together:
/// `IndexError` for a field without a value, `KeyError` for a missing name, and
/// `ValueError` for a lone brace or a template that mixes `{}` with `{0}`.
///
/// Calls that unpack `*args` or `**kwargs` are only checked for what does not depend on
/// them. Extra arguments are allowed, as `str.format` ignores them.
pub(crate) struct FormatCallMismatch(RuleInfo);

impl FormatCallMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-call-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a literal `str.format` template and its arguments do not fit together",
        ))
    }
}

impl Default for FormatCallMismatch {
    fn default() -> Self {
        Self::new()
    }
}

/// A replacement field: automatic (`{}`), by position (`{0}`) or by name (`{name}`).
#[derive(Debug, PartialEq, Eq)]
enum Field {
    Auto,
    Index(usize),
    Name(String),
}

/// The fields of a template, or why `str.format` refuses it.
fn fields(template: &str) -> Result<Vec<Field>, String> {
    let chars: Vec<char> = template.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '{' if chars.get(at + 1) == Some(&'{') => at += 2,
            '}' if chars.get(at + 1) == Some(&'}') => at += 2,
            '}' => return Err("a single `}` stands in the template".to_owned()),
            '{' => {
                at = field(&chars, at + 1, &mut found, 0)?;
            }
            _ => at += 1,
        }
    }
    Ok(found)
}

/// Reads a field after its `{`, with fields nested in its format spec, and returns the
/// position after its `}`.
fn field(chars: &[char], mut at: usize, found: &mut Vec<Field>, depth: usize) -> Result<usize, String> {
    if depth > 1 {
        return Err("format specs nest too deeply".to_owned());
    }
    let start = at;
    while at < chars.len() && !matches!(chars[at], '}' | '!' | ':' | '{') {
        // An index in brackets may hold anything but `]`.
        if chars[at] == '[' {
            while at < chars.len() && chars[at] != ']' {
                at += 1;
            }
        }
        at += 1;
    }
    let name: String = chars[start..at.min(chars.len())].iter().collect();
    let first = name.split(['.', '[']).next().unwrap_or("");
    found.push(if first.is_empty() {
        Field::Auto
    } else if let Ok(index) = first.parse() {
        Field::Index(index)
    } else {
        Field::Name(first.to_owned())
    });
    if chars.get(at) == Some(&'!') {
        at += 2;
    }
    if chars.get(at) == Some(&':') {
        at += 1;
        while at < chars.len() && chars[at] != '}' {
            if chars[at] == '{' {
                at = field(chars, at + 1, found, depth + 1)?;
            } else {
                at += 1;
            }
        }
    }
    if chars.get(at) != Some(&'}') {
        return Err("a `{` is never closed".to_owned());
    }
    Ok(at + 1)
}

impl Rule for FormatCallMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_last(call) != Some(b"format") {
                continue;
            }
            let Some(template) = call
                .first_child()
                .filter(|c| c.kind() == ATTRIBUTE_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .map(unparen)
                .filter(|t| t.kind() == STRING_LIT)
            else {
                continue;
            };
            let Some(value) = string_value(template).filter(|v| !v.bytes) else { continue };
            let Ok(text) = String::from_utf8(value.value) else { continue };
            let Some(args) = Args::of(call) else { continue };
            let message = match fields(&text) {
                Err(why) => Some(format!("`str.format` refuses this template: {why}")),
                Ok(fields) => problem(&fields, &args),
            };
            if let Some(message) = message {
                cx.report(call, message).emit();
            }
        }
    }
}

fn problem(fields: &[Field], args: &Args<'_>) -> Option<String> {
    let auto = fields.iter().filter(|f| **f == Field::Auto).count();
    let manual = fields.iter().any(|f| matches!(f, Field::Index(_)));
    if auto > 0 && manual {
        return Some("the template mixes `{}` with numbered fields, which `str.format` refuses".to_owned());
    }
    let unpacked = args.unpacked;
    let given = args.positional.len();
    if !unpacked {
        if auto > given {
            return Some(format!(
                "the template has {auto} `{{}}` fields, but {given} positional values are given"
            ));
        }
        if let Some(index) = fields.iter().find_map(|f| match f {
            Field::Index(i) if *i >= given => Some(*i),
            _ => None,
        }) {
            return Some(format!(
                "the field `{{{index}}}` has no value; {given} positional values are given"
            ));
        }
        if let Some(name) = fields.iter().find_map(|f| match f {
            Field::Name(n) if args.keyword(n).is_none() => Some(n),
            _ => None,
        }) {
            return Some(format!("the field `{{{name}}}` has no keyword argument of that name"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Field, fields};

    #[test]
    fn templates() {
        assert_eq!(fields("{} {}").map(|f| f.len()), Ok(2));
        assert_eq!(
            fields("{{}} {0.attr} {x[key]!r:>{width}}"),
            Ok(vec![Field::Index(0), Field::Name("x".to_owned()), Field::Name("width".to_owned()),])
        );
        assert!(fields("{").is_err());
        assert!(fields("}").is_err());
        assert!(fields("{:{a:{b}}}").is_err());
    }
}
