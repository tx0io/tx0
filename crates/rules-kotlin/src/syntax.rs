//! Reading the syntax tree: calls, strings, statements, modifiers, imports and the code
//! around a node, as the rules need them.

use std::collections::BTreeMap;
use std::rc::Rc;

use tx0_kotlin::kind::*;
use tx0_rule::Context;
use tx0_syntax::{SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree};

/// The text of a node.
pub(crate) fn text(node: SyntaxNode<'_>) -> &str {
    std::str::from_utf8(node.text()).unwrap_or("")
}

/// The text of a node on one line, with runs of whitespace and line breaks collapsed, and
/// shortened when it is long.
pub(crate) fn one_line(node: SyntaxNode<'_>) -> String {
    // Only the start of a long node is read, so that the cost does not grow with its size.
    const READ: usize = 1024;
    let bytes = node.text();
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(READ)]);
    let mut out = String::new();
    for word in start.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        if out.len() > 120 {
            break;
        }
    }
    if out.chars().count() > 60 || bytes.len() > READ {
        let cut: String = out.chars().take(57).collect();
        return format!("{cut}...");
    }
    out
}

/// The expression inside any parentheses.
pub(crate) fn unparen(mut node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    while node.kind() == PAREN_EXPR {
        match node.first_child() {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// The nodes under `root` in preorder, without `root` itself; the children of a node are left
/// out when `enter` is false for it. Walks with a stack of its own, so deep trees are fine.
pub(crate) fn descendants_within<'a>(
    root: SyntaxNode<'a>,
    enter: impl Fn(SyntaxNode<'a>) -> bool,
) -> impl Iterator<Item = SyntaxNode<'a>> {
    let mut stack: Vec<SyntaxNode<'a>> = root.first_child().into_iter().collect();
    std::iter::from_fn(move || {
        let node = stack.pop()?;
        if let Some(next) = node.next_sibling() {
            stack.push(next);
        }
        if enter(node)
            && let Some(child) = node.first_child()
        {
            stack.push(child);
        }
        Some(node)
    })
}

/// Whether the tree has an ERROR node inside `node`, so that what it means is uncertain.
pub(crate) fn recovered(node: SyntaxNode<'_>) -> bool {
    node.descendants().any(|n| n.kind() == SyntaxKind::ERROR)
}

/// The declared name of a declaration, as text.
pub(crate) fn name_of(decl: SyntaxNode<'_>) -> Option<&str> {
    decl.child(NAME).map(text)
}

/// Whether a declaration has a modifier keyword of the given kind.
pub(crate) fn has_modifier(decl: SyntaxNode<'_>, kind: SyntaxKind) -> bool {
    decl.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == kind))
}

/// The names of the annotations of a declaration, without their package: `Volatile` for
/// `@Volatile` and `@kotlin.jvm.Volatile`.
pub(crate) fn annotations(decl: SyntaxNode<'_>) -> Vec<&str> {
    let Some(modifiers) = decl.child(MODIFIERS) else { return Vec::new() };
    let mut out = Vec::new();
    for annotation in modifiers.children().filter(|c| c.kind() == ANNOTATION) {
        for ty in annotation.descendants().filter(|n| n.kind() == USER_TYPE) {
            if ty.parent().is_some_and(|p| p.kind() == ANNOTATION || p.kind() == ANNOTATION_ENTRY) {
                let name = text(ty);
                let name = name.split('<').next().unwrap_or(name);
                out.push(name.rsplit('.').next().unwrap_or(name).trim());
            }
        }
    }
    out
}

/// Whether a declaration is local: declared in a block, a lambda or a script statement,
/// rather than at the top level or in a class body.
pub(crate) fn is_local(decl: SyntaxNode<'_>) -> bool {
    decl.parent().is_some_and(|p| matches!(p.kind(), BLOCK | LAMBDA_EXPR | WHEN_SUBJECT))
}

/// A call: `f(a)`, `a.f(b) { ... }`, `a?.f<T>()`.
#[derive(Clone, Copy)]
pub(crate) struct Call<'a> {
    pub(crate) node: SyntaxNode<'a>,
    pub(crate) callee: SyntaxNode<'a>,
}

