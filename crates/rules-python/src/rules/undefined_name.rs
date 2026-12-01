use std::collections::BTreeSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ANN_ASSIGN_STMT, ARROW, BLOCK, CALL_EXPR, COLON, DOUBLE_STAR_PARAM, EQ, FROM_KW, FUNCTION_DEF, IF_STMT,
    IMPORT_FROM_STMT, IMPORT_KW, NAME, PARAM, STAR, STAR_PARAM,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;

/// `return reslt` where only `result` exists: a name that the file binds nowhere, and that
/// is not a builtin, raises `NameError` when the line runs. Usually it is a typo, a
/// missing import, or a name that was renamed elsewhere.
///
/// Files with a star import, which can bind any name, and files that call `globals()`,
/// `exec` or `vars()`, which can define names this check does not see, are left alone.
/// So are the names Python defines in every module, such as `__file__`, names it defines
/// in classes and methods, and names of Python 2 and of particular platforms, such as
/// `unicode` or `WindowsError`, which code uses behind checks of the version, and the
/// builtins newer versions add, such as `frozendict`. Files with `lazy import`
/// statements are left alone too.
///
/// Names in annotations of parameters, return values and variables are left alone:
/// `from __future__ import annotations` and, from Python 3.14, the language itself defer
/// them, so they raise only when something reads the annotations. So are names in the body
/// of `if TYPE_CHECKING:`, which only type checkers read, and names on a line
/// whose `noqa` comment covers `F821`, the code other tools give this check, which marks
/// a name left undefined on purpose, as in templates that a tool turns into modules.
pub(crate) struct UndefinedName(RuleInfo);

impl UndefinedName {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "undefined-name",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a name is used that the file never binds and that is not a builtin",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for UndefinedName {
    fn default() -> Self {
        Self::new()
    }
}

const IMPLICIT: &[&[u8]] = &[
    b"__file__",
    b"__name__",
    b"__doc__",
    b"__spec__",
    b"__loader__",
    b"__package__",
    b"__path__",
    b"__builtins__",
    b"__annotations__",
    b"__dict__",
    b"__module__",
    b"__qualname__",
    b"__class__",
    b"__cached__",
    b"__version__",
    b"__all__",
    b"WindowsError",
    b"reveal_type",
    b"reveal_locals",
    b"unicode",
    b"long",
    b"xrange",
    b"basestring",
    b"raw_input",
    b"unichr",
    b"file",
    b"reduce",
    b"execfile",
    b"cmp",
    b"buffer",
    b"apply",
    b"intern",
    b"coerce",
    b"get_ipython",
    b"display",
    b"frozendict",
    b"sentinel",
];

impl Rule for UndefinedName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().rsplit_once('.').is_some_and(|(_, e)| e == "pyi") {
            return;
        }
        if cx.nodes_of(IMPORT_FROM_STMT).any(|s| s.child_token(STAR).is_some()) {
            return;
        }
        let dynamic = cx.nodes_of(CALL_EXPR).any(|c| {
            c.first_child().is_some_and(|f| {
                f.kind() == NAME
                    && matches!(f.text(), b"globals" | b"exec" | b"vars" | b"locals" | b"execfile")
            })
        });
        // `lazy import x`, from Python 3.15, binds names this parser does not see.
        let lazy = cx.nodes_of(NAME).any(|n| {
            n.text() == b"lazy"
                && n.last_token()
                    .and_then(tx0_syntax::SyntaxToken::next_token)
                    .is_some_and(|t| t.kind() == IMPORT_KW || t.kind() == FROM_KW)
        });
        if dynamic || lazy {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut reported: BTreeSet<&[u8]> = BTreeSet::new();
        let unknown: Vec<_> = scopes.unresolved().filter(|t| t.parent().kind() == NAME).collect();
        for token in unknown {
            let name = token.parent();
            let text = token.text();
            if IMPLICIT.contains(&text)
                || in_annotation(name)
                || type_checking_only(name)
                || excused(cx.text(), token.text_range().start)
            {
                continue;
            }
            if !reported.insert(text) {
                continue;
            }
            let shown = String::from_utf8_lossy(text).into_owned();
            cx.report(
                name,
                format!("`{shown}` is not defined anywhere in this file, so this raises `NameError`"),
            )
            .emit();
        }
    }
}

/// Whether a name is part of the annotation of a parameter, a return value or a variable.
fn in_annotation(name: SyntaxNode<'_>) -> bool {
    let mut node = name;
    while let Some(parent) = node.parent() {
        let start = node.text_range().start;
        let after = |kind| parent.child_tokens().find(|t| t.kind() == kind).map(|t| t.text_range().start);
        match parent.kind() {
            k if k == PARAM || k == STAR_PARAM || k == DOUBLE_STAR_PARAM => {
                let colon = after(COLON);
                let eq = after(EQ);
                return colon.is_some_and(|c| start > c) && eq.is_none_or(|e| start < e);
            }
            k if k == FUNCTION_DEF => {
                return node.kind() != BLOCK && after(ARROW).is_some_and(|a| start > a);
            }
            k if k == ANN_ASSIGN_STMT => return parent.children().nth(1) == Some(node),
            k if k == BLOCK => return false,
            _ => node = parent,
        }
    }
    false
}

/// Whether a name is in the body of `if TYPE_CHECKING:`, which runs only for type checkers.
fn type_checking_only(name: SyntaxNode<'_>) -> bool {
    name.ancestors().filter(|a| a.kind() == IF_STMT).any(|stmt| {
        let mut parts = stmt.children();
        let condition = parts.next();
        let then = parts.next();
        condition.is_some_and(|c| c.text() == b"TYPE_CHECKING" || c.text() == b"typing.TYPE_CHECKING")
            && then.is_some_and(|b| b.kind() == BLOCK && name.ancestors().any(|a| a == b))
    })
}

/// Whether the line at `offset` has a `noqa` comment that covers `F821`, or every code.
fn excused(text: &str, offset: u32) -> bool {
    let at = usize::try_from(offset).unwrap_or(0).min(text.len());
    let end = text[at..].find('\n').map_or(text.len(), |p| at + p);
    let line = &text[at..end];
    let Some(comment) = line.find('#').map(|p| &line[p..]) else { return false };
    let lower = comment.to_ascii_lowercase();
    let Some(noqa) = lower.find("noqa") else { return false };
    let rest = lower[noqa + 4..].trim_start();
    !rest.starts_with(':') || rest.contains("f821")
}
