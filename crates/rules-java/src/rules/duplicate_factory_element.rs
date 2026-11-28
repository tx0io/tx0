use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LITERAL, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_named, one_line, same_tokens, unparen};
use crate::types::names_class;

/// `Set.of("a", "b", "a")` and `Map.of("k", 1, "k", 2)` throw `IllegalArgumentException`
/// when they run: the immutable factories reject duplicate elements and keys rather than
/// keeping one of them.
///
/// Reported when two elements of `Set.of`, or two keys of `Map.of`, are the same literal or
/// the same simple name.
pub(crate) struct DuplicateFactoryElement(RuleInfo);

impl DuplicateFactoryElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-factory-element",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Set.of` or `Map.of` gets the same element or key twice and throws when it runs",
        ))
    }
}

impl Default for DuplicateFactoryElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateFactoryElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["of"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (_, call) in calls_named(cx, &["of"]) {
            let Some(receiver) = call.receiver.filter(|_| call.named("of")) else { continue };
            let args: Vec<SyntaxNode<'_>> = call.arguments().map(unparen).collect();
            let keys: Vec<SyntaxNode<'_>> = if names_class(&scopes, receiver, "java.util.Set") {
                args
            } else if names_class(&scopes, receiver, "java.util.Map") && args.len().is_multiple_of(2) {
                args.into_iter().step_by(2).collect()
            } else {
                continue;
            };
            let simple = |n: &SyntaxNode<'_>| n.kind() == LITERAL || n.kind() == NAME_REF;
            for (i, key) in keys.iter().enumerate() {
                if !simple(key) {
                    continue;
                }
                if let Some(first) = keys[..i].iter().find(|k| simple(k) && same_tokens(**k, *key)) {
                    let text = one_line(cx, *key);
                    cx.report(
                        *key,
                        format!("`{text}` appears twice, so the call throws `IllegalArgumentException`"),
                    )
                    .label(*first, "first here")
                    .emit();
                    break;
                }
            }
        }
    }
}