impl<'a> Call<'a> {
    pub(crate) fn of(node: SyntaxNode<'a>) -> Option<Self> {
        if node.kind() != CALL_EXPR {
            return None;
        }
        Some(Self { node, callee: node.first_child()? })
    }

    /// The name called: the simple name, or the member after `.` or `?.`.
    pub(crate) fn name(self) -> Option<&'a str> {
        match self.callee.kind() {
            NAME_REF => Some(text(self.callee)),
            DOT_EXPR | SAFE_EXPR => self.callee.last_token().map(token_text),
            _ => None,
        }
    }

    /// The receiver before `.` or `?.`, if any.
    pub(crate) fn receiver(self) -> Option<SyntaxNode<'a>> {
        match self.callee.kind() {
            DOT_EXPR | SAFE_EXPR => self.callee.first_child(),
            _ => None,
        }
    }

    /// The arguments in parentheses, without names and spreads.
    pub(crate) fn args(self) -> Vec<SyntaxNode<'a>> {
        let Some(list) = self.node.child(ARG_LIST) else { return Vec::new() };
        list.children().filter(|c| c.kind() == ARG).filter_map(|arg| arg.children().last()).collect()
    }

    /// The argument named `name`, or else the one at `position` if it has no name.
    pub(crate) fn arg(self, position: usize, name: &str) -> Option<SyntaxNode<'a>> {
        let list = self.node.child(ARG_LIST)?;
        let all: Vec<SyntaxNode<'a>> = list.children().filter(|c| c.kind() == ARG).collect();
        if let Some(named) = all.iter().find(|a| arg_name(**a) == Some(name)) {
            return named.children().last();
        }
        let arg = all.get(position)?;
        if arg_name(*arg).is_some() {
            return None;
        }
        arg.children().last()
    }

    /// The number of arguments in parentheses.
    pub(crate) fn arg_count(self) -> usize {
        self.node.child(ARG_LIST).map_or(0, |list| list.children().filter(|c| c.kind() == ARG).count())
    }

    /// The lambdas passed after the parentheses, or as the last argument in them.
    pub(crate) fn lambdas(self) -> Vec<SyntaxNode<'a>> {
        let mut out: Vec<SyntaxNode<'a>> = self.node.children().skip(1).filter_map(lambda_in).collect();
        if out.is_empty()
            && let Some(last) = self.args().last()
            && let Some(lambda) = lambda_in(unparen(*last))
        {
            out.push(lambda);
        }
        out
    }

    /// Whether the call is used as a statement: its value is dropped.
    pub(crate) fn is_statement(self) -> bool {
        is_discarded(self.node)
    }
}

/// The name of a named argument.
fn arg_name(arg: SyntaxNode<'_>) -> Option<&str> {
    let first = arg.first_token()?;
    let next = first.next_token()?;
    (next.kind() == EQ && arg.first_child().is_some_and(|c| c.text_range().start > first.text_range().start))
        .then(|| token_text(first))
}

/// The lambda in a node: the node itself, or the lambda under a label or annotations.
fn lambda_in(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    match node.kind() {
        LAMBDA_EXPR => Some(node),
        LABELED_EXPR | ANNOTATED_EXPR => node.children().last().and_then(lambda_in),
        _ => None,
    }
}

pub(crate) fn token_text(token: SyntaxToken<'_>) -> &str {
    std::str::from_utf8(token.text()).unwrap_or("")
}

