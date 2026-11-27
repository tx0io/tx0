use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, METHOD_DECL, METHOD_REF, NAME, PARAM, PARAM_LIST, PRIVATE_KW};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{Occurrences, annotated, has_modifier, name_of};

/// A parameter of a private method that the method never uses makes every caller compute
/// a value for nothing. Since only the file can call a private method, the parameter can be
/// removed together with the arguments for it.
///
/// A parameter counts as used when its name occurs anywhere else in the method. Left alone
/// are methods with annotations, methods whose name appears in a method reference, whose
/// parameters are fixed by the interface they implement, the methods serialization calls,
/// and the parameter `_`.
pub(crate) struct UnusedParameter(RuleInfo);

impl UnusedParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-private-parameter",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a private method ignores one of its parameters",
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
        let methods: Vec<_> = cx
            .nodes_of(METHOD_DECL)
            .filter(|m| has_modifier(*m, PRIVATE_KW) && !annotated(*m, &[]) && m.child(BLOCK).is_some())
            .collect();
        if methods.is_empty() {
            return;
        }
        let referenced: Vec<&[u8]> = cx
            .nodes_of(METHOD_REF)
            .filter_map(tx0_syntax::SyntaxNode::last_token)
            .map(tx0_syntax::SyntaxToken::text)
            .collect();
        let occurrences = Occurrences::of(cx);
        let text = cx.tree().text();
        let mut found = Vec::new();
        for method in methods {
            let Some(method_name) = name_of(method) else { continue };
            let serialization = matches!(method_name, "readObject" | "writeObject" | "readObjectNoData");
            if referenced.contains(&method_name.as_bytes()) || serialization {
                continue;
            }
            let range = method.text_range();
            for param in method
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
            {
                let Some(name) = param.child(NAME) else { continue };
                let word = name.text();
                if word != b"_" && occurrences.count_in(text, word, range.start, range.end) == 1 {
                    found.push((name, String::from_utf8_lossy(word).into_owned(), method_name.to_owned()));
                }
            }
        }
        for (name, word, method) in found {
            cx.report(name, format!("the parameter `{word}` of the private method `{method}` is never used"))
                .emit();
        }
    }
}
