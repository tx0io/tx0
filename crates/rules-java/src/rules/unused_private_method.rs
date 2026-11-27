use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, NAME, PRIVATE_KW};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{Occurrences, annotated, has_modifier, hidden_access, name_of};

/// A private method that nothing calls is dead code: it has to be read, compiled and kept
/// working, for nothing.
///
/// A method counts as used when its name occurs anywhere else in the file, as an
/// identifier, which covers calls, method references and overloads, or as the whole of a
/// string literal, as reflection and test frameworks name methods. Left alone are methods
/// with annotations, the private methods that serialization calls (`writeObject`,
/// `readObject`, `readObjectNoData`, `writeReplace`, `readResolve`), and files that use
/// Lombok or declare `native` methods.
pub(crate) struct UnusedPrivateMethod(RuleInfo);

impl UnusedPrivateMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "uncalled-private-method",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "nothing in its file calls a private method",
        ))
    }
}

impl Default for UnusedPrivateMethod {
    fn default() -> Self {
        Self::new()
    }
}

const SERIALIZATION: [&str; 5] =
    ["writeObject", "readObject", "readObjectNoData", "writeReplace", "readResolve"];

impl Rule for UnusedPrivateMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let methods: Vec<_> = cx
            .nodes_of(METHOD_DECL)
            .filter(|m| has_modifier(*m, PRIVATE_KW) && !annotated(*m, &[]))
            .filter(|m| name_of(*m).is_some_and(|n| !SERIALIZATION.contains(&n)))
            .collect();
        if methods.is_empty() || hidden_access(cx) {
            return;
        }
        let occurrences = Occurrences::of(cx);
        let text = cx.tree().text();
        let mut found = Vec::new();
        for method in methods {
            let Some(name) = name_of(method) else { continue };
            if occurrences.count(text, name.as_bytes()) == 1 && !occurrences.in_string(text, name) {
                found.push((method.child(NAME).unwrap_or(method), name.to_owned()));
            }
        }
        for (node, name) in found {
            cx.report(node, format!("the private method `{name}` is never called")).emit();
        }
    }
}
