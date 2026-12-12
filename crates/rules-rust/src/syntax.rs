//! Questions about Rust syntax that several rules ask.

use tx0_diagnostics::Span;
use tx0_rule::{Context, Report};
use tx0_rust::kind::*;
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken, TriviaClass, shape};

pub(crate) use tx0_syntax::shape::{descendants_within, same_tokens};

/// Type node kinds.
pub(crate) const TYPES: [SyntaxKind; 14] = [
    PATH_TYPE,
    REF_TYPE,
    PTR_TYPE,
    SLICE_TYPE,
    ARRAY_TYPE,
    TUPLE_TYPE,
    PAREN_TYPE,
    NEVER_TYPE,
    INFER_TYPE,
    FN_PTR_TYPE,
    IMPL_TRAIT_TYPE,
    DYN_TRAIT_TYPE,
    FOR_TYPE,
    MACRO_TYPE,
];

/// Loop expressions.
pub(crate) const LOOPS: [SyntaxKind; 3] = [LOOP_EXPR, WHILE_EXPR, FOR_EXPR];

pub(crate) fn is_type(kind: SyntaxKind) -> bool {
    TYPES.contains(&kind)
}

/// An expression without the parentheses around it.
pub(crate) fn unparen(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    shape::innermost(node, PAREN_EXPR)
}

/// The source text of a node on one line, for messages, cut after its first KiB so that
/// the cost and the message do not grow with its size.
pub(crate) fn one_line_cut(cx: &Context<'_>, node: SyntaxNode<'_>) -> String {
    const READ: usize = 1024;
    let text = cx.text_of(node);
    if text.len() <= READ {
        return text.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    let mut end = READ;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = text[..end].split_whitespace().take(64).collect::<Vec<_>>().join(" ");
    out.push_str(" ...");
    out
}

/// The text of a token as a string.
pub(crate) fn text(token: SyntaxToken<'_>) -> &str {
    std::str::from_utf8(token.text()).unwrap_or("")
}

/// Whether evaluating the expression twice may give two different values or have effects:
/// it calls a function, method or macro, assigns, or contains a closure, a block or `.await`.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr).chain(expr.descendants()).any(|n| {
        matches!(
            n.kind(),
            CALL_EXPR
                | METHOD_CALL_EXPR
                | MACRO_CALL
                | ASSIGN_EXPR
                | CLOSURE_EXPR
                | AWAIT_EXPR
                | BLOCK
                | BLOCK_EXPR
        )
    })
}

/// A binary expression or an assignment, taken apart. The operator can be several adjacent
/// tokens, as `>` `>` `=` for `>>=`, and is given as its text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Operation<'a> {
    pub(crate) left: SyntaxNode<'a>,
    pub(crate) operator: &'a str,
    pub(crate) right: SyntaxNode<'a>,
    pub(crate) first_operator_token: SyntaxToken<'a>,
}

/// The parts of a `BIN_EXPR` or `ASSIGN_EXPR`.
pub(crate) fn operation(expr: SyntaxNode<'_>) -> Option<Operation<'_>> {
    if expr.kind() != BIN_EXPR && expr.kind() != ASSIGN_EXPR {
        return None;
    }
    let mut elements = expr.elements();
    let left = elements.next()?.into_node()?;
    let first = elements.next()?.into_token()?;
    let mut last = first;
    let right = loop {
        match elements.next()? {
            Element::Token(token) => last = token,
            Element::Node(node) => break node,
        }
    };
    if elements.next().is_some() {
        return None;
    }
    let range = first.text_range().start as usize..last.text_range().end as usize;
    let operator = std::str::from_utf8(expr.tree().text().get(range)?).ok()?;
    Some(Operation { left, operator, right, first_operator_token: first })
}

/// A method call, taken apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MethodCall<'a> {
    pub(crate) receiver: SyntaxNode<'a>,
    pub(crate) name: SyntaxToken<'a>,
    pub(crate) args: SyntaxNode<'a>,
}

impl<'a> MethodCall<'a> {
    pub(crate) fn of(call: SyntaxNode<'a>) -> Option<Self> {
        if call.kind() != METHOD_CALL_EXPR {
            return None;
        }
        let receiver = call.first_child()?;
        let name = call.child_token(IDENT)?;
        let args = call.child(ARG_LIST)?;
        Some(Self { receiver, name, args })
    }

    pub(crate) fn named(&self, name: &str) -> bool {
        self.name.text() == name.as_bytes()
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
        self.args.children().filter(|c| c.kind() != ATTR)
    }

    pub(crate) fn arg_count(&self) -> usize {
        self.arguments().count()
    }
}

