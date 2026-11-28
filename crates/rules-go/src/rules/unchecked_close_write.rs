use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ARG_LIST, CALL_EXPR, DEFER_STMT, EXPR_LIST, FUNC_DECL, FUNC_LIT, IDENT, NAME, SELECTOR_EXPR,
    SHORT_VAR_DECL,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, SyntaxToken, TokenId};

use super::info;
use crate::scope::{self, Decl, Scopes, Target};
use crate::syntax::unparen;

/// `defer f.Close()` for a file that the same function creates or opens for writing and
/// then writes to. The error of `Close` is lost, and it is where some file systems report
/// that buffered data could not be written.
///
/// `f` must be declared by `f, err := os.Create(...)` or by `os.OpenFile` with a flag
/// written as `os.O_WRONLY`, `os.O_APPEND`, `os.O_TRUNC` or `os.O_RDWR`. A file opened
/// only for writing counts as written when the function uses it for anything but
/// closing; one opened with `os.O_RDWR` alone, only when the function calls one of its
/// writing methods. A function that also calls `f.Close()` or `f.Sync()` elsewhere is
/// assumed to check what matters. Ignoring the error is a reasonable choice for scratch
/// files and logs, so the rule is recommended rather than on by default.
pub(crate) struct UncheckedCloseWrite(RuleInfo);

impl UncheckedCloseWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-close-write",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "the error of closing a file that was written is lost in a `defer`",
        ))
    }
}

impl Default for UncheckedCloseWrite {
    fn default() -> Self {
        Self::new()
    }
}

/// How a file was opened.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opened {
    /// Created, truncated, or opened to write or append only.
    ForWriting,
    /// Opened to read and write.
    ForReadingAndWriting,
}

/// The flags of `os.OpenFile` that open a file only for writing, or start it anew.
const WRITE_FLAGS: [&str; 3] = ["O_APPEND", "O_TRUNC", "O_WRONLY"];

/// The methods of `*os.File` that write to it.
const WRITE_METHODS: [&str; 5] = ["ReadFrom", "Truncate", "Write", "WriteAt", "WriteString"];

impl Rule for UncheckedCloseWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFER_STMT]).imports(&["os"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"os") {
            return;
        }
        let scopes = Scopes::of(cx);
        for defer in cx.nodes_of(DEFER_STMT) {
            let Some(file) = defer.child(CALL_EXPR).and_then(|call| receiver_of(call, b"Close")) else {
                continue;
            };
            let target = scopes.resolve(file);
            let Target::Decl(Decl { name, node: decl, .. }) = target else { continue };
            let Some(function) = enclosing_function(defer) else { continue };
            if enclosing_function(decl) != Some(function) {
                continue;
            }
            let Some(opened) = opened(&scopes, decl, name.id()) else { continue };
            let uses = function.descendants().filter(|n| {
                n.kind() == NAME
                    && *n != file
                    && n.first_token().is_some_and(|t| t.id() != name.id())
                    && scopes.resolve(*n) == target
            });
            let (mut written, mut closed) = (false, false);
            for name in uses {
                match method_called_on(name) {
                    Some(b"Close" | b"Sync") => closed = true,
                    Some(method) => written |= WRITE_METHODS.iter().any(|w| w.as_bytes() == method),
                    None => written |= opened == Opened::ForWriting,
                }
            }
            if written && !closed {
                let file = cx.text_of(file);
                cx.report(defer, format!("the error of `{file}.Close` is lost"))
                    .note(
                        "a failed write may show only when the file is closed; \
                         call `Close` without `defer` and check its error",
                    )
                    .emit();
            }
        }
    }
}

/// `f` in `f.method()`, a call without arguments.
fn receiver_of<'a>(call: SyntaxNode<'a>, method: &[u8]) -> Option<SyntaxNode<'a>> {
    let selector = call.first_child().filter(|n| n.kind() == SELECTOR_EXPR)?;
    let empty = call.child(ARG_LIST)?.children().next().is_none();
    let receiver = selector.first_child().filter(|n| n.kind() == NAME)?;
    (empty && selector.child_token(IDENT)?.text() == method).then_some(receiver)
}

/// The method that a call selects from `name`, as `Write` in `name.Write(p)`.
fn method_called_on(name: SyntaxNode<'_>) -> Option<&[u8]> {
    let selector = name.parent().filter(|p| p.kind() == SELECTOR_EXPR)?;
    selector.parent().filter(|c| c.kind() == CALL_EXPR && c.first_child() == Some(selector))?;
    Some(selector.child_token(IDENT)?.text())
}

fn enclosing_function(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|n| n.kind() == FUNC_DECL || n.kind() == FUNC_LIT)
}

/// How a declaration `f, ... := os.Create(...)` or `os.OpenFile(...)`, whose first name
/// is the token `file`, opens the file, if for writing.
fn opened(scopes: &Scopes<'_>, decl: SyntaxNode<'_>, file: TokenId) -> Option<Opened> {
    if decl.kind() != SHORT_VAR_DECL {
        return None;
    }
    let mut lists = decl.children().filter(|n| n.kind() == EXPR_LIST);
    let (names, values) = (lists.next()?, lists.next()?);
    if names.first_child().and_then(SyntaxNode::first_token).map(SyntaxToken::id) != Some(file) {
        return None;
    }
    let mut values = values.children().map(unparen);
    let (Some(call), None) = (values.next(), values.next()) else { return None };
    let callee = call.first_child().filter(|_| call.kind() == CALL_EXPR)?;
    match scopes.imported(callee)? {
        (b"os", b"Create") => Some(Opened::ForWriting),
        (b"os", b"OpenFile") => {
            let flags = call.child(ARG_LIST)?.children().nth(1)?;
            let flags: Vec<&[u8]> = std::iter::once(flags)
                .chain(flags.descendants())
                .filter_map(|n| scopes.imported(n).filter(|(path, _)| *path == b"os").map(|(_, flag)| flag))
                .collect();
            if flags.iter().any(|f| WRITE_FLAGS.iter().any(|w| w.as_bytes() == *f)) {
                Some(Opened::ForWriting)
            } else if flags.contains(&&b"O_RDWR"[..]) {
                Some(Opened::ForReadingAndWriting)
            } else {
                None
            }
        }
        _ => None,
    }
}
