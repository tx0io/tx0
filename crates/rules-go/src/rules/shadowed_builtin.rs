use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CONST_SPEC, FUNC_DECL, IDENT, PARAM_DECL, RECEIVER, SHORT_VAR_DECL, VAR_SPEC};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxToken;

use super::info;
use crate::scope::{Decl, Scopes, Target};

/// `len := 3` or `func f(copy []byte)`: within its scope the new name hides the builtin, so
/// a later `len(s)` fails to compile or, worse for `new`, `close` or a type such as
/// `error`, means something else to the next reader.
///
/// Variables, constants, parameters, results and functions declared in the file are
/// reported when their name is a predeclared function (`append`, `cap`, `clear`, `close`,
/// `complex`, `copy`, `delete`, `imag`, `len`, `make`, `max`, `min`, `new`, `panic`,
/// `print`, `println`, `real`, `recover`) or type (`any`, `bool`, `byte`, `error`, `rune`,
/// `string` and the numeric types). Fields and methods do not hide anything and are not
/// checked.
pub(crate) struct ShadowedBuiltin(RuleInfo);

impl ShadowedBuiltin {
    pub(crate) fn new() -> Self {
        Self(info(
            "shadowed-builtin",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a declaration reuses the name of a predeclared function or type such as `len`, `copy` or `string`",
        ))
    }
}

impl Default for ShadowedBuiltin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShadowedBuiltin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found: Vec<SyntaxToken<'_>> = Vec::new();
        for kind in [VAR_SPEC, CONST_SPEC, PARAM_DECL] {
            for decl in cx.nodes_of(kind) {
                if decl
                    .parent()
                    .and_then(tx0_syntax::SyntaxNode::parent)
                    .is_some_and(|p| p.kind() == RECEIVER)
                {
                    continue;
                }
                found.extend(decl.child_tokens().filter(|t| t.kind() == IDENT && hidden(t.text())));
            }
        }
        for function in cx.nodes_of(FUNC_DECL) {
            if function.child(RECEIVER).is_none() {
                found.extend(function.child_token(IDENT).filter(|t| hidden(t.text())));
            }
        }
        for decl in cx.nodes_of(SHORT_VAR_DECL) {
            let Some(names) = decl.first_child() else { continue };
            for name in names.children() {
                if !hidden(name.text()) {
                    continue;
                }
                // Only names the declaration declares, not ones it reuses.
                if matches!(scopes.resolve(name), Target::Decl(Decl { node, .. }) if node == decl) {
                    found.extend(name.first_token());
                }
            }
        }
        found.sort_by_key(|t| t.text_range().start);
        for token in found {
            let name = String::from_utf8_lossy(token.text()).into_owned();
            if !HIDDEN.contains(&name.as_str()) {
                continue;
            }
            let range = token.text_range();
            let node = cx.tree().root().token_parent(token.id());
            let symbol = node.map(crate::symbol).unwrap_or_default();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                format!("`{name}` hides the predeclared `{name}`"),
            )
            .emit();
        }
    }
}

/// Predeclared names that a declaration can hide by mistake.
const HIDDEN: [&str; 37] = [
    "any",
    "append",
    "bool",
    "byte",
    "cap",
    "clear",
    "close",
    "complex",
    "complex128",
    "complex64",
    "copy",
    "delete",
    "error",
    "float32",
    "float64",
    "imag",
    "int",
    "int16",
    "int32",
    "int64",
    "int8",
    "len",
    "make",
    "max",
    "min",
    "new",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "rune",
    "string",
    "uint",
    "uint32",
    "uint64",
    "uint8",
];

/// Whether a name is one of the predeclared identifiers, compared without allocating.
fn hidden(name: &[u8]) -> bool {
    HIDDEN.iter().any(|h| h.as_bytes() == name)
}