/// A call of a function or a tuple struct, taken apart: `std::mem::drop(x)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Call<'a> {
    pub(crate) callee: SyntaxNode<'a>,
    pub(crate) args: SyntaxNode<'a>,
}

impl<'a> Call<'a> {
    pub(crate) fn of(call: SyntaxNode<'a>) -> Option<Self> {
        if call.kind() != CALL_EXPR {
            return None;
        }
        Some(Self { callee: call.first_child()?, args: call.child(ARG_LIST)? })
    }

    /// The path of the callee without generic arguments, as `std::mem::drop`, or `None`
    /// if the callee is not a path.
    pub(crate) fn path(&self) -> Option<String> {
        (self.callee.kind() == PATH_EXPR).then(|| path_text(self.callee))
    }

    /// Whether the callee's path ends with the given segments, as `["mem", "drop"]`.
    pub(crate) fn path_ends_with(&self, segments: &[&str]) -> bool {
        // Built into one buffer per thread: rules ask this of every call, often twice.
        thread_local! {
            static PATH: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
        }
        if self.callee.kind() != PATH_EXPR {
            return false;
        }
        PATH.with_borrow_mut(|path| {
            write_path(self.callee, path);
            ends_with(path, segments)
        })
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
        self.args.children().filter(|c| c.kind() != ATTR)
    }
}

/// Whether a `::`-separated path ends with the given segments.
pub(crate) fn ends_with(path: &str, segments: &[&str]) -> bool {
    // Compared from the end, without collecting the parts of the path.
    let mut parts = path.rsplit("::");
    segments.iter().rev().all(|segment| parts.next() == Some(*segment))
}

/// The segments of the first path in a node, joined with `::`, without generic arguments
/// and qualifiers.
pub(crate) fn path_text(node: SyntaxNode<'_>) -> String {
    let mut out = String::new();
    write_path(node, &mut out);
    out
}

/// [`path_text`] into `out`, which is cleared first.
fn write_path(node: SyntaxNode<'_>, out: &mut String) {
    out.clear();
    let path = if node.kind() == PATH { Some(node) } else { node.child(PATH) };
    let Some(path) = path else { return };
    // A separator is written before the segment that follows it, so that the generic
    // arguments of a turbofish, which are not tokens of the path, leave none behind:
    // `transmute::<A, B>` is `transmute`, `Vec::<u8>::new` is `Vec::new`.
    let mut separated = false;
    for token in path.child_tokens() {
        if token.kind() == COLON2 {
            separated = true;
            continue;
        }
        if separated && !out.is_empty() {
            out.push_str("::");
        }
        separated = false;
        out.push_str(text(token));
    }
}

/// The single identifier a path expression consists of, as `x` in `x + 1`.
pub(crate) fn simple_name(expr: SyntaxNode<'_>) -> Option<&str> {
    if expr.kind() != PATH_EXPR {
        return None;
    }
    let path = expr.child(PATH)?;
    let mut tokens = path.child_tokens();
    let first = tokens.next()?;
    if tokens.next().is_some() || path.first_child().is_some() || !matches!(first.kind(), IDENT | SELF_KW) {
        return None;
    }
    Some(text(first))
}

/// The name of a macro invocation: the last segment of its path.
pub(crate) fn macro_name(call: SyntaxNode<'_>) -> Option<&str> {
    let path = call.child(PATH)?;
    path.child_tokens().filter(|t| t.kind() == IDENT).last().map(text)
}

