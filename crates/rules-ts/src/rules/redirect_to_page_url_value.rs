use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, TextRange};
use tx0_ts::kind::{
    ARG_LIST, ARRAY_PATTERN, ASSIGN_EXPR, BINARY_EXPR, CALL_EXPR, CONDITIONAL_EXPR, DECLARATOR, IF_STMT,
    MEMBER_EXPR, NAME_REF, NEW_EXPR, TEMPLATE_EXPR,
};

use super::{calls, info};
use crate::scope::{Scopes, Target};
use crate::syntax::{FUNCTIONS, operation, unparen};

/// `location.href = new URLSearchParams(location.search).get("next")`: whoever writes the
/// link chooses where the page sends the browser. A link to the site that carries
/// `?next=https://evil.example` sends users to a look-alike page, and
/// `?next=javascript:...` runs script in the page (CWE-601, CWE-79).
///
/// Reported are assignments to `location` or `location.href` (also of `window`, `document`,
/// `self` and `top`) and calls of `location.assign` and `location.replace` whose target is,
/// as it is or behind a fallback with `||` or `??`, decoding or other calls of `String`, a
/// value read from the page's address: a `get` of `URLSearchParams` or `searchParams` made
/// from `location`, of `useSearchParams()`, `location.hash` or `location.search`, or a
/// member of `router.query` of `useRouter()`, `useRoute().query` or `this.$route.query`.
/// Locals are followed. A value that is passed to a function, compared or has a method
/// called on it anywhere in the function counts as checked, and so does a redirect inside
/// an `if` whose condition calls or compares anything.
pub(crate) struct RedirectToPageUrlValue(RuleInfo);

impl RedirectToPageUrlValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "redirect-to-page-url-value",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-601"],
            "the page navigates to an address read from its own URL without a check",
        ))
    }
}

impl Default for RedirectToPageUrlValue {
    fn default() -> Self {
        Self::new()
    }
}

const GLOBALS: &[&[u8]] = &[b"window", b"document", b"self", b"top", b"globalThis"];

/// Whether a path is `location`, possibly of a global object, followed by `rest`.
fn location_path(path: &[&[u8]], rest: &[&[u8]]) -> bool {
    let Some(head) = path.len().checked_sub(rest.len()) else { return false };
    if &path[head..] != rest {
        return false;
    }
    match &path[..head] {
        [b"location"] => true,
        [g, b"location"] => GLOBALS.contains(g),
        _ => false,
    }
}

/// Whether an expression mentions the page's `location`.
fn mentions_location(expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr).chain(expr.descendants()).any(|n| {
        n.kind() == NAME_REF && n.text() == b"location"
            || n.kind() == MEMBER_EXPR && n.last_token().is_some_and(|t| t.text() == b"location")
    })
}

