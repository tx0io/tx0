use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, EXPR_LIST, NAME, SELECTOR_EXPR, SHORT_VAR_DECL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{arguments, called, enclosing_function, method_call, unparen};

/// ```go
/// resp, _ := http.Get(url)
/// defer resp.Body.Close()
/// ```
/// When the request fails, `http.Get` returns a nil response with the error, and the
/// error is thrown away, so `resp.Body` panics with a nil pointer dereference instead of
/// the program reporting what went wrong. `http.NewRequest` does the same with a bad URL.
///
/// Reported is a declaration or assignment of the results of `Get`, `Post`, `Head`,
/// `PostForm`, `NewRequest` or `NewRequestWithContext` of `net/http`, or of a method of
/// `http.DefaultClient`, to a name and the blank identifier for the error, when a field or
/// method of that name is used afterwards in the function. A request built for a URL
/// written as a constant, which cannot be bad at run time, and test files, where a
/// failure shows up anyway, are left alone.
pub(crate) struct ResultUsedWithErrorDropped(RuleInfo);

impl ResultUsedWithErrorDropped {
    pub(crate) fn new() -> Self {
        Self(info(
            "result-used-with-error-dropped",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "the error of an HTTP call is dropped and its result used, which is nil when the call fails",
        ))
    }
}

impl Default for ResultUsedWithErrorDropped {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: &[&[u8]] = &[b"Get", b"Post", b"Head", b"PostForm", b"NewRequest", b"NewRequestWithContext"];
const CLIENT_METHODS: &[&[u8]] = &[b"Get", b"Post", b"Head", b"PostForm", b"Do"];

impl Rule for ResultUsedWithErrorDropped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SHORT_VAR_DECL, ASSIGN_STMT]).imports(&["net/http"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") {
            return;
        }
        let mut scopes = None;
        let mut stmts: Vec<SyntaxNode<'_>> =
            cx.nodes_of(SHORT_VAR_DECL).chain(cx.nodes_of(ASSIGN_STMT)).collect();
        stmts.sort_by_key(|n| n.id());
        for stmt in stmts {
            let lists: Vec<SyntaxNode<'_>> = stmt.children().filter(|c| c.kind() == EXPR_LIST).collect();
            let [names, values] = lists.as_slice() else { continue };
            let names: Vec<SyntaxNode<'_>> = names.children().collect();
            let [result, error] = names.as_slice() else { continue };
            if result.kind() != NAME || result.text() == b"_" || error.kind() != NAME || error.text() != b"_"
            {
                continue;
            }
            let mut values_iter = values.children();
            let (Some(call), None) = (values_iter.next().map(unparen), values_iter.next()) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let function = match called(scopes, call) {
                Some((b"net/http", f)) if FUNCTIONS.contains(&f) => {
                    // A request to a URL fixed in the source fails only for a bad method.
                    let url_at = match f {
                        b"NewRequest" => Some(1),
                        b"NewRequestWithContext" => Some(2),
                        _ => None,
                    };
                    let url = url_at.and_then(|at| arguments(call).get(at).copied());
                    if url.is_some_and(|u| scopes.constant_string(u).is_some()) {
                        continue;
                    }
                    format!("http.{}", String::from_utf8_lossy(f))
                }
                Some(_) => continue,
                None => {
                    let Some((receiver, method)) = method_call(call) else { continue };
                    if !CLIENT_METHODS.contains(&method)
                        || scopes.imported(unparen(receiver)) != Some((b"net/http", b"DefaultClient"))
                    {
                        continue;
                    }
                    format!("http.DefaultClient.{}", String::from_utf8_lossy(method))
                }
            };
            let Some(used) = used_later(scopes, stmt, *result) else { continue };
            let name = String::from_utf8_lossy(result.text()).into_owned();
            cx.report(
                *error,
                format!("the error of `{function}` is dropped, and `{name}` is nil when it fails"),
            )
            .label(used, "used here")
            .note("check the error before using the result")
            .emit();
        }
    }
}

/// The first selector on the variable that `name` declares or assigns, after `stmt`.
fn used_later<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>, name: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    let target = scopes.resolve(name);
    if !matches!(target, Target::Decl(_)) {
        return None;
    }
    let function = enclosing_function(stmt)?;
    let end = stmt.text_range().end;
    function.descendants().find(|n| {
        n.kind() == SELECTOR_EXPR
            && n.text_range().start >= end
            && n.first_child()
                .is_some_and(|b| b.kind() == NAME && b.text() == name.text() && scopes.resolve(b) == target)
    })
}