/// The arguments of a macro invocation whose input was parsed as expressions.
pub(crate) fn macro_args(call: SyntaxNode<'_>) -> Option<Vec<SyntaxNode<'_>>> {
    let args = call.child(MACRO_ARGS)?;
    Some(args.children().filter(|c| c.kind() != ATTR && c.kind() != MATCH_GUARD).collect())
}

/// The value of a string literal without escapes, or `None` for other tokens and for
/// strings with escapes, which rules do not need to decode.
pub(crate) fn string_value(token: SyntaxToken<'_>) -> Option<&str> {
    let raw = text(token);
    match token.kind() {
        STRING => {
            let inner = raw.strip_prefix('"')?.rsplit_once('"')?.0;
            (!inner.contains('\\')).then_some(inner)
        }
        RAW_STRING => {
            let rest = raw.strip_prefix('r')?.trim_start_matches('#');
            let inner = rest.strip_prefix('"')?;
            Some(inner.rsplit_once('"')?.0)
        }
        _ => None,
    }
}

/// The value of a string literal expression.
pub(crate) fn string_literal(expr: SyntaxNode<'_>) -> Option<&str> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    string_value(expr.first_token()?)
}

/// The value of an integer literal, without suffix and underscores.
pub(crate) fn int_value(expr: SyntaxNode<'_>) -> Option<u128> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    let token = expr.first_token()?;
    if token.kind() != INT {
        return None;
    }
    int_text_value(text(token))
}

/// The value of the text of an integer literal.
pub(crate) fn int_text_value(raw: &str) -> Option<u128> {
    let raw = raw.replace('_', "");
    let (digits, radix) = if let Some(rest) = raw.strip_prefix("0x") {
        (rest, 16)
    } else if let Some(rest) = raw.strip_prefix("0o") {
        (rest, 8)
    } else if let Some(rest) = raw.strip_prefix("0b") {
        (rest, 2)
    } else {
        (raw.as_str(), 10)
    };
    let end = digits.find(|c: char| !c.is_digit(radix)).unwrap_or(digits.len());
    u128::from_str_radix(&digits[..end], radix).ok()
}

/// Whether an expression is the literal `true` or `false`, and which.
pub(crate) fn bool_literal(expr: SyntaxNode<'_>) -> Option<bool> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    match expr.first_token()?.kind() {
        TRUE_KW => Some(true),
        FALSE_KW => Some(false),
        _ => None,
    }
}

pub(crate) fn attrs(node: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> + '_ {
    node.children().filter(|c| c.kind() == ATTR || c.kind() == INNER_ATTR)
}

/// Whether an attribute is `#[cfg(test)]` or a `cfg` that requires `test`, as
/// `#[cfg(all(test, feature = "x"))]`.
fn is_cfg_test(attr: SyntaxNode<'_>) -> bool {
    if path_text(attr) != "cfg" {
        return false;
    }
    let Some(tree) = attr.child(TOKEN_TREE) else { return false };
    let mut negated = false;
    for token in tree.tokens() {
        match token.text() {
            b"not" => negated = true,
            b"test" if !negated => return true,
            _ => {}
        }
    }
    false
}

/// Whether code is test code: in a file under `tests/` or `benches/`, in a file named
/// `tests.rs` or `test_*.rs`, in a function marked as a test or benchmark, or in an item
/// under `#[cfg(test)]`.
pub(crate) fn in_test(cx: &Context<'_>, node: SyntaxNode<'_>) -> bool {
    if test_path(cx.path()) {
        return true;
    }
    let tests = cx.shared(TestItems::of);
    let at = node.text_range().start;
    tests.0.iter().any(|r| r.start <= at && at < r.end.max(r.start + 1))
}

/// The ranges of the test functions and test-only items of a file, found once per file so
/// that asking about a node does not walk its ancestors.
struct TestItems(Vec<tx0_syntax::TextRange>);

impl TestItems {
    fn of(tree: &tx0_syntax::SyntaxTree) -> Self {
        let root = tree.root();
        if test_item(root) {
            return Self(vec![root.text_range()]);
        }
        Self(
            root.descendants()
                .filter(|n| ITEMS.contains(&n.kind()) && test_item(*n))
                .map(SyntaxNode::text_range)
                .collect(),
        )
    }
}

pub(crate) fn test_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let file = parts.last().copied().unwrap_or("");
    parts[..parts.len().saturating_sub(1)]
        .iter()
        .any(|d| matches!(*d, "tests" | "benches" | "test" | "testing" | "test-utils" | "test_utils"))
        || file == "tests.rs"
        || file == "test.rs"
        || file.starts_with("test_")
        || file.ends_with("_test.rs")
        || file.ends_with("_tests.rs")
}

fn test_item(node: SyntaxNode<'_>) -> bool {
    match node.kind() {
        FN => {
            attrs(node).any(|a| {
                let path = path_text(a);
                ends_with(&path, &["test"])
                    || ends_with(&path, &["bench"])
                    || path == "quickcheck"
                    || path == "rstest"
            }) || attrs(node).any(is_cfg_test)
        }
        SOURCE_FILE => attrs(node).any(is_cfg_test),
        _ if ITEMS.contains(&node.kind()) => attrs(node).any(is_cfg_test),
        _ => false,
    }
}

/// Whether the file holds library code, as opposed to a program's entry point, a build
/// script, an example or a benchmark, where printing and exiting are the point.
pub(crate) fn library_file(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let file = parts.last().copied().unwrap_or("");
    !(file == "main.rs"
        || file == "build.rs"
        || parts.iter().any(|d| matches!(*d, "bin" | "examples" | "benches" | "xtask" | "tests" | "fuzz")))
}