/// An expression without parentheses, `as`, `satisfies` and `!` around it.
fn bare(mut expr: SyntaxNode<'_>) -> SyntaxNode<'_> {
    loop {
        expr = unparen(expr);
        let kind = expr.kind();
        if kind == tx0_ts::kind::AS_EXPR
            || kind == tx0_ts::kind::SATISFIES_EXPR
            || kind == tx0_ts::kind::NON_NULL_EXPR
        {
            match expr.first_child() {
                Some(inner) => expr = inner,
                None => return expr,
            }
        } else {
            return expr;
        }
    }
}

/// Whether a call's callee is a plain name or member named `name`.
fn calls_named(expr: SyntaxNode<'_>, name: &[u8]) -> bool {
    let expr = unparen(expr);
    (expr.kind() == CALL_EXPR || expr.kind() == NEW_EXPR) && calls::name(expr) == Some(name)
}

struct Search<'s, 'a> {
    scopes: &'s Scopes<'a>,
    /// The names followed to the source, whose other uses may check the value.
    names: Vec<SyntaxNode<'a>>,
}

impl<'a> Search<'_, 'a> {
    /// Whether `recv` holds search parameters of the page's address.
    fn search_params(&mut self, recv: SyntaxNode<'a>, depth: u8) -> bool {
        let recv = bare(recv);
        if depth == 0 {
            return false;
        }
        if calls_named(recv, b"URLSearchParams") {
            return calls::args(recv).first().is_some_and(|a| mentions_location(*a));
        }
        if calls_named(recv, b"useSearchParams") {
            return true;
        }
        if recv.kind() == MEMBER_EXPR && recv.last_token().is_some_and(|t| t.text() == b"searchParams") {
            let Some(object) = recv.first_child().map(unparen) else { return false };
            if calls_named(object, b"URL") {
                return calls::args(object).first().is_some_and(|a| mentions_location(*a));
            }
            if object.kind() == NAME_REF {
                return calls::single_value(self.scopes, object).is_some_and(|v| {
                    calls_named(v, b"URL")
                        && calls::args(unparen(v)).first().is_some_and(|a| mentions_location(*a))
                });
            }
            return false;
        }
        if recv.kind() == NAME_REF {
            if let Some(value) = calls::single_value(self.scopes, recv) {
                return self.search_params(value, depth - 1);
            }
            // `const [searchParams] = useSearchParams()`.
            let Target::Variable(var) = self.scopes.resolve(recv) else { return false };
            let mut bindings = self.scopes.bindings(var);
            let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
            return binding.node.kind() == DECLARATOR
                && binding.node.first_child().is_some_and(|p| p.kind() == ARRAY_PATTERN)
                && binding.node.children().last().is_some_and(|init| calls_named(init, b"useSearchParams"));
        }
        false
    }

    /// Whether `query` is the query of a router: `router.query` of `useRouter()`,
    /// `useRoute().query` or `this.$route.query`.
    fn router_query(&self, query: SyntaxNode<'a>) -> bool {
        let query = bare(query);
        if query.kind() != MEMBER_EXPR || query.last_token().is_none_or(|t| t.text() != b"query") {
            return false;
        }
        let Some(router) = query.first_child().map(bare) else { return false };
        if calls::path(router).is_some_and(|p| p == [&b"this"[..], b"$route"]) {
            return true;
        }
        let router = if router.kind() == NAME_REF {
            match calls::single_value(self.scopes, router) {
                Some(v) => unparen(v),
                None => return false,
            }
        } else {
            router
        };
        calls_named(router, b"useRouter") || calls_named(router, b"useRoute")
    }

    /// Whether an expression is a value read from the page's address.
    fn reads_url(&mut self, expr: SyntaxNode<'a>, depth: u8) -> bool {
        let expr = bare(expr);
        if depth == 0 {
            return false;
        }
        let depth = depth - 1;
        match expr.kind() {
            k if k == NAME_REF => {
                let Some(value) = calls::single_value(self.scopes, expr) else { return false };
                self.names.push(expr);
                self.reads_url(value, depth)
            }
            k if k == MEMBER_EXPR => {
                if let Some(path) = calls::path(expr)
                    && (location_path(&path, &[b"hash"]) || location_path(&path, &[b"search"]))
                {
                    return true;
                }
                expr.first_child().is_some_and(|q| self.router_query(q))
            }
            k if k == CALL_EXPR => {
                let Some(name) = calls::name(expr) else { return false };
                let args = calls::args(expr);
                match name {
                    b"decodeURIComponent" | b"decodeURI" | b"String" => {
                        calls::receiver(expr).is_none()
                            && args.first().is_some_and(|a| self.reads_url(*a, depth))
                    }
                    b"get" => {
                        args.len() == 1 && calls::receiver(expr).is_some_and(|r| self.search_params(r, 4))
                    }
                    b"slice" | b"substring" | b"substr" | b"trim" => {
                        calls::receiver(expr).is_some_and(|r| self.reads_url(r, depth))
                    }
                    _ => false,
                }
            }
            k if k == BINARY_EXPR => operation(expr).is_some_and(|o| match o.operator {
                "||" | "??" => self.reads_url(o.left, depth) || self.reads_url(o.right, depth),
                "+" => self.reads_url(o.left, depth),
                _ => false,
            }),
            k if k == CONDITIONAL_EXPR => {
                let parts: Vec<_> = expr.children().collect();
                parts.len() == 3 && (self.reads_url(parts[1], depth) || self.reads_url(parts[2], depth))
            }
            k if k == TEMPLATE_EXPR => {
                // Only a template that starts with the value chooses the scheme and host.
                expr.text().starts_with(b"`${")
                    && expr.first_child().is_some_and(|e| self.reads_url(e, depth))
            }
            _ => false,
        }
    }

    /// Whether a name followed to the source is checked somewhere outside `sink`: passed to
    /// a function, compared, or used as the receiver of a method.
    fn checked(&self, sink: TextRange) -> bool {
        self.names.iter().any(|name| {
            let Target::Variable(var) = self.scopes.resolve(*name) else { return true };
            self.scopes.references(var).any(|r| {
                let range = r.token.text_range();
                if range.start >= sink.start && range.end <= sink.end {
                    return false;
                }
                let mut node = r.token.parent();
                while let Some(p) = node.parent().filter(|p| p.kind() == tx0_ts::kind::PAREN_EXPR) {
                    node = p;
                }
                let Some(parent) = node.parent() else { return false };
                match parent.kind() {
                    k if k == ARG_LIST => true,
                    k if k == MEMBER_EXPR => parent.first_child() == Some(node),
                    k if k == BINARY_EXPR => operation(parent).is_some_and(|o| {
                        matches!(
                            o.operator,
                            "===" | "!==" | "==" | "!=" | "<" | ">" | "<=" | ">=" | "in" | "instanceof"
                        )
                    }),
                    _ => false,
                }
            })
        })
    }
}

