//! Values that an HTTP handler takes from its request: query and form values, headers,
//! the path, and local variables built from them, for the rules that follow such values
//! into files, redirects, outgoing requests, commands, queries and the environment.
//!
//! Handlers of `net/http` read them from an `*http.Request` parameter. Handlers of gin,
//! echo and fiber read them through the context parameter of their framework, such as
//! `c.Query("id")` on a `*gin.Context`, `c.Param("id")` on an `echo.Context` or
//! `c.Params("id")` on a `*fiber.Ctx`; chi and gorilla/mux give the values of the path
//! to `net/http` handlers through `chi.URLParam(r, "id")` and `mux.Vars(r)`. Frameworks
//! are recognized by their import paths, with major versions, under the name the file
//! imports them as.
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
    web: Web,
}

/// The web frameworks besides `net/http` whose request values are known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Framework {
    Gin,
    Echo,
    Fiber,
    Chi,
    Mux,
}

/// The import paths of each framework, with the name its package declares.
/// A framework, the name its package declares, and its import paths.
type Known = (Framework, &'static [u8], &'static [&'static [u8]]);

const FRAMEWORKS: [Known; 5] = [
    (Framework::Gin, b"gin", &[b"github.com/gin-gonic/gin"]),
    (
        Framework::Echo,
        b"echo",
        &[b"github.com/labstack/echo", b"github.com/labstack/echo/v4", b"github.com/labstack/echo/v5"],
    ),
    (Framework::Fiber, b"fiber", &[b"github.com/gofiber/fiber/v2", b"github.com/gofiber/fiber/v3"]),
    (Framework::Chi, b"chi", &[b"github.com/go-chi/chi", b"github.com/go-chi/chi/v5"]),
    (Framework::Mux, b"mux", &[b"github.com/gorilla/mux"]),
];

/// The frameworks a file imports, with the names it imports them as.
#[derive(Default)]
pub(crate) struct Web {
    names: Vec<(Framework, Vec<u8>)>,
}

impl Web {
    /// The frameworks imported by a file.
    pub(crate) fn of(tree: &tx0_syntax::SyntaxTree) -> Self {
        let mut names = Vec::new();
        let specs = tree
            .root()
            .children()
            .filter(|n| n.kind() == tx0_go::kind::IMPORT_DECL)
            .flat_map(SyntaxNode::children)
            .filter(|n| n.kind() == tx0_go::kind::IMPORT_SPEC);
        for spec in specs {
            let Some(quoted) = spec.child_token(tx0_go::kind::STRING).map(tx0_syntax::SyntaxToken::text)
            else {
                continue;
            };
            let path = quoted.get(1..quoted.len().saturating_sub(1)).unwrap_or_default();
            let Some(&(framework, default, _)) =
                FRAMEWORKS.iter().find(|(_, _, paths)| paths.contains(&path))
            else {
                continue;
            };
            let name = spec.child_token(IDENT).map_or(default, |t| t.text());
            if name != b"_" && name != b"." {
                names.push((framework, name.to_vec()));
            }
        }
        Self { names }
    }

    /// Whether the file imports any of the frameworks.
    pub(crate) fn any(&self) -> bool {
        !self.names.is_empty()
    }

    /// The framework that the package name of a qualified name such as `gin.Context` or
    /// `chi.URLParam` refers to. A local declaration of the same name hides it.
    fn framework(&self, scopes: &Scopes<'_>, package: SyntaxNode<'_>) -> Option<Framework> {
        if package.kind() != NAME || matches!(scopes.resolve(package), Target::Decl(_)) {
            return None;
        }
        self.names.iter().find(|(_, name)| name.as_slice() == package.text()).map(|(f, _)| *f)
    }

    /// The framework whose handler context a name refers to: a parameter declared as
    /// `*gin.Context`, `echo.Context` or `*fiber.Ctx`.
    pub(crate) fn context(&self, scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> Option<Framework> {
        if !self.any() {
            return None;
        }
        let name = unparen(name);
        if name.kind() != NAME {
            return None;
        }
        let Target::Decl(Decl { kind: DeclKind::Param, ty: Some(ty), .. }) = scopes.resolve(name) else {
            return None;
        };
        let (pointer, type_name) =
            if ty.kind() == tx0_go::kind::POINTER_TYPE { (true, ty.first_child()?) } else { (false, ty) };
        if type_name.kind() != tx0_go::kind::TYPE_NAME {
            return None;
        }
        let mut idents = type_name.child_tokens().filter(|t| t.kind() == IDENT);
        let (package, member) = (idents.next()?, idents.next()?);
        if matches!(scopes.resolve_type_name(type_name), Target::Decl(_)) {
            return None;
        }
        let framework =
            self.names.iter().find(|(_, name)| name.as_slice() == package.text()).map(|(f, _)| *f)?;
        match (framework, member.text(), pointer) {
            (Framework::Gin, b"Context", true) => Some(Framework::Gin),
            (Framework::Echo, b"Context", false) => Some(Framework::Echo),
            (Framework::Fiber, b"Ctx", true) => Some(Framework::Fiber),
            _ => None,
        }
    }

    /// The framework and function of a call of a function of a framework package, as
    /// `chi.URLParam`.
    fn function<'t>(&self, scopes: &Scopes<'_>, call: SyntaxNode<'t>) -> Option<(Framework, &'t [u8])> {
        let callee = unparen(call.first_child()?);
        if callee.kind() != SELECTOR_EXPR {
            return None;
        }
        let framework = self.framework(scopes, unparen(callee.first_child()?))?;
        Some((framework, callee.child_token(IDENT)?.text()))
    }
}

impl RequestValues {
    /// The request values of the file a rule is checking, found once for all rules.
    /// Empty unless the file imports `net/http`.
    pub(crate) fn of(cx: &Context<'_>) -> std::rc::Rc<Self> {
        let scopes = Scopes::of(cx);
        let mut assignments: Vec<SyntaxNode<'_>> = Vec::new();
        let web = Web::of(cx.tree());
        if scope::imports(cx.tree(), b"net/http") || web.any() {
            for kind in [SHORT_VAR_DECL, ASSIGN_STMT, VAR_SPEC] {
                assignments.extend(cx.nodes_of(kind));
            }
            assignments.sort_by_key(|n| n.text_range().start);
        }
        cx.shared(|tree| {
            let mut found = Self { vars: Vec::new(), web };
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
            k if k == SELECTOR_EXPR => self.request_field(scopes, expr),
            k if k == INDEX_EXPR => {
                expr.first_child().is_some_and(|e| self.holds(scopes, e) || self.request_map(scopes, e))
            }
            k if k == CALL_EXPR => {
                if self.reads(scopes, expr) || self.request_map(scopes, expr) {
                    return true;
                }
                // Conversions between strings and bytes keep the content.
                if expr.first_child().is_some_and(|c| c.text() == b"[]byte" || c.text() == b"string") {
                    return arguments(expr).first().is_some_and(|a| self.holds(scopes, *a));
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
    if !scope::imports(cx.tree(), b"net/http") && !Web::of(cx.tree()).any() {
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

/// The arguments that hold request values in calls of the given methods of the handler
/// contexts of frameworks, as `(framework, method, arguments)`, with the method that was
/// called.
pub(crate) fn context_sinks<'a>(
    cx: &Context<'a>,
    methods: &[(Framework, &[u8], Arg)],
) -> Vec<(SyntaxNode<'a>, String)> {
    if !Web::of(cx.tree()).any() {
        return Vec::new();
    }
    let scopes = Scopes::of(cx);
    let values = RequestValues::of(cx);
    let mut out = Vec::new();
    for call in cx.nodes_of(CALL_EXPR) {
        let Some((receiver, method)) = method_call(call) else { continue };
        if !methods.iter().any(|(_, m, _)| *m == method) {
            continue;
        }
        let Some(framework) = values.context(&scopes, receiver) else { continue };
        let Some(&(_, _, arg)) = methods.iter().find(|(f, m, _)| *f == framework && *m == method) else {
            continue;
        };
        let args = arguments(call);
        let chosen: Vec<_> = match arg {
            Arg::At(at) => args.get(at).copied().into_iter().collect(),
            Arg::From(from) => args.into_iter().skip(from).collect(),
        };
        if let Some(found) = chosen.into_iter().find(|a| values.holds(&scopes, *a)) {
            out.push((
                found,
                format!("{}.{}", String::from_utf8_lossy(receiver.text()), String::from_utf8_lossy(method)),
            ));
        }
    }
    out
}

impl RequestValues {
    /// Whether an expression is the request of a handler: a parameter declared as
    /// `*http.Request`, `c.Request` of a gin context or `c.Request()` of an echo context.
    fn request(&self, scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
        let expr = unparen(expr);
        if expr.kind() == SELECTOR_EXPR {
            return expr.child_token(IDENT).is_some_and(|f| f.text() == b"Request")
                && expr.first_child().is_some_and(|c| self.web.context(scopes, c) == Some(Framework::Gin));
        }
        if let Some((context, b"Request")) = method_call(expr) {
            return arguments(expr).is_empty() && self.web.context(scopes, context) == Some(Framework::Echo);
        }
        request(scopes, expr)
    }

    /// `r.URL.Path`, `r.URL.RawQuery`, `r.RequestURI` or `r.Host` of a request `r`.
    fn request_field(&self, scopes: &Scopes<'_>, selector: SyntaxNode<'_>) -> bool {
        let Some(field) = selector.child_token(IDENT) else { return false };
        let Some(base) = selector.first_child().map(unparen) else { return false };
        match field.text() {
            b"RequestURI" | b"Host" => self.request(scopes, base),
            b"Path" | b"RawQuery" => {
                base.kind() == SELECTOR_EXPR
                    && base.child_token(IDENT).is_some_and(|f| f.text() == b"URL")
                    && base.first_child().is_some_and(|r| self.request(scopes, r))
            }
            _ => false,
        }
    }

    /// `r.Form`, `r.PostForm` or `r.URL.Query()`, which map names to lists of values,
    /// `mux.Vars(r)`, which maps names to the values in the path, and the maps of query
    /// and form values that gin and echo give.
    fn request_map(&self, scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
        let expr = unparen(expr);
        if expr.kind() == SELECTOR_EXPR {
            let form =
                expr.child_token(IDENT).is_some_and(|f| f.text() == b"Form" || f.text() == b"PostForm");
            return form && expr.first_child().is_some_and(|r| self.request(scopes, r));
        }
        if expr.kind() != CALL_EXPR {
            return false;
        }
        if let Some((Framework::Mux, b"Vars")) = self.web.function(scopes, expr) {
            return true;
        }
        let Some((receiver, method)) = method_call(expr) else { return false };
        match (self.web.context(scopes, receiver), method) {
            (Some(Framework::Gin), b"QueryMap" | b"PostFormMap")
            | (Some(Framework::Echo), b"QueryParams") => {
                return true;
            }
            (Some(_), _) => return false,
            (None, _) => {}
        }
        if method != b"Query" {
            return false;
        }
        let url = unparen(receiver);
        url.kind() == SELECTOR_EXPR
            && url.child_token(IDENT).is_some_and(|f| f.text() == b"URL")
            && url.first_child().is_some_and(|r| self.request(scopes, r))
    }

    /// A call that returns a value of a request: `r.FormValue`, `r.PostFormValue`,
    /// `r.PathValue`, `r.Referer()`, `Get` on `r.Header`, `r.Form`, `r.PostForm` or
    /// `r.URL.Query()`, `chi.URLParam`, and the methods of the handler contexts of gin,
    /// echo and fiber that return query, form, path or header values, cookies, the body
    /// or the URL.
    pub(crate) fn reads(&self, scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
        if call.kind() != CALL_EXPR {
            return false;
        }
        if let Some((Framework::Chi, b"URLParam" | b"URLParamFromCtx")) = self.web.function(scopes, call) {
            return true;
        }
        let Some((receiver, method)) = method_call(call) else { return false };
        if let Some(framework) = self.web.context(scopes, receiver) {
            return framework_reads(framework, method);
        }
        match method {
            b"FormValue" | b"PostFormValue" | b"PathValue" | b"Referer" => self.request(scopes, receiver),
            b"Get" => {
                let receiver = unparen(receiver);
                let header = receiver.kind() == SELECTOR_EXPR
                    && receiver.child_token(IDENT).is_some_and(|f| f.text() == b"Header")
                    && receiver.first_child().is_some_and(|r| self.request(scopes, r));
                header || self.request_map(scopes, receiver) || self.holds(scopes, receiver)
            }
            _ => false,
        }
    }

    /// The framework whose handler context an expression names, if it does.
    pub(crate) fn context(&self, scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<Framework> {
        self.web.context(scopes, expr)
    }

    /// Whether an expression is the body of a request: `r.Body` of a request, which for
    /// gin is `c.Request.Body`.
    pub(crate) fn body(&self, scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
        let expr = unparen(expr);
        expr.kind() == SELECTOR_EXPR
            && expr.child_token(IDENT).is_some_and(|f| f.text() == b"Body")
            && expr.first_child().is_some_and(|r| self.request(scopes, r))
    }
}

/// Whether a method of the handler context of a framework returns a value the client
/// chooses.
fn framework_reads(framework: Framework, method: &[u8]) -> bool {
    match framework {
        Framework::Gin => matches!(
            method,
            b"Query"
                | b"DefaultQuery"
                | b"Param"
                | b"PostForm"
                | b"DefaultPostForm"
                | b"GetHeader"
                | b"QueryArray"
                | b"PostFormArray"
        ),
        Framework::Echo => {
            matches!(method, b"QueryParam" | b"QueryString" | b"Param" | b"ParamValues" | b"FormValue")
        }
        Framework::Fiber => matches!(
            method,
            b"Query"
                | b"Params"
                | b"FormValue"
                | b"Get"
                | b"Cookies"
                | b"Body"
                | b"OriginalURL"
                | b"Hostname"
        ),
        Framework::Chi | Framework::Mux => false,
    }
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
