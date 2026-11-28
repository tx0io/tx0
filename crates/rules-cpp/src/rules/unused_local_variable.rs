use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{DECLARATION, INIT_DECLARATOR, NAME, STATIC_KW};
use tx0_rule::{Context, Rule};

use super::info;
use crate::facts::function_of;
use crate::syntax::recovered;

/// `int unused;`: a variable the function never mentions again is noise, and often a sign
/// that code meant to use it uses another variable.
///
/// The name must occur nowhere else in the function, also not in macros or in branches of
/// conditional directives that are not read, and the declaration must not be marked as
/// possibly unused or bound to a register.
pub(crate) struct UnusedLocalVariable(RuleInfo);

impl UnusedLocalVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-local-variable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a local variable is declared but never used",
        ))
    }
}

impl Default for UnusedLocalVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLocalVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // The candidates with their function; those of one function come one after the
        // other, so that each function is counted once, for the names of its candidates.
        let mut candidates: Vec<(tx0_syntax::SyntaxNode<'_>, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
        for init in cx.nodes_of(INIT_DECLARATOR) {
            if declared_name(init).is_none() {
                continue;
            }
            let Some(declaration) = init.parent().filter(|d| d.kind() == DECLARATION) else { continue };
            if declaration.parent().is_none_or(|b| b.kind() != tx0_cpp::kind::COMPOUND_STMT) {
                continue;
            }
            let Some(function) = function_of(declaration) else { continue };
            let specifiers = declaration.child(tx0_cpp::kind::SPECIFIERS);
            if specifiers.is_some_and(|s| {
                s.child_tokens().any(|t| t.kind() == STATIC_KW)
                    || s.children().any(|c| c.kind() == tx0_cpp::kind::MACRO_SPECIFIER)
            }) {
                continue;
            }
            let text = cx.text_of(declaration);
            if text.contains("unused")
                || init.children().any(|c| {
                    c.kind() == tx0_cpp::kind::ASM_LABEL || c.kind() == tx0_cpp::kind::ATTRIBUTE_SPEC
                })
            {
                continue;
            }
            if recovered(declaration) || crate::syntax::in_macro_use(declaration, |_| false) {
                continue;
            }
            candidates.push((init, function));
        }
        let mut start = 0;
        while start < candidates.len() {
            let function = candidates[start].1;
            let end = start + candidates[start..].iter().take_while(|c| c.1 == function).count();
            let group = &candidates[start..end];
            start = end;
            let mut names: Vec<&[u8]> = group.iter().filter_map(|(init, _)| declared_name(*init)).collect();
            names.sort_unstable();
            names.dedup();
            let counts = super::unused_label::uses_in(function, &names);
            for (init, _) in group {
                let Some(name) = declared_name(*init) else { continue };
                let Ok(index) = names.binary_search(&name) else { continue };
                if counts[index] > 1 {
                    continue;
                }
                let variable = String::from_utf8_lossy(name).into_owned();
                cx.report(*init, format!("`{variable}` is never used")).emit();
            }
        }
    }
}

/// The name a declarator declares, if it is a plain name.
fn declared_name(init: tx0_syntax::SyntaxNode<'_>) -> Option<&[u8]> {
    init.first_child()
        .filter(|d| d.kind() == NAME)
        .and_then(tx0_syntax::SyntaxNode::first_token)
        .map(tx0_syntax::SyntaxToken::text)
}