/// Whether a node runs inside an `if` of its function whose condition calls or compares.
fn under_check(node: SyntaxNode<'_>) -> bool {
    for ancestor in node.ancestors() {
        if FUNCTIONS.contains(&ancestor.kind()) {
            return false;
        }
        if ancestor.kind() == IF_STMT
            && let Some(condition) = ancestor.first_child()
            && !node.ancestors().any(|a| a == condition)
            && std::iter::once(condition).chain(condition.descendants()).any(|n| {
                n.kind() == CALL_EXPR
                    || n.kind() == BINARY_EXPR
                        && operation(n).is_some_and(|o| {
                            matches!(o.operator, "===" | "!==" | "==" | "!=" | "<" | ">" | "<=" | ">=")
                        })
            })
        {
            return true;
        }
    }
    false
}

impl Rule for RedirectToPageUrlValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR, CALL_EXPR]).text(&["location"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("location") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut targets = Vec::new();
        for assignment in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assignment).filter(|o| o.operator == "=") else { continue };
            let Some(path) = calls::path(op.left) else { continue };
            if location_path(&path, &[]) || location_path(&path, &[b"href"]) {
                targets.push(op.right);
            }
        }
        for call in calls::named(cx, &["assign", "replace"]) {
            let Some(path) = calls::callee(call).and_then(calls::path) else { continue };
            if location_path(&path, &[b"assign"]) || location_path(&path, &[b"replace"]) {
                targets.extend(calls::args(call).first().copied());
            }
        }
        let mut found = Vec::new();
        for target in targets {
            let mut search = Search { scopes: &scopes, names: Vec::new() };
            if search.reads_url(target, 8) && !search.checked(target.text_range()) && !under_check(target) {
                found.push(target);
            }
        }
        for target in found {
            cx.report(target, "this navigation goes to an address taken from the page's URL, which any link can set")
                .note("allow only paths of this site, as a value that starts with one `/`, or look the target up in a list")
                .emit();
        }
    }
}
