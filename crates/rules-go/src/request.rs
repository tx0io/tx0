//! Values that an HTTP handler takes from its request: query and form values, headers,
//! the path, and local variables built from them, for the rules that follow such values
//! into files, redirects, outgoing requests, commands and the environment.
//!
//! The search stays within one function and follows the text in order. A variable holds a
//! request value when it is assigned an expression that reads one: directly, through
//! `+`, `fmt.Sprintf`, `path.Join`, `filepath.Join`, or a function of `strings` that
//! keeps its argument's content. A variable counts as checked, and no longer as a request
//! value, when it appears in the condition of an `if`, `for` or `switch` other than a
//! comparison with the empty string, or is passed to a function whose name suggests a
//! check, such as `validate`, `isAllowed` or `sanitize`.

use tx0_go::kind::{
    ASSIGN_STMT, BANG_EQ, BINARY_EXPR, CALL_EXPR, CASE_CLAUSE, EQ_EQ, EXPR_LIST, FOR_STMT, IDENT, IF_STMT,
    INDEX_EXPR, NAME, PLUS, SELECTOR_EXPR, SHORT_VAR_DECL, SWITCH_STMT, VAR_SPEC,
};
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, TokenId};

use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{If, arguments, called, method_call, operator, unparen};

/// The local variables of a file that hold request values, by the token that declares them.
pub(crate) struct RequestValues {
    vars: Vec<TokenId>,
}

impl RequestValues {
    /// The request values of the file a rule is checking, found once for all rules.
    /// Empty unless the file imports `net/http`.
    pub(crate) fn of(cx: &Context<'_>) -> std::rc::Rc<Self> {
        let scopes = Scopes::of(cx);
        let mut assignments: Vec<SyntaxNode<'_>> = Vec::new();
        if scope::imports(cx.tree(), b"net/http") {
            for kind in [SHORT_VAR_DECL, ASSIGN_STMT, VAR_SPEC] {
                assignments.extend(cx.nodes_of(kind));
            }
            assignments.sort_by_key(|n| n.text_range().start);
        }
        cx.shared(|tree| {
            let mut found = Self { vars: Vec::new() };
            let root = tree.root();
            for stmt in assignments {
                let lists: Vec<_> = stmt.children().filter(|n| n.kind() == EXPR_LIST).collect();
                let (targets, values): (Vec<SyntaxNode<'_>>, Vec<SyntaxNode<'_>>) =
                    match (stmt.kind(), lists.as_slice()) {
                        (k, [values]) if k == VAR_SPEC => {
                            let names = stmt
                                .child_tokens()
                                .filter(|t| t.kind() == IDENT)
                                .map(tx0_syntax::SyntaxToken::id)
                                .collect::<Vec<_>>();
                            let values: Vec<_> = values.children().collect();
                            if names.len() == values.len() {
                                for (name, value) in names.into_iter().zip(values) {
                                    if found.holds(&scopes, value) {
                                        found.vars.push(name);
                                    }
                                }
                            }
                            continue;
                        }
                        (_, [targets, values]) => (targets.children().collect(), values.children().collect()),
                        _ => continue,
                    };
                if targets.len() != values.len() {
                    continue;
                }
                for (target, value) in targets.iter().zip(&values) {
                    if target.kind() != NAME || !found.holds(&scopes, *value) {
                        continue;
                    }
                    if let Target::Decl(Decl { kind: DeclKind::Var, name, package_level: false, .. }) =
                        scopes.resolve(*target)
                    {
                        found.vars.push(name.id());
                    }
                }
            }
            found.vars.sort();
            found.vars.dedup();
            found.vars.retain(|&var| !checked(&scopes, root, var));
            found
        })
    }

