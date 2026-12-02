use tx0_c::kind::{DECLARATION, INIT_DECLARATOR, NAME, STATIC_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::facts::function_of;
use crate::macros::MacroWords;
use crate::syntax::recovered;

/// `int unused;`: a variable the function never mentions again is noise, and often a sign
/// that code meant to use it uses another variable.
///
/// The name must occur nowhere else in the function, also not in macros or in branches of
/// conditional directives that are not read, nor in the body of a macro of the file that
/// the function uses, which may use it where it expands, and the declaration must not be
/// marked as possibly unused or bound to a register.
pub(crate) struct UnusedVariable(RuleInfo);

impl UnusedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-variable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a local variable is declared but never used",
        ))
    }
}

impl Default for UnusedVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedVariable {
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
            if declaration.parent().is_none_or(|b| b.kind() != tx0_c::kind::COMPOUND_STMT) {
                continue;
            }
            let Some(function) = function_of(declaration) else { continue };
            let specifiers = declaration.child(tx0_c::kind::SPECIFIERS);
            if specifiers.is_some_and(|s| {
                s.child_tokens().any(|t| t.kind() == STATIC_KW)
                    || s.children().any(|c| c.kind() == tx0_c::kind::MACRO_SPECIFIER)
            }) {
                continue;
            }
            let text = cx.text_of(declaration);
            if text.contains("unused")
                || init
                    .children()
                    .any(|c| c.kind() == tx0_c::kind::ASM_LABEL || c.kind() == tx0_c::kind::ATTRIBUTE_SPEC)
            {
                continue;
            }
            if recovered(declaration) || crate::syntax::in_macro_use(declaration, |_| false) {
                continue;
            }
            candidates.push((init, function));
        }
        let macros = if candidates.is_empty() { MacroWords::default() } else { MacroWords::of(cx) };
        let mut start = 0;
        while start < candidates.len() {
            let function: tx0_syntax::SyntaxNode<'_> = candidates[start].1;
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
                if counts[index] > 1 || macros.mention_in(name, function) {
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
