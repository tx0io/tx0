use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BINARY_EXPR, CALL_EXPR, INDEX_EXPR, NAME, PLUS};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::request::{Framework, RequestValues, Web};
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, method_call, operator, unparen};

/// `http.Redirect(w, r, r.FormValue("next"), http.StatusFound)`: a target taken from the
/// request lets anyone build a link to this site that sends its visitors on to a site of
/// their choosing, which makes phishing pages look trustworthy. Targets are checked to be
/// local paths, or chosen from a fixed list.
///
/// The target of `http.Redirect` must start with a value the client chooses freely: a
/// query or form value, a header, the path value or the referrer of an `*http.Request`
/// parameter, directly, at the start of a concatenation, or through a local variable
/// declared with such a value that the function does not check in a condition, as
/// described for the request values of the pack. A target that starts with a constant,
/// such as `"/search?" + r.URL.RawQuery`, stays on the site and is left alone. The
/// `Redirect` methods of the handler contexts of gin, echo and fiber are checked the same
/// way, with the values those frameworks give.
pub(crate) struct OpenRedirect(RuleInfo);

impl OpenRedirect {
    pub(crate) fn new() -> Self {
        Self(info(
            "open-redirect",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-601"],
            "a handler redirects to a location taken from the request without a check",
        ))
    }
}

impl Default for OpenRedirect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OpenRedirect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") && !Web::of(cx.tree()).any() {
            return;
        }
        let scopes = Scopes::of(cx);
        let values = RequestValues::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let at = if called(&scopes, call) == Some((b"net/http", b"Redirect")) {
                2
            } else {
                match method_call(call) {
                    Some((context, b"Redirect")) => match values.context(&scopes, context) {
                        Some(Framework::Gin | Framework::Echo) => 1,
                        Some(Framework::Fiber) => 0,
                        _ => continue,
                    },
                    _ => continue,
                }
            };
            let Some(target) = arguments(call).get(at).copied() else { continue };
            if !values.holds(&scopes, target) || !leads(&values, &scopes, target) {
                continue;
            }
            cx.report(target, "the redirect goes to a location taken from the request")
                .note("check that it is a local path, or pick it from a fixed list")
                .emit();
        }
    }
}

/// Whether an expression starts with a value the client chooses: a request value read by
/// a call, the first operand of a concatenation that does, or a local variable declared
/// with such a value.
fn leads(values: &RequestValues, scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == CALL_EXPR => values.reads(scopes, expr),
        k if k == INDEX_EXPR => values.holds(scopes, expr),
        k if k == BINARY_EXPR && operator(expr) == Some(PLUS) => {
            expr.first_child().is_some_and(|l| leads(values, scopes, l))
        }
        k if k == NAME => match scopes.resolve(expr) {
            Target::Decl(Decl { kind: DeclKind::Var, value: Some(value), package_level: false, .. }) => {
                unparen(value).kind() != NAME && leads(values, scopes, value)
            }
            _ => false,
        },
        _ => false,
    }
}