/// Whether an expression names `name`: a simple name, or a qualified name ending in it,
/// such as `GlobalScope` and `kotlinx.coroutines.GlobalScope`; `name` may be qualified too.
pub(crate) fn names(expr: SyntaxNode<'_>, name: &str) -> bool {
    if !matches!(expr.kind(), NAME_REF | DOT_EXPR) {
        return false;
    }
    // Only the last tokens are compared, so that a long chain costs no more than a short one.
    let parts = name.split('.').count();
    let Ok(wanted) = u32::try_from(2 * parts - 1) else { return false };
    let ids = expr.token_ids();
    let count = ids.end - ids.start;
    let start = if count == wanted {
        ids.start
    } else if count > wanted && expr.kind() == DOT_EXPR {
        let dot = expr.tree().token(tx0_syntax::TokenId(ids.end - wanted - 1));
        if dot.kind() != DOT {
            return false;
        }
        ids.end - wanted
    } else {
        return false;
    };
    let mut expected = name.split('.');
    (start..ids.end).enumerate().all(|(i, id)| {
        let token = expr.tree().token(tx0_syntax::TokenId(id));
        if i % 2 == 1 {
            return token.kind() == DOT;
        }
        expected.next().is_some_and(|part| token.text() == part.as_bytes())
    })
}

/// The text of a string literal without templates, with escapes left as written, and
/// without its quotes.
pub(crate) fn string_value(node: SyntaxNode<'_>) -> Option<&str> {
    if node.kind() != STRING_TEMPLATE {
        return None;
    }
    let token = node.first_token()?;
    if token.kind() != STRING_LITERAL || node.last_token()?.id() != token.id() {
        return None;
    }
    let text = token_text(token);
    if let Some(raw) = text.strip_prefix("\"\"\"") {
        return raw.strip_suffix("\"\"\"");
    }
    text.strip_prefix('"')?.strip_suffix('"')
}

/// Whether a string has templates, or is built with `+` from a string and something else.
pub(crate) fn built_from_parts(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    match node.kind() {
        STRING_TEMPLATE => {
            node.children().any(|c| matches!(c.kind(), SHORT_TEMPLATE | LONG_TEMPLATE) && !constant_part(c))
        }
        BINARY_EXPR => {
            operator(node).is_some_and(|op| op.kind() == PLUS)
                && has_string(node)
                && node.children().any(|c| {
                    let c = unparen(c);
                    match c.kind() {
                        STRING_TEMPLATE | BINARY_EXPR => built_from_parts(c),
                        _ => !constant_name(c),
                    }
                })
        }
        _ => false,
    }
}

/// Whether a concatenation has a string literal among its operands.
fn has_string(node: SyntaxNode<'_>) -> bool {
    node.children().any(|c| {
        let c = unparen(c);
        c.kind() == STRING_TEMPLATE || c.kind() == BINARY_EXPR && has_string(c)
    })
}

/// Whether a template holds a constant: a name in upper case, such as `$TABLE_NAME`.
fn constant_part(template: SyntaxNode<'_>) -> bool {
    template.children().last().is_some_and(constant_name)
}

