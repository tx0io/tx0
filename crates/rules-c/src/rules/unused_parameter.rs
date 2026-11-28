use tx0_c::kind::{FUNCTION_DEF, IDENT, L_PAREN, PARAM, SPECIFIERS, STATIC_KW, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{DECLARATORS, declarator_name_node};
use crate::types::definition_params;

/// A function definition with a parameter whose name occurs nowhere in its body: callers
/// pass a value that does nothing, which may mean the function forgot to use it. Functions
/// that must have a given signature, as callbacks do, can leave the parameter unnamed or
/// mark it, `(void)name;` or an attribute with `unused` in it, to say so.
///
/// The name must occur nowhere in the body, also not in macros or branches of conditional
/// directives that are not read. Empty bodies are left alone, since stubs take parameters
/// by design.
///
/// Only `static` functions of a source file count whose name occurs in it only where they
/// are called. A function whose address is taken, stored in a table of callbacks or passed
/// to a macro, or one that other files can call, likely has its signature given by its
/// callers, and the parameter is there for them.
pub(crate) struct UnusedParameter(RuleInfo);

impl UnusedParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a parameter of a function definition is never used in its body",
        ))
    }
}

impl Default for UnusedParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "c") {
            return;
        }
        let mut candidates = Vec::new();
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.parent().is_none_or(|p| p.kind() != TRANSLATION_UNIT)
                || !def.child(SPECIFIERS).is_some_and(|s| s.child_tokens().any(|t| t.kind() == STATIC_KW))
            {
                continue;
            }
            let Some(body) = def.children().last() else { continue };
            if body.children().next().is_none() {
                continue;
            }
            let Some(declarator) = def.children().find(|c| DECLARATORS.contains(&c.kind())) else { continue };
            let Some(params) = definition_params(declarator) else { continue };
            let names: Vec<_> = params
                .children()
                .filter(|p| p.kind() == PARAM && !cx.text_of(*p).contains("unused"))
                .filter_map(|p| {
                    p.children().find(|c| DECLARATORS.contains(&c.kind())).and_then(declarator_name_node)
                })
                .collect();
            if names.is_empty() {
                continue;
            }
            let mut sorted: Vec<&[u8]> = names.iter().map(|n| n.text()).collect();
            sorted.sort_unstable();
            sorted.dedup();
            let counts = super::unused_label::uses_in(body, &sorted);
            let unused: Vec<_> = names
                .into_iter()
                .filter(|n| sorted.binary_search(&n.text()).is_ok_and(|i| counts[i] == 0))
                .collect();
            if unused.is_empty() {
                continue;
            }
            let Some(function) = declarator_name_node(declarator) else { continue };
            candidates.push((function.text(), unused));
        }
        if candidates.is_empty() {
            return;
        }
        let called = only_called(cx.tree(), candidates.iter().map(|c| c.0).collect());
        for (function, unused) in candidates {
            if called.binary_search(&function).is_err() {
                continue;
            }
            for name in unused {
                let text = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(name, format!("the parameter `{text}` is never used")).emit();
            }
        }
    }
}

/// The names, sorted, whose every occurrence in the text of the file is an identifier
/// followed by `(`: a call, a prototype or the definition. Any other occurrence, in code, a
/// macro, a comment or a branch that is not read, may take the address of the function.
fn only_called<'a>(tree: &tx0_syntax::SyntaxTree, mut names: Vec<&'a [u8]>) -> Vec<&'a [u8]> {
    names.sort_unstable();
    names.dedup();
    let text = tree.text();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut words = vec![0_u32; names.len()];
    let mut i = 0;
    while i < text.len() {
        if !word(text[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < text.len() && word(text[i]) {
            i += 1;
        }
        if let Ok(found) = names.binary_search(&&text[start..i]) {
            words[found] += 1;
        }
    }
    let mut calls = vec![0_u32; names.len()];
    let tokens = tree.tokens();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != IDENT || tokens.get(index + 1).is_none_or(|next| next.kind != L_PAREN) {
            continue;
        }
        let Ok(id) = u32::try_from(index) else { break };
        if let Ok(found) = names.binary_search(&tree.token(tx0_syntax::TokenId(id)).text()) {
            calls[found] += 1;
        }
    }
    names.into_iter().zip(words.into_iter().zip(calls)).filter(|(_, (w, c))| w == c).map(|(n, _)| n).collect()
}
