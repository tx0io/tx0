use std::collections::BTreeSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, FROM_KW, IMPORT_FROM_STMT, IMPORT_KW, NAME, STAR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, Target};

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
pub(crate) struct UndefinedName(RuleInfo);

impl UndefinedName {
    pub(crate) fn new() -> Self {
        Self(info(
            "undefined-name",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a name is used that the file never binds and that is not a builtin",
        ))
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
        for name in cx.nodes_of(NAME) {
            let text = name.text();
            if IMPLICIT.contains(&text) || reported.contains(text) {
                continue;
            }
            if scopes.resolve(name) != Target::Unknown {
                continue;
            }
            reported.insert(text);
            let shown = String::from_utf8_lossy(text).into_owned();
            cx.report(
                name,
                format!("`{shown}` is not defined anywhere in this file, so this raises `NameError`"),
            )
            .emit();
        }
    }
}