/// A name written in upper case, by convention a constant: `TABLE`, `Columns.ID`.
fn constant_name(node: SyntaxNode<'_>) -> bool {
    let last = match node.kind() {
        NAME_REF => text(node),
        DOT_EXPR => node.last_token().map_or("", token_text),
        _ => return false,
    };
    last.chars().any(|c| c.is_ascii_uppercase())
        && last.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// The operator token of a binary expression, a cast, a type check or an assignment: the
/// first token after the first child.
pub(crate) fn operator(node: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    let left = node.first_child()?;
    let end = left.text_range().end;
    node.child_tokens().find(|t| t.text_range().start >= end)
}

/// The left and right operands of a binary expression.
pub(crate) fn operands(node: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    let mut children = node.children();
    let left = children.next()?;
    let right = children.next()?;
    Some((left, right))
}

/// The statements of a block, a lambda or a file: its child nodes.
pub(crate) fn statements(container: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    match container.kind() {
        BLOCK | SOURCE_FILE => container.children().filter(|c| c.kind() != SyntaxKind::ERROR).collect(),
        LAMBDA_EXPR => {
            container.children().filter(|c| !matches!(c.kind(), LAMBDA_PARAMS | SyntaxKind::ERROR)).collect()
        }
        _ => Vec::new(),
    }
}

/// Whether the value of an expression is dropped: it is a statement of a block or a file,
/// and not the last statement of a lambda or of a block whose value is used, such as the
/// branch of an `if` used as a value.
pub(crate) fn is_discarded(expr: SyntaxNode<'_>) -> bool {
    let mut node = expr;
    loop {
        let Some(parent) = node.parent() else { return false };
        match parent.kind() {
            SOURCE_FILE => return true,
            BLOCK => {
                if !is_last_statement(parent, node) {
                    return true;
                }
                let Some(owner) = parent.parent() else { return true };
                node = match owner.kind() {
                    FUN_DECL
                    | ANON_FUN
                    | PROPERTY_ACCESSOR
                    | SECONDARY_CONSTRUCTOR
                    | INIT_BLOCK
                    | FOR_STMT
                    | WHILE_STMT
                    | DO_WHILE_STMT
                    | FINALLY_CLAUSE => return true,
                    IF_EXPR | TRY_EXPR | ANNOTATED_EXPR | LABELED_EXPR => owner,
                    WHEN_ENTRY | CATCH_CLAUSE => match owner.parent() {
                        Some(up) => up,
                        None => return false,
                    },
                    _ => return false,
                };
            }
            LAMBDA_EXPR => return !is_last_statement(parent, node),
            IF_EXPR => {
                if if_condition(parent).is_some_and(|c| c.id() == node.id()) {
                    return false;
                }
                node = parent;
            }
            WHEN_ENTRY => match parent.parent() {
                Some(up) => node = up,
                None => return false,
            },
            FOR_STMT | WHILE_STMT => {
                let close = parent.child_token(R_PAREN).map(|t| t.text_range().end);
                return close.is_some_and(|c| node.text_range().start >= c);
            }
            DO_WHILE_STMT => {
                let keyword = parent.child_token(WHILE_KW).map(|t| t.text_range().start);
                return keyword.is_some_and(|w| node.text_range().end <= w);
            }
            LABELED_EXPR | ANNOTATED_EXPR => node = parent,
            _ => return false,
        }
    }
}

fn is_last_statement(container: SyntaxNode<'_>, node: SyntaxNode<'_>) -> bool {
    statements(container).last().is_some_and(|s| s.id() == node.id())
}

/// The condition of an `if`: the expression between its parentheses.
pub(crate) fn if_condition(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let close = node.child_token(R_PAREN)?.text_range().start;
    node.children().find(|c| c.text_range().end <= close)
}

/// The branches of an `if`: the body after the condition, and the body after `else`.
pub(crate) fn if_branches(node: SyntaxNode<'_>) -> (Option<SyntaxNode<'_>>, Option<SyntaxNode<'_>>) {
    let Some(close) = node.child_token(R_PAREN).map(|t| t.text_range().end) else { return (None, None) };
    let else_at = node.child_token(ELSE_KW).map(|t| t.text_range().start);
    let mut then = None;
    let mut otherwise = None;
    for child in node.children() {
        let start = child.text_range().start;
        if start < close {
            continue;
        }
        match else_at {
            Some(at) if start > at => otherwise = Some(child),
            _ => then = then.or(Some(child)),
        }
    }
    (then, otherwise)
}

/// The class, interface or object whose body holds a node, if any.
pub(crate) fn enclosing_class(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| matches!(a.kind(), CLASS_DECL | OBJECT_DECL | OBJECT_LITERAL))
}

/// The value parameters of a function, constructor or lambda.
pub(crate) fn params(decl: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let list = match decl.kind() {
        LAMBDA_EXPR => decl.child(LAMBDA_PARAMS),
        CLASS_DECL => decl.child(PRIMARY_CONSTRUCTOR).and_then(|c| c.child(PARAM_LIST)),
        _ => decl.child(PARAM_LIST),
    };
    list.map(|l| l.children().filter(|c| c.kind() == PARAM).collect()).unwrap_or_default()
}

/// The declared type of a declaration or parameter: the type after its `:`.
pub(crate) fn declared_type(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let colon = decl.child_token(COLON)?.text_range().end;
    decl.children().find(|c| c.text_range().start >= colon && is_type(c.kind()))
}

