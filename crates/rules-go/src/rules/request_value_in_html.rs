use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::request::{Framework, RequestValues, Web};
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, enclosing_function, method_call, unparen};

/// `fmt.Fprintf(w, "<p>Hello %s</p>", r.FormValue("name"))`: a value from the request is
/// written into an HTML response without escaping, so markup or script in it runs in the
/// page of whoever follows a crafted link. `html/template` escapes values as it inserts
/// them; `html.EscapeString` does for a single value.
///
/// Reported is a request value, as described for the request values of the pack, that is
/// written to a parameter declared as `http.ResponseWriter` by `fmt.Fprintf` with a
/// constant format that contains `<`, or by `fmt.Fprint`, `fmt.Fprintln`,
/// `io.WriteString` or the `Write` method of the writer with a constant part that
/// contains `<`; and a request value given as the HTML of `c.HTML` or `c.HTMLBlob` of
/// echo or `c.Data` of gin with an HTML content type. Functions that set a
/// `Content-Type` header to a constant without `html` are left alone.
pub(crate) struct RequestValueInHtml(RuleInfo);

impl RequestValueInHtml {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-value-in-html",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "a value taken from an HTTP request is written into an HTML response without escaping",
        ))
    }
}

impl Default for RequestValueInHtml {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestValueInHtml {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let web = Web::of(tree).any();
        if !scope::imports(tree, b"net/http") && !web {
            return;
        }
        let scopes = Scopes::of(cx);
        let values = RequestValues::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(value) = written(&values, &scopes, call) else { continue };
            if enclosing_function(call).is_some_and(|f| plain_content_type(&scopes, f)) {
                continue;
            }
            cx.report(value, "a value from the request is written into the page without escaping")
                .note("render it with `html/template`, or escape it with `html.EscapeString`")
                .emit();
        }
    }
}

/// The argument of a call that writes a request value into an HTML response.
fn written<'a>(values: &RequestValues, scopes: &Scopes<'_>, call: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let args = arguments(call);
    let request = |a: &&SyntaxNode<'a>| values.holds(scopes, **a);
    match called(scopes, call) {
        Some((b"fmt", b"Fprintf")) => {
            let [w, format, rest @ ..] = &args[..] else { return None };
            if !response_writer(scopes, *w)
                || !scopes.constant_string(*format).is_some_and(|f| f.contains(&b'<'))
            {
                return None;
            }
            return rest.iter().find(request).copied();
        }
        Some((b"fmt", b"Fprint" | b"Fprintln") | (b"io", b"WriteString")) => {
            let [w, rest @ ..] = &args[..] else { return None };
            if !response_writer(scopes, *w) || !rest.iter().any(|a| markup(scopes, *a)) {
                return None;
            }
            return rest.iter().find(request).copied();
        }
        Some(_) => return None,
        None => {}
    }
    let (receiver, method) = method_call(call)?;
    match (method, values.context(scopes, receiver)) {
        (b"Write" | b"WriteString", None) if response_writer(scopes, receiver) => {
            let [text] = &args[..] else { return None };
            (markup(scopes, *text) && values.holds(scopes, *text)).then_some(*text)
        }
        (b"HTML" | b"HTMLBlob", Some(Framework::Echo)) => args.get(1).filter(request).copied(),
        (b"Data", Some(Framework::Gin)) => {
            let kind = scopes.constant_string(*args.get(1)?)?;
            if !kind.windows(4).any(|w| w == b"html") {
                return None;
            }
            args.get(2).filter(request).copied()
        }
        _ => None,
    }
}

/// Whether an expression has a constant part with `<`: a constant string, a concatenation
/// with one, or a conversion of such to bytes.
fn markup(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if scopes.constant_string(expr).is_some_and(|s| s.contains(&b'<')) {
        return true;
    }
    if expr.kind() == CALL_EXPR && expr.first_child().is_some_and(|c| c.text() == b"[]byte") {
        return arguments(expr).first().is_some_and(|a| markup(scopes, *a));
    }
    expr.kind() == tx0_go::kind::BINARY_EXPR && expr.children().any(|c| markup(scopes, c))
}

/// Whether a name refers to a parameter declared as `http.ResponseWriter`.
fn response_writer(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let name = unparen(name);
    if name.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Param, ty: Some(ty), .. }) = scopes.resolve(name) else {
        return false;
    };
    scopes.imported(ty) == Some((b"net/http", b"ResponseWriter"))
}

/// Whether a function sets the `Content-Type` header to a constant that is not HTML.
fn plain_content_type(scopes: &Scopes<'_>, function: SyntaxNode<'_>) -> bool {
    function.descendants().filter(|n| n.kind() == CALL_EXPR).any(|call| {
        let Some((_, b"Set" | b"Add" | b"Header")) = method_call(call) else { return false };
        let args = arguments(call);
        let [name, value] = &args[..] else { return false };
        let name = scopes.constant_string(*name).unwrap_or_default();
        let value = scopes.constant_string(*value);
        name.eq_ignore_ascii_case(b"content-type")
            && value.is_some_and(|v| !v.to_ascii_lowercase().windows(4).any(|w| w == b"html"))
    })
}
