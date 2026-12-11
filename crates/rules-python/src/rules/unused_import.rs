use std::collections::BTreeSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{AS_KW, BLOCK, DOTTED_NAME, IDENT, IMPORT_ALIAS, IMPORT_FROM_STMT, STRING, TRY_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, TriviaClass};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};

/// `import json` with `json` never used: the import costs start-up time, can fail on
/// machines without the module, and tells readers about a dependency that is not there.
///
/// An import counts as used when its name is mentioned in code, or appears as a word in
/// a string or a type comment, where `__all__`, string annotations and `# type:` comments
/// name it.
/// Left alone are `__init__.py` files and stubs, which import to re-export, imports
/// written `import x as x` or `from m import x as x`, which say they re-export, imports
/// of submodules such as `import a.b`, which are mostly written to load them,
/// `__future__` imports, and imports directly in a `try` block, which test whether a
/// module is installed. So are migrations that Django wrote, whose imports are Django's.
pub(crate) struct UnusedImport(RuleInfo);

impl UnusedImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-import",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "an imported name is never used",
        ))
    }
}

impl Default for UnusedImport {
    fn default() -> Self {
        Self::new()
    }
}

/// The identifier-like words of the strings and type comments of a file.
fn words(cx: &Context<'_>) -> BTreeSet<Vec<u8>> {
    let mut words = BTreeSet::new();
    let mut add = |text: &[u8]| {
        for word in text.split(|b| !(b.is_ascii_alphanumeric() || *b == b'_')) {
            if !word.is_empty() {
                words.insert(word.to_vec());
            }
        }
    };
    let root = cx.tree().root();
    for token in root.tokens() {
        if token.kind() == STRING || token.kind() == tx0_python::kind::FSTRING_MIDDLE {
            add(token.text());
        }
        for piece in token.leading_trivia().filter(|p| p.class() == TriviaClass::Comment) {
            let body = piece.text().strip_prefix(b"#").unwrap_or(piece.text()).trim_ascii_start();
            if body.starts_with(b"type:") {
                add(body);
            }
        }
    }
    words
}

impl Rule for UnusedImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        let path = cx.path();
        if path.ends_with("__init__.py") || path.rsplit_once('.').is_some_and(|(_, e)| e == "pyi") {
            return;
        }
        let aliases: Vec<SyntaxNode<'_>> = cx.nodes_of(IMPORT_ALIAS).collect();
        if aliases.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut mentioned = None;
        for alias in aliases {
            let Some(stmt) = alias.parent() else { continue };
            if stmt.parent().and_then(SyntaxNode::parent).is_some_and(|p| p.kind() == TRY_STMT)
                && stmt.parent().is_some_and(|b| b.kind() == BLOCK)
                && stmt.parent().and_then(SyntaxNode::parent).and_then(|t| t.child(BLOCK)) == stmt.parent()
            {
                continue;
            }
            if stmt.kind() == IMPORT_FROM_STMT
                && stmt.child(DOTTED_NAME).is_some_and(|m| m.text() == b"__future__")
            {
                continue;
            }
            let idents: Vec<_> = alias.child_tokens().filter(|t| t.kind() == IDENT).collect();
            let renamed = alias.child_token(AS_KW).is_some();
            let own = if renamed { idents.last().copied() } else { idents.first().copied() };
            let original = if stmt.kind() == IMPORT_FROM_STMT {
                idents.first().map(|t| t.text())
            } else {
                alias.child(DOTTED_NAME).and_then(|d| d.text().split(|b| *b == b'.').next())
            };
            let name = own.or_else(|| alias.child(DOTTED_NAME).and_then(SyntaxNode::first_token));
            let Some(name) = name else { continue };
            if renamed && original == Some(name.text()) {
                continue;
            }
            // `import a.b` binds `a`, but is mostly written to load `a.b` for its effects.
            if !renamed
                && alias.child(DOTTED_NAME).is_some_and(|d| d.child_token(tx0_python::kind::DOT).is_some())
            {
                continue;
            }
            let Target::Variable(var) = scopes.resolve_token(name) else { continue };
            if scopes.reads(var) > 0 || scopes.bindings(var).any(|b| b.kind != BindingKind::Import) {
                continue;
            }
            let mentioned = mentioned.get_or_insert_with(|| words(cx));
            if mentioned.contains(name.text()) {
                continue;
            }
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(alias, format!("`{shown}` is imported but never used")).emit();
        }
    }
}