    /// Whether an expression holds a value taken from a request.
    pub(crate) fn holds(&self, scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
        let expr = unparen(expr);
        match expr.kind() {
            k if k == NAME => {
                matches!(scopes.resolve(expr), Target::Decl(d) if self.vars.binary_search(&d.name.id()).is_ok())
            }
            k if k == BINARY_EXPR => {
                operator(expr) == Some(PLUS) && expr.children().any(|e| self.holds(scopes, e))
            }
            k if k == SELECTOR_EXPR => request_field(scopes, expr),
            k if k == INDEX_EXPR => {
                expr.first_child().is_some_and(|e| self.holds(scopes, e) || request_map(scopes, e))
            }
            k if k == CALL_EXPR => {
                if request_call(scopes, expr) {
                    return true;
                }
                let keeps = match called(scopes, expr) {
                    Some((b"fmt", b"Sprintf" | b"Sprint") | (b"path" | b"path/filepath", b"Join")) => true,
                    Some((b"strings", function)) => matches!(
                        function,
                        b"TrimSpace"
                            | b"ToLower"
                            | b"ToUpper"
                            | b"Trim"
                            | b"TrimPrefix"
                            | b"TrimSuffix"
                            | b"ReplaceAll"
                            | b"Replace"
                    ),
                    _ => false,
                };
                keeps && arguments(expr).into_iter().any(|a| self.holds(scopes, a))
            }
            _ => false,
        }
    }
}

/// Which arguments of a function a request value must not reach.
#[derive(Clone, Copy)]
pub(crate) enum Arg {
    At(usize),
    From(usize),
}

/// The arguments that hold request values in calls of the given functions of imported
/// packages, as `(package, function, arguments)`, with the function that was called.
pub(crate) fn sinks<'a>(
    cx: &Context<'a>,
    functions: &[(&[u8], &[u8], Arg)],
) -> Vec<(SyntaxNode<'a>, String)> {
    if !scope::imports(cx.tree(), b"net/http") {
        return Vec::new();
    }
    let scopes = Scopes::of(cx);
    let values = RequestValues::of(cx);
    let mut out = Vec::new();
    for call in cx.nodes_of(CALL_EXPR) {
        let Some((package, function)) = called(&scopes, call) else { continue };
        let Some(&(_, _, arg)) = functions.iter().find(|(p, f, _)| *p == package && *f == function) else {
            continue;
        };
        let args = arguments(call);
        let chosen: Vec<_> = match arg {
            Arg::At(at) => args.get(at).copied().into_iter().collect(),
            Arg::From(from) => args.into_iter().skip(from).collect(),
        };
        if let Some(found) = chosen.into_iter().find(|a| values.holds(&scopes, *a)) {
            let short = package.rsplit(|&b| b == b'/').next().unwrap_or(package);
            out.push((
                found,
                format!("{}.{}", String::from_utf8_lossy(short), String::from_utf8_lossy(function)),
            ));
        }
    }
    out
}

/// Whether a name refers to a parameter declared as `*http.Request`.
fn request(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let name = unparen(name);
    if name.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Param, ty: Some(ty), .. }) = scopes.resolve(name) else {
        return false;
    };
    let Some(pointee) = ty.first_child() else { return false };
    ty.kind() == tx0_go::kind::POINTER_TYPE && scopes.imported(pointee) == Some((b"net/http", b"Request"))
}

/// `r.URL.Path`, `r.URL.RawQuery`, `r.RequestURI` or `r.Host` of a request `r`.
fn request_field(scopes: &Scopes<'_>, selector: SyntaxNode<'_>) -> bool {
    let Some(field) = selector.child_token(IDENT) else { return false };
    let Some(base) = selector.first_child().map(unparen) else { return false };
    match field.text() {
        b"RequestURI" | b"Host" => request(scopes, base),
        b"Path" | b"RawQuery" => {
            base.kind() == SELECTOR_EXPR
                && base.child_token(IDENT).is_some_and(|f| f.text() == b"URL")
                && base.first_child().is_some_and(|r| request(scopes, r))
        }
        _ => false,
    }
}

