use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PARAM_DECL, PARAM_LIST, RECEIVER, RESULT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope;

/// `func (c Config) MarshalJSON() string`: the standard library finds methods such as
/// `MarshalJSON`, `UnmarshalText` or `WriteTo` through interfaces, which match only the
/// exact signature. A method of the right name with another signature is silently not
/// used: `encoding/json` encodes the fields instead, and `io.Copy` takes the slow path.
///
/// Checked are methods with the names of well-known interfaces of `encoding`,
/// `encoding/json`, `encoding/gob` and `io`, in a file that imports the package their
/// signature names, if it names one. Parameters and results are compared by their types
/// as written, so `io.Reader` must be spelled that way.
pub(crate) struct MisdeclaredStandardMethod(RuleInfo);

impl MisdeclaredStandardMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "misdeclared-standard-method",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method has the name of a standard interface's method but another signature, so it is not used",
        ))
    }
}

impl Default for MisdeclaredStandardMethod {
    fn default() -> Self {
        Self::new()
    }
}

/// A method name with its parameter types, result types and the package they name.
type Signature = (&'static str, &'static [&'static str], &'static [&'static str], Option<&'static str>);

const METHODS: [Signature; 15] = [
    ("MarshalJSON", &[], &["[]byte", "error"], None),
    ("UnmarshalJSON", &["[]byte"], &["error"], None),
    ("MarshalText", &[], &["[]byte", "error"], None),
    ("UnmarshalText", &["[]byte"], &["error"], None),
    ("MarshalBinary", &[], &["[]byte", "error"], None),
    ("UnmarshalBinary", &["[]byte"], &["error"], None),
    ("GobEncode", &[], &["[]byte", "error"], None),
    ("GobDecode", &["[]byte"], &["error"], None),
    ("ReadByte", &[], &["byte", "error"], None),
    ("UnreadByte", &[], &["error"], None),
    ("WriteByte", &["byte"], &["error"], None),
    ("ReadRune", &[], &["rune", "int", "error"], None),
    ("UnreadRune", &[], &["error"], None),
    ("WriteTo", &["io.Writer"], &["int64", "error"], Some("io")),
    ("ReadFrom", &["io.Reader"], &["int64", "error"], Some("io")),
];

impl Rule for MisdeclaredStandardMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(FUNC_DECL) {
            if method.child(RECEIVER).is_none() {
                continue;
            }
            let Some(name) = method.child_token(IDENT) else { continue };
            let text = String::from_utf8_lossy(name.text());
            let Some((_, params, results, package)) = METHODS.iter().find(|(m, ..)| **m == *text) else {
                continue;
            };
            if package.is_some_and(|p| !scope::imports(cx.tree(), p.as_bytes())) {
                continue;
            }
            let Some(written_params) = method.child(PARAM_LIST).map(|l| types(cx, l)) else { continue };
            let written_results = method.child(RESULT).map(|r| result_types(cx, r)).unwrap_or_default();
            if written_params == *params && written_results == *results {
                continue;
            }
            let expected = signature(params, results);
            let span = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(span.start, span.end),
                crate::symbol(method),
                format!("`{text}` does not have the signature `{text}{expected}`, so the standard library does not call it"),
            )
            .emit();
        }
    }
}

/// The types of a parameter list, one per parameter, without spaces.
fn types(cx: &Context<'_>, list: SyntaxNode<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for decl in list.children().filter(|n| n.kind() == PARAM_DECL) {
        let Some(ty) = decl.children().last() else { continue };
        let written: String = cx.text_of(ty).chars().filter(|c| !c.is_whitespace()).collect();
        let variadic = decl.child_token(tx0_go::kind::ELLIPSIS).map_or("", |_| "...");
        let names = decl.child_tokens().filter(|t| t.kind() == IDENT).count().max(1);
        out.extend(std::iter::repeat_n(format!("{variadic}{written}"), names));
    }
    out
}

fn result_types(cx: &Context<'_>, result: SyntaxNode<'_>) -> Vec<String> {
    if result.children().any(|n| n.kind() == PARAM_DECL) {
        return types(cx, result);
    }
    result.children().map(|t| cx.text_of(t).chars().filter(|c| !c.is_whitespace()).collect()).collect()
}

fn signature(params: &[&str], results: &[&str]) -> String {
    let results = match results {
        [one] => format!(" {one}"),
        many => format!(" ({})", many.join(", ")),
    };
    format!("({}){results}", params.join(", "))
}
