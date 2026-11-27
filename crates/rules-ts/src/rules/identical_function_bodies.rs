use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::BLOCK;

use super::{info, shape};

/// The longest body, in tokens, that is compared.
const MAX_TOKENS: usize = 2000;

/// Two functions with the same body are one piece of logic kept twice: a fix applied to
/// one is easily forgotten in the other. One can call the other, or both a shared helper.
///
/// Functions whose bodies are blocks of at least three statements, with the same tokens
/// apart from comments and spacing, are compared within a file. Each function after the
/// first of a group is reported, pointing at the first. Bodies of more than 2000 tokens are
/// not compared, which keeps the cost linear in practice.
pub(crate) struct IdenticalFunctionBodies(RuleInfo);

impl IdenticalFunctionBodies {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-function-bodies",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "two functions in a file have the same body",
        ))
    }
}

impl Default for IdenticalFunctionBodies {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalFunctionBodies {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut functions: Vec<_> = shape::functions(cx)
            .filter(|f| shape::body(*f).is_some_and(|b| b.kind() == BLOCK && b.children().count() >= 3))
            .collect();
        functions.sort_by_key(|f| f.id().0);
        let mut groups: BTreeMap<Vec<u8>, tx0_syntax::SyntaxNode<'_>> = BTreeMap::new();
        for function in functions {
            let Some(body) = shape::body(function) else { continue };
            let tokens = body.token_ids().len();
            // Bodies too long to be copied by accident are compared no further.
            if tokens > MAX_TOKENS {
                continue;
            }
            let mut key = Vec::new();
            for token in body.tokens().filter(|t| !t.text().is_empty()) {
                key.extend_from_slice(token.text());
                key.push(0);
            }
            match groups.get(&key) {
                Some(first) => {
                    let Some(head) = shape::head(function) else { continue };
                    let message = format!("this body repeats the one of {}", shape::function_label(*first));
                    cx.report_span(shape::span_of(head), crate::symbol(function), message)
                        .label(*first, "the same body")
                        .emit();
                }
                None => {
                    groups.insert(key, function);
                }
            }
        }
    }
}