/// The function, closure or async block whose body holds the node, if any.
pub(crate) fn enclosing_body(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| matches!(a.kind(), FN | CLOSURE_EXPR) || is_async_block(*a))
}

/// The innermost `fn` around each node asked about. What each walk up the tree finds is
/// kept for every node on the way, so that the operands of a long operator chain, each as
/// deep as the chain is long, cost time linear in the chain together, not quadratic.
#[derive(Default)]
pub(crate) struct EnclosingFns<'a> {
    known: std::collections::HashMap<tx0_syntax::NodeId, Option<SyntaxNode<'a>>>,
}

impl<'a> EnclosingFns<'a> {
    pub(crate) fn of(&mut self, node: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
        if let Some(&known) = self.known.get(&node.id()) {
            return known;
        }
        let mut path = vec![node.id()];
        let mut at = node.parent();
        let found = loop {
            let Some(n) = at else { break None };
            if n.kind() == FN {
                break Some(n);
            }
            if let Some(&known) = self.known.get(&n.id()) {
                break known;
            }
            path.push(n.id());
            at = n.parent();
        };
        for id in path {
            self.known.insert(id, found);
        }
        found
    }
}

pub(crate) fn is_async_block(node: SyntaxNode<'_>) -> bool {
    node.kind() == BLOCK_EXPR && node.child_token(ASYNC_KW).is_some()
}

/// Whether the node runs in an async context: the body of an `async fn`, an async block or
/// an async closure.
pub(crate) fn in_async(node: SyntaxNode<'_>) -> bool {
    enclosing_body(node).is_some_and(|b| b.child_token(ASYNC_KW).is_some())
}

/// The comments in the trivia before a token, joined.
pub(crate) fn comments_before(token: SyntaxToken<'_>) -> String {
    let mut out = String::new();
    for piece in token.leading_trivia() {
        if piece.class() == TriviaClass::Comment {
            out.push_str(&String::from_utf8_lossy(piece.text()));
            out.push('\n');
        }
    }
    out
}

/// The statement or item a node belongs to: the outermost ancestor below a block or item
/// list, or the node itself.
pub(crate) fn statement_of(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut current = node;
    for ancestor in node.ancestors() {
        if matches!(ancestor.kind(), BLOCK | SOURCE_FILE | ITEM_LIST | ASSOC_ITEM_LIST) {
            return current;
        }
        current = ancestor;
    }
    current
}

/// Whether a node is part of something the parser had to recover around.
pub(crate) fn recovered(node: SyntaxNode<'_>) -> bool {
    let statement = statement_of(node);
    statement.descendants().any(|d| d.kind() == SyntaxKind::ERROR)
}

/// The name declared by an item, as text.
pub(crate) fn item_name(item: SyntaxNode<'_>) -> Option<&str> {
    item.child(NAME)?.first_token().map(text)
}

/// The statements and tail expression of a block, without stray semicolons and attributes.
pub(crate) fn block_items(block: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    block.children().filter(|c| c.kind() != INNER_ATTR)
}

/// The block's single expression, when it consists of one, as `x` in `{ x }`.
pub(crate) fn sole_expression(block: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut items = block_items(block);
    let first = items.next()?;
    if items.next().is_some()
        || first.kind() == EXPR_STMT
        || first.kind() == LET_STMT
        || (ITEMS.contains(&first.kind()) && first.kind() != MACRO_CALL)
    {
        return None;
    }
    Some(first)
}

/// Starts a finding at a token, such as the keyword of a long construct, so that the
/// finding's identity does not depend on the text of the whole construct.
pub(crate) fn report_at<'c, 'a>(
    cx: &'c mut Context<'a>,
    token: SyntaxToken<'_>,
    message: impl Into<String>,
) -> Report<'c, 'a> {
    let range = token.text_range();
    let symbol = crate::symbol(token.parent());
    cx.report_span(Span::new(range.start, range.end), symbol, message)
}

/// Whether any comment stands in the trivia before the token.
pub(crate) fn commented(token: SyntaxToken<'_>) -> bool {
    token.leading_trivia().any(|p| p.class() == TriviaClass::Comment)
}

/// The line of a byte offset, counted from zero.
pub(crate) fn line_of(cx: &Context<'_>, offset: u32) -> usize {
    cx.text().get(..offset as usize).map_or(0, |before| before.matches('\n').count())
}