/// The return type of a function: the type after its parameters.
pub(crate) fn return_type(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let params = decl.child(PARAM_LIST)?.text_range().end;
    let colon = decl.child_token(COLON).filter(|c| c.text_range().start >= params)?;
    decl.children().find(|c| c.text_range().start >= colon.text_range().end && is_type(c.kind()))
}

pub(crate) fn is_type(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        USER_TYPE | NULLABLE_TYPE | FUNCTION_TYPE | PAREN_TYPE | INTERSECTION_TYPE | ANNOTATED_TYPE
    )
}

/// The name of a type without arguments, package and nullability: `List` for
/// `kotlin.collections.List<String>?`.
pub(crate) fn type_name(ty: SyntaxNode<'_>) -> Option<&str> {
    let ty = match ty.kind() {
        NULLABLE_TYPE | PAREN_TYPE | ANNOTATED_TYPE => {
            return ty.children().filter(|c| is_type(c.kind())).last().and_then(type_name);
        }
        USER_TYPE => ty,
        _ => return None,
    };
    let last = ty.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last()?;
    Some(token_text(last))
}

/// The initializer of a property or variable: the expression after `=`.
pub(crate) fn initializer(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let eq = decl.child_token(EQ)?.text_range().end;
    decl.children().find(|c| c.text_range().start >= eq)
}

/// The body of a function: its block or the expression after `=`.
pub(crate) fn function_body(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if let Some(block) = decl.child(BLOCK) {
        return Some(block);
    }
    initializer(decl)
}

/// Whether two nodes are the same code, token by token.
pub(crate) fn same_tokens(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    let (mut left, mut right) = (a.tokens(), b.tokens());
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(l), Some(r)) if l.kind() == r.kind() && l.text() == r.text() => {}
            _ => return false,
        }
    }
}

/// Whether evaluating an expression may give different results each time or change
/// something: it calls, creates, assigns or increments.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr).chain(expr.descendants()).any(|n| {
        matches!(n.kind(), CALL_EXPR | ASSIGNMENT | LAMBDA_EXPR | OBJECT_LITERAL | INDEX_EXPR)
            || matches!(n.kind(), POSTFIX_EXPR | PREFIX_EXPR)
                && n.child_tokens().any(|t| matches!(t.kind(), PLUS2 | MINUS2))
    })
}

/// What the imports and the package of a file say about where names come from.
#[derive(Debug, Default)]
pub(crate) struct Imports {
    pub(crate) package: String,
    /// Simple names, or aliases, to qualified names.
    pub(crate) names: BTreeMap<String, String>,
    /// Packages imported with `.*`.
    pub(crate) stars: Vec<String>,
}

impl Imports {
    pub(crate) fn of(cx: &Context<'_>) -> Rc<Self> {
        cx.shared(Self::build)
    }

