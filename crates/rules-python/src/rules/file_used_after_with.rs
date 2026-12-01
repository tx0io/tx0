use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, COMP_FOR, FOR_STMT, NAME, WITH_ITEM, WITH_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{builtin_callee, callee, method_call};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{in_nested_scope, unparen};

/// ```python
/// with open(path) as f:
///     header = f.readline()
/// rows = f.read()
/// ```
/// The `with` statement closes the file when its block ends, so reading or writing it
/// afterwards raises `ValueError: I/O operation on closed file`. Usually the statement
/// was meant to be inside the block, and lost its indentation.
///
/// Reported is a name bound only by `with open(...) as name` (also `io`, `gzip`, `bz2`,
/// `lzma` and `codecs` `open`) that is used after the end of the `with` statement, in the
/// same function, to read, write, seek or flush the file or to iterate over its lines.
/// Attributes that stay valid on a closed file, such as `name` and `closed`, are left
/// alone.
pub(crate) struct FileUsedAfterWith(RuleInfo);

impl FileUsedAfterWith {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-used-after-with",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a file opened by a `with` statement is read or written after the statement closed it",
        ))
    }
}

impl Default for FileUsedAfterWith {
    fn default() -> Self {
        Self::new()
    }
}

const IO_METHODS: [&[u8]; 11] = [
    b"read",
    b"read1",
    b"readline",
    b"readlines",
    b"readinto",
    b"write",
    b"writelines",
    b"seek",
    b"truncate",
    b"flush",
    b"fileno",
];

const OPENERS: [&str; 6] = ["io.open", "gzip.open", "bz2.open", "lzma.open", "codecs.open", "io.open_code"];

impl Rule for FileUsedAfterWith {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[WITH_STMT]).text(&["open("])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(WITH_STMT) {
            for item in stmt.children().filter(|c| c.kind() == WITH_ITEM) {
                let mut parts = item.children();
                let (Some(opened), Some(target)) = (parts.next().map(unparen), parts.next()) else {
                    continue;
                };
                if target.kind() != NAME || opened.kind() != CALL_EXPR {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let opens = builtin_callee(scopes, opened) == Some("open")
                    || callee(scopes, opened).is_some_and(|q| OPENERS.contains(&q.as_str()));
                if !opens {
                    continue;
                }
                let Target::Variable(var) = scopes.resolve(target) else { continue };
                if scopes.bindings(var).any(|b| b.kind != BindingKind::With || b.node != item) {
                    continue;
                }
                let end = stmt.text_range().end;
                let scope = var.scope.node;
                for token in scopes.references(var) {
                    if token.text_range().start < end {
                        continue;
                    }
                    let name = token.parent();
                    if in_nested_scope(name, scope) {
                        continue;
                    }
                    let Some(what) = io_use(name) else { continue };
                    let file = String::from_utf8_lossy(token.text()).into_owned();
                    cx.report(name, format!("`{file}` was closed at the end of the `with` statement, so {what} raises `ValueError`"))
                        .label(item, "opened and closed here")
                        .note("move this code into the `with` block, or keep what it needs in a variable there")
                        .emit();
                    break;
                }
            }
        }
    }
}

/// What a use of a file does that fails on a closed file, if it does.
fn io_use(name: SyntaxNode<'_>) -> Option<&'static str> {
    let parent = name.parent()?;
    if parent.kind() == ATTRIBUTE_EXPR && parent.first_child() == Some(name) {
        let call = parent.parent().filter(|c| c.kind() == CALL_EXPR && c.first_child() == Some(parent))?;
        let (_, method) = method_call(call)?;
        return IO_METHODS.contains(&method).then_some("the call");
    }
    if (parent.kind() == FOR_STMT || parent.kind() == COMP_FOR) && parent.children().nth(1) == Some(name) {
        return Some("iterating over it");
    }
    None
}