/// A call of `unwrap` or `expect` as a method, as text for messages. Explicit panics and
/// assertions are left out: they state that the program should stop there.
pub(crate) fn unwrap_site(node: SyntaxNode<'_>) -> Option<&'static str> {
    let call = MethodCall::of(node)?;
    match (text(call.name), call.arg_count()) {
        ("unwrap", 0) => Some("`unwrap`"),
        ("expect", 1) => Some("`expect`"),
        _ => None,
    }
}

/// The nodes of a function body that run as part of it: its descendants without nested
/// items, whose bodies run only when called.
pub(crate) fn body_nodes(body: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    let mut stack = vec![body];
    std::iter::from_fn(move || {
        let node = stack.pop()?;
        for child in node.children() {
            if !ITEMS.contains(&child.kind()) || child.kind() == MACRO_CALL {
                stack.push(child);
            }
        }
        Some(node)
    })
}

/// The innermost loop around a node within its function or closure.
pub(crate) fn enclosing_loop(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors()
        .take_while(|a| !matches!(a.kind(), FN | CLOSURE_EXPR) && !is_async_block(*a))
        .find(|a| LOOPS.contains(&a.kind()))
}

/// The first call of a method chain, below calls, `?` and `.await`: `Command::new("x")` for
/// `Command::new("x").arg("y").spawn()?`.
pub(crate) fn chain_root(expr: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut current = unparen(expr);
    loop {
        match current.kind() {
            METHOD_CALL_EXPR | TRY_EXPR | AWAIT_EXPR | FIELD_EXPR => match current.first_child() {
                Some(inner) => current = unparen(inner),
                None => return current,
            },
            _ => return current,
        }
    }
}

/// Whether a method chain starts with a call of a path that ends with the given segments.
pub(crate) fn chain_starts_with_call(expr: SyntaxNode<'_>, segments: &[&str]) -> bool {
    Call::of(chain_root(expr)).is_some_and(|c| c.path_ends_with(segments))
}

/// An expression without the `?`, `.unwrap()` and `.expect(..)` around it.
pub(crate) fn unwrapped(expr: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut current = unparen(expr);
    loop {
        if current.kind() == TRY_EXPR {
            match current.first_child() {
                Some(inner) => current = unparen(inner),
                None => return current,
            }
            continue;
        }
        match MethodCall::of(current) {
            Some(call)
                if (call.named("unwrap") && call.arg_count() == 0)
                    || (call.named("expect") && call.arg_count() == 1) =>
            {
                current = unparen(call.receiver);
            }
            _ => return current,
        }
    }
}

/// The outermost expression that only unwraps the given one: `x?`, `x.unwrap()`,
/// `x.expect(..)` and parentheses around it.
pub(crate) fn unwrapping_parent(expr: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut current = expr;
    while let Some(parent) = current.parent() {
        let unwraps = match parent.kind() {
            TRY_EXPR | PAREN_EXPR => true,
            METHOD_CALL_EXPR => MethodCall::of(parent).is_some_and(|m| {
                m.receiver == current
                    && ((m.named("unwrap") && m.arg_count() == 0)
                        || (m.named("expect") && m.arg_count() == 1))
            }),
            _ => false,
        };
        if !unwraps {
            break;
        }
        current = parent;
    }
    current
}

/// Whether an expression is a `std::process::Command` being built: a chain that starts
/// with `Command::new`, or a local whose `let` or parameter mentions `Command`.
pub(crate) fn is_command(cx: &Context<'_>, scopes: &crate::scope::Scopes, expr: SyntaxNode<'_>) -> bool {
    if chain_starts_with_call(expr, &["Command", "new"]) {
        return true;
    }
    let root = chain_root(expr);
    let Some(binding) = scopes.binding_of(root) else { return false };
    let decl = cx.tree().node(binding.decl);
    decl.ancestors()
        .find(|a| matches!(a.kind(), LET_STMT | PARAM))
        .is_some_and(|d| cx.text_of(d).contains("Command"))
}

/// Whether the file uses an async runtime's process API, whose child handles behave
/// differently from those of `std::process`.
pub(crate) fn async_process_file(cx: &Context<'_>) -> bool {
    cx.text_has("tokio::process") || cx.text_has("async_process") || cx.text_has("smol::process")
}

/// Whether the file names a lock type, so that a method named `lock`, `read` or `write`
/// may take one: `Mutex`, `RwLock`, a guard type, or a crate of locks. Elsewhere such a
/// method is more likely an accessor, as uv's `lock()` that returns the lockfile.
pub(crate) fn file_names_locks(text: &str) -> bool {
    ["Mutex", "RwLock", "Guard", "parking_lot", "lock_api", "tokio::sync", "async_lock", "futures::lock"]
        .iter()
        .any(|word| text.contains(word))
}
