use tx0_c::kind::{FUNCTION_DEF, IDENT, L_PAREN, PARAM, SPECIFIERS, STATIC_KW, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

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

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "c") {
            return;
        }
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
            let Some(function) = declarator_name_node(declarator) else { continue };
            if !only_called(cx.tree(), function.text()) {
                continue;
            }
            let mut sorted: Vec<&[u8]> = names.iter().map(|n| n.text()).collect();
            sorted.sort_unstable();
            sorted.dedup();
            let counts = super::unused_label::uses_in(body, &sorted);
            for name in names {
                let Ok(index) = sorted.binary_search(&name.text()) else { continue };
                if counts[index] > 0 {
                    continue;
                }
                let text = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(name, format!("the parameter `{text}` is never used")).emit();
            }
        }
    }
}

/// Whether every occurrence of the name in the text of the file is an identifier followed by
/// `(`: a call, a prototype or the definition. Any other occurrence, in code, a macro, a
/// comment or a branch that is not read, may take the address of the function.
fn only_called(tree: &tx0_syntax::SyntaxTree, name: &[u8]) -> bool {
    let text = tree.text();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let whole = |start: usize| {
        text[start..].starts_with(name)
            && (start == 0 || !word(text[start - 1]))
            && text.get(start + name.len()).is_none_or(|&b| !word(b))
    };
    let Some(&first) = name.first() else { return false };
    let words =
        (0..text.len().saturating_sub(name.len() - 1)).filter(|&i| text[i] == first && whole(i)).count();
    let tokens = tree.tokens();
    let calls = tokens
        .iter()
        .zip(tokens.iter().skip(1))
        .filter(|(t, next)| t.kind == IDENT && next.kind == L_PAREN && whole(t.start as usize))
        .count();
    calls == words
}