    fn build(tree: &SyntaxTree) -> Self {
        let mut out = Self::default();
        for child in tree.root().children() {
            match child.kind() {
                PACKAGE_HEADER => {
                    if let Some(name) = child.child(QUALIFIED_NAME) {
                        out.package = text(name).chars().filter(|c| !c.is_whitespace()).collect();
                    }
                }
                IMPORT_DIRECTIVE => {
                    let Some(name) = child.child(QUALIFIED_NAME) else { continue };
                    let qualified: String = text(name).chars().filter(|c| !c.is_whitespace()).collect();
                    if child.child_token(STAR).is_some() {
                        out.stars.push(qualified);
                    } else {
                        let simple = child
                            .child(IMPORT_ALIAS)
                            .and_then(|a| a.child(NAME))
                            .map_or_else(|| qualified.rsplit('.').next().unwrap_or(""), text)
                            .to_owned();
                        out.names.insert(simple, qualified);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Whether the simple name `name` may refer to `qualified` in this file: it is imported
    /// by that name, its package is imported with `.*` or is the file's package, or nothing
    /// imports another declaration of that name and the package is one Kotlin imports by
    /// default.
    pub(crate) fn may_refer(&self, name: &str, qualified: &str) -> bool {
        let Some((package, simple)) = qualified.rsplit_once('.') else { return false };
        if simple != name {
            return self.names.get(name).is_some_and(|q| q == qualified);
        }
        match self.names.get(name) {
            Some(q) => q == qualified,
            None => {
                self.stars.iter().any(|s| s == package)
                    || self.package == package
                    || DEFAULT_IMPORTS.contains(&package)
            }
        }
    }

    /// Whether some import comes from the package `package` or a package inside it.
    pub(crate) fn uses_package(&self, package: &str) -> bool {
        let inside = |q: &str| q == package || q.starts_with(&format!("{package}."));
        self.names.values().any(|q| inside(q))
            || self.stars.iter().any(|s| inside(s))
            || inside(&self.package)
    }
}

/// Packages whose declarations every Kotlin file sees without importing them.
const DEFAULT_IMPORTS: &[&str] = &[
    "kotlin",
    "kotlin.annotation",
    "kotlin.collections",
    "kotlin.comparisons",
    "kotlin.io",
    "kotlin.ranges",
    "kotlin.sequences",
    "kotlin.text",
    "java.lang",
    "kotlin.jvm",
];

/// The integer value of a literal such as `10`, `0x1F`, `1_000` or `-3`, if it fits.
pub(crate) fn int_value(node: SyntaxNode<'_>) -> Option<i64> {
    let node = unparen(node);
    if node.kind() == PREFIX_EXPR {
        let op = node.first_token()?;
        let inner = node.first_child()?;
        return match op.kind() {
            MINUS => int_value(inner).map(|v| -v),
            PLUS => int_value(inner),
            _ => None,
        };
    }
    let token = node.first_token()?;
    if node.kind() != LITERAL || token.kind() != INT_LITERAL {
        return None;
    }
    let raw: String = token_text(token).chars().filter(|&c| c != '_').collect();
    let raw = raw.trim_end_matches(['L', 'u', 'U']);
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        return i64::from_str_radix(hex, 16).ok();
    }
    if let Some(bin) = raw.strip_prefix("0b").or_else(|| raw.strip_prefix("0B")) {
        return i64::from_str_radix(bin, 2).ok();
    }
    raw.parse().ok()
}

/// Whether a node is a literal of one of the given token kinds.
pub(crate) fn is_literal(node: SyntaxNode<'_>, kinds: &[SyntaxKind]) -> bool {
    let node = unparen(node);
    node.kind() == LITERAL && node.first_token().is_some_and(|t| kinds.contains(&t.kind()))
}

/// Functions that run a lambda as a coroutine, or as the body of a suspending function.
pub(crate) const COROUTINE_BUILDERS: &[&str] = &[
    "launch",
    "async",
    "withContext",
    "coroutineScope",
    "supervisorScope",
    "withTimeout",
    "withTimeoutOrNull",
    "flow",
    "channelFlow",
    "callbackFlow",
    "produce",
    "actor",
    "runTest",
    "runBlocking",
    "future",
    "promise",
    "launchIn",
];

/// Functions of the standard library that run their lambda in place, so that code in the
/// lambda runs where the call is.
pub(crate) const INLINE_SCOPES: &[&str] = &[
    "let",
    "run",
    "also",
    "apply",
    "with",
    "takeIf",
    "takeUnless",
    "repeat",
    "forEach",
    "forEachIndexed",
    "map",
    "mapNotNull",
    "mapIndexed",
    "filter",
    "filterNot",
    "flatMap",
    "onEach",
    "fold",
    "use",
    "synchronized",
    "withLock",
    "measureTimeMillis",
    "measureNanoTime",
    "measureTime",
    "buildList",
    "buildString",
    "buildMap",
    "buildSet",
    "any",
    "all",
    "none",
    "first",
    "firstOrNull",
    "single",
    "count",
    "sumOf",
    "associate",
    "associateBy",
    "groupBy",
    "sortedBy",
    "maxByOrNull",
    "minByOrNull",
    "getOrPut",
    "getOrElse",
    "ifEmpty",
    "runCatching",
];

/// The call that a lambda is passed to, as a trailing lambda or as an argument.
pub(crate) fn call_of_lambda(lambda: SyntaxNode<'_>) -> Option<Call<'_>> {
    let mut node = lambda;
    loop {
        let parent = node.parent()?;
        match parent.kind() {
            LABELED_EXPR | ANNOTATED_EXPR | ARG | ARG_LIST | PAREN_EXPR => node = parent,
            CALL_EXPR => return Call::of(parent).filter(|c| c.callee.id() != node.id()),
            _ => return None,
        }
    }
}

/// Whether code at `node` runs in a coroutine: in the body of a `suspend` function or
/// lambda passed to a coroutine builder, possibly through lambdas that run in place. With
/// `blocking_builders` false, the lambda of `runBlocking` does not count, as blocking in it
/// blocks only the thread that waits for it anyway.
pub(crate) fn in_coroutine(node: SyntaxNode<'_>, blocking_builders: bool) -> bool {
    let mut at = node;
    loop {
        let Some(body) = at.ancestors().find(|a| {
            matches!(
                a.kind(),
                FUN_DECL
                    | ANON_FUN
                    | LAMBDA_EXPR
                    | PROPERTY_ACCESSOR
                    | SECONDARY_CONSTRUCTOR
                    | INIT_BLOCK
                    | CLASS_BODY
            )
        }) else {
            return false;
        };
        match body.kind() {
            FUN_DECL | ANON_FUN => return has_modifier(body, SUSPEND_KW),
            LAMBDA_EXPR => {
                let Some(call) = call_of_lambda(body) else { return false };
                let Some(name) = call.name() else { return false };
                if COROUTINE_BUILDERS.contains(&name) {
                    return blocking_builders || name != "runBlocking";
                }
                if !INLINE_SCOPES.contains(&name) {
                    return false;
                }
                at = call.node;
            }
            _ => return false,
        }
    }
}

/// What a declaration shows about the type of a variable: the name of the type, and whether
/// it admits `null`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Known {
    pub(crate) name: String,
    pub(crate) nullable: bool,
}

/// Collections and arrays that the standard library's factory functions create.
const FACTORIES: &[(&str, &str)] = &[
    ("arrayOf", "Array"),
    ("intArrayOf", "IntArray"),
    ("longArrayOf", "LongArray"),
    ("byteArrayOf", "ByteArray"),
    ("charArrayOf", "CharArray"),
    ("shortArrayOf", "ShortArray"),
    ("floatArrayOf", "FloatArray"),
    ("doubleArrayOf", "DoubleArray"),
    ("booleanArrayOf", "BooleanArray"),
    ("arrayOfNulls", "Array"),
    ("emptyArray", "Array"),
    ("listOf", "List"),
    ("mutableListOf", "MutableList"),
    ("arrayListOf", "ArrayList"),
    ("setOf", "Set"),
    ("mutableSetOf", "MutableSet"),
    ("mapOf", "Map"),
    ("mutableMapOf", "MutableMap"),
];

/// The type of a variable as its declaration shows it: the declared type, or the type of a
/// literal, a string, a constructor call or a collection factory it is initialized with.
pub(crate) fn known_type(scopes: &crate::scope::Scopes<'_>, var: &crate::scope::Var) -> Option<Known> {
    use crate::scope::VarKind;
    if matches!(var.kind, VarKind::Function | VarKind::ImplicitIt) {
        return None;
    }
    let decl = scopes.node(var.decl);
    if let Some(ty) = declared_type(decl) {
        let nullable = ty.kind() == NULLABLE_TYPE
            || ty.kind() == ANNOTATED_TYPE && ty.children().any(|c| c.kind() == NULLABLE_TYPE);
        let name = type_name(ty)?;
        if type_parameter(decl, name) {
            return None;
        }
        return Some(Known { name: name.to_owned(), nullable });
    }
    if decl.kind() != PROPERTY_DECL || decl.child(PROPERTY_DELEGATE).is_some() {
        return None;
    }
    expr_type(scopes, initializer(decl)?)
}

/// Whether `name` is a type parameter of a declaration around `node`.
fn type_parameter(node: SyntaxNode<'_>, name: &str) -> bool {
    node.ancestors().any(|a| {
        a.child(TYPE_PARAMS).is_some_and(|ps| {
            ps.children().any(|p| p.child(NAME).is_some_and(|n| n.text() == name.as_bytes()))
        })
    })
}

/// The type of an expression where it is plain from the expression itself.
pub(crate) fn expr_type(scopes: &crate::scope::Scopes<'_>, expr: SyntaxNode<'_>) -> Option<Known> {
    let expr = unparen(expr);
    let known = |name: &str| Some(Known { name: name.to_owned(), nullable: false });
    match expr.kind() {
        LITERAL => {
            let token = expr.first_token()?;
            let text = token_text(token);
            match token.kind() {
                INT_LITERAL if text.contains(['u', 'U']) => None,
                INT_LITERAL if text.ends_with('L') => known("Long"),
                INT_LITERAL => known("Int"),
                FLOAT_LITERAL if text.ends_with(['f', 'F']) => known("Float"),
                FLOAT_LITERAL => known("Double"),
                CHAR_LITERAL => known("Char"),
                TRUE_KW | FALSE_KW => known("Boolean"),
                _ => None,
            }
        }
        STRING_TEMPLATE => known("String"),
        CALL_EXPR => {
            let call = Call::of(expr)?;
            if call.callee.kind() != NAME_REF || native_interop(expr) {
                return None;
            }
            let name = call.name()?;
            if let Some((_, ty)) = FACTORIES.iter().find(|(f, _)| *f == name) {
                return known(ty);
            }
            // Functions of C libraries are often named like classes, as `CFStringCreate`.
            let c_style = name.contains("Create") || name.chars().take(2).all(|c| c.is_ascii_uppercase());
            let constructor = name.starts_with(|c: char| c.is_ascii_uppercase())
                && !c_style
                && scopes.var_of(call.callee).is_none()
                && !name.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit());
            if constructor { known(name) } else { None }
        }
        NAME_REF => {
            let var = scopes.var_of(expr)?;
            if var.mutable {
                return None;
            }
            known_type(scopes, var)
        }
        _ => None,
    }
}

/// Whether the file of a node uses Kotlin/Native interop, whose C functions are named like
/// classes and return nullable pointers.
fn native_interop(node: SyntaxNode<'_>) -> bool {
    let root = node.ancestors().last().unwrap_or(node);
    root.children().filter(|c| c.kind() == IMPORT_DIRECTIVE).any(|i| {
        let written = text(i);
        written.contains("kotlinx.cinterop") || written.contains(" platform.")
    })
}

/// Whether `this` at `node` is the instance of the class around it: no lambda, which may
/// have a receiver, and no extension receiver comes between.
fn this_is_class(node: SyntaxNode<'_>) -> bool {
    for ancestor in node.ancestors() {
        match ancestor.kind() {
            LAMBDA_EXPR | ANON_FUN => return false,
            FUN_DECL | PROPERTY_DECL if ancestor.child(RECEIVER_TYPE).is_some() => return false,
            CLASS_BODY => return true,
            _ => {}
        }
    }
    false
}

/// Whether an expression can never be `null`, as far as it shows: a literal other than
/// `null`, a string, `this`, a lambda, an object expression, a constructor call, or a `val`
/// or parameter of a type that admits no `null`.
pub(crate) fn never_null(scopes: &crate::scope::Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        LITERAL => expr.first_token().is_some_and(|t| t.kind() != NULL_KW),
        STRING_TEMPLATE | LAMBDA_EXPR | OBJECT_LITERAL => true,
        THIS_EXPR => expr.child_token(AT).is_none() && this_is_class(expr),
        CALL_EXPR | NAME_REF => expr_type(scopes, expr).is_some_and(|k| !k.nullable),
        _ => false,
    }
}