/// `r.Form`, `r.PostForm` or `r.URL.Query()`, which map names to lists of values.
fn request_map(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == SELECTOR_EXPR {
        let form = expr.child_token(IDENT).is_some_and(|f| f.text() == b"Form" || f.text() == b"PostForm");
        return form && expr.first_child().is_some_and(|r| request(scopes, r));
    }
    let Some((url, b"Query")) = method_call(expr) else { return false };
    let url = unparen(url);
    url.kind() == SELECTOR_EXPR
        && url.child_token(IDENT).is_some_and(|f| f.text() == b"URL")
        && url.first_child().is_some_and(|r| request(scopes, r))
}

/// A call that returns a value of a request: `r.FormValue`, `r.PostFormValue`,
/// `r.PathValue`, `r.Referer()`, or `Get` on `r.Header`, `r.Form`, `r.PostForm` or
/// `r.URL.Query()`.
pub(crate) fn request_call(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
    let Some((receiver, method)) = method_call(call) else { return false };
    match method {
        b"FormValue" | b"PostFormValue" | b"PathValue" | b"Referer" => request(scopes, receiver),
        b"Get" => {
            let receiver = unparen(receiver);
            let header = receiver.kind() == SELECTOR_EXPR
                && receiver.child_token(IDENT).is_some_and(|f| f.text() == b"Header")
                && receiver.first_child().is_some_and(|r| request(scopes, r));
            header || request_map(scopes, receiver)
        }
        _ => false,
    }
}

/// Whether the variable declared by `var` is checked somewhere in the file: it appears in
/// a condition other than a comparison with `""`, or is passed to a function whose name
/// suggests a check.
fn checked(scopes: &Scopes<'_>, root: SyntaxNode<'_>, var: TokenId) -> bool {
    let refers = |n: SyntaxNode<'_>| {
        n.kind() == NAME && matches!(scopes.resolve(n), Target::Decl(d) if d.name.id() == var)
    };
    root.descendants().filter(|n| refers(*n)).any(|use_| {
        for ancestor in use_.ancestors() {
            let kind = ancestor.kind();
            if kind == CALL_EXPR {
                let callee =
                    ancestor.first_child().map(|c| c.text().to_ascii_lowercase()).unwrap_or_default();
                let word = |w: &[u8]| callee.windows(w.len()).any(|x| x == w);
                if [
                    &b"valid"[..],
                    b"sanit",
                    b"allow",
                    b"check",
                    b"safe",
                    b"clean",
                    b"permit",
                    b"trusted",
                    b"whitelist",
                    b"verify",
                ]
                .iter()
                .any(|w| word(w))
                {
                    return true;
                }
            }
            if kind == IF_STMT {
                let Some(parts) = If::of(ancestor) else { return false };
                let in_condition = crate::syntax::inside(use_, parts.condition);
                return in_condition && !empty_test(use_);
            }
            if kind == CASE_CLAUSE {
                let colon = ancestor.child_token(tx0_go::kind::COLON).map_or(0, |c| c.text_range().start);
                return use_.text_range().start < colon;
            }
            if kind == SWITCH_STMT {
                return true;
            }
            if kind == FOR_STMT {
                return !ancestor
                    .children()
                    .any(|c| c.kind() == tx0_go::kind::BLOCK && crate::syntax::inside(use_, c));
            }
            if [tx0_go::kind::BLOCK, tx0_go::kind::FUNC_LIT].contains(&kind) {
                return false;
            }
        }
        false
    })
}

/// Whether a use is a comparison with the empty string, which checks nothing.
fn empty_test(use_: SyntaxNode<'_>) -> bool {
    let Some(parent) = use_.parent().filter(|p| p.kind() == BINARY_EXPR) else { return false };
    matches!(operator(parent), Some(op) if op == EQ_EQ || op == BANG_EQ)
        && parent.children().any(|c| c.text() == b"\"\"")
}
