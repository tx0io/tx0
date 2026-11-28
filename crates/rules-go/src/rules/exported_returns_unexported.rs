use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PARAM_DECL, POINTER_TYPE, RECEIVER, RESULT, TYPE_NAME, TYPE_SPEC};
use tx0_rule::{Context, Rule};

use super::info;

/// `func NewClient() *client`: callers outside the package get a value whose type they
/// cannot name, so they cannot declare a variable of it, store it in a field or write a
/// function that takes it, and its documentation does not show up with the package's.
/// Returning an exported type or an interface avoids that.
///
/// Reported are results of exported functions whose type is a type declared in the file
/// with an unexported name, or a pointer to one.
pub(crate) struct ExportedReturnsUnexported(RuleInfo);

impl ExportedReturnsUnexported {
    pub(crate) fn new() -> Self {
        Self(info(
            "exported-returns-unexported",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an exported function returns a value of an unexported type",
        ))
    }
}

impl Default for ExportedReturnsUnexported {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExportedReturnsUnexported {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") {
            return;
        }
        let unexported: Vec<&[u8]> = cx
            .nodes_of(TYPE_SPEC)
            .filter_map(|s| s.child_token(IDENT).map(tx0_syntax::SyntaxToken::text))
            .filter(|n| n.first().is_some_and(u8::is_ascii_lowercase))
            .collect();
        if unexported.is_empty() {
            return;
        }
        for function in cx.nodes_of(FUNC_DECL) {
            let exported = function
                .child_token(IDENT)
                .is_some_and(|n| n.text().first().is_some_and(u8::is_ascii_uppercase));
            if !exported || function.child(RECEIVER).is_some() {
                continue;
            }
            let Some(result) = function.child(RESULT) else { continue };
            let types: Vec<_> = if result.children().any(|c| c.kind() == PARAM_DECL) {
                result
                    .children()
                    .filter(|c| c.kind() == PARAM_DECL)
                    .filter_map(|d| d.children().last())
                    .collect()
            } else {
                result.children().collect()
            };
            for ty in types {
                let named = if ty.kind() == POINTER_TYPE { ty.first_child() } else { Some(ty) };
                let Some(named) = named.filter(|n| n.kind() == TYPE_NAME) else { continue };
                let idents: Vec<_> = named.child_tokens().filter(|t| t.kind() == IDENT).collect();
                if let [name] = idents[..]
                    && unexported.contains(&name.text())
                {
                    cx.report(
                        ty,
                        format!("callers cannot name the type `{}`", String::from_utf8_lossy(name.text())),
                    )
                    .note("return an exported type or an interface")
                    .emit();
                }
            }
        }
    }
}
