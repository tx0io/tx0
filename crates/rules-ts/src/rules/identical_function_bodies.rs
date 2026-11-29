use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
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
        // The first body of each kind by its number of tokens and a hash of their texts;
        // bodies with the same key are compared token by token.
        let mut groups: HashMap<(usize, u64), SyntaxNode<'_>> = HashMap::new();
        for function in functions {
            let Some(body) = shape::body(function) else { continue };
            let tokens = body.token_ids().len();
            // Bodies too long to be copied by accident are compared no further.
            if tokens > MAX_TOKENS {
                continue;
            }
            // FNV-1a over the texts and their lengths: a hash of the standard library costs
            // several times as much per token, and a collision only costs a comparison.
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            let mut count = 0;
            for token in body.tokens().filter(|t| !t.text().is_empty()) {
                let text = token.text();
                for byte in text.iter().copied().chain([u8::try_from(text.len() % 256).unwrap_or(0)]) {
                    hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
                }
                count += 1;
            }
            let key = (count, hash);
            match groups.get(&key) {
                Some(first) if !same_texts(shape::body(*first), body) => {}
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

/// Whether two bodies have tokens of the same text, apart from comments and spacing.
fn same_texts(first: Option<SyntaxNode<'_>>, second: SyntaxNode<'_>) -> bool {
    let Some(first) = first else { return false };
    let mut a = first.tokens().filter(|t| !t.text().is_empty());
    let mut b = second.tokens().filter(|t| !t.text().is_empty());
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if x.text() == y.text() => {}
            _ => return false,
        }
    }
}
