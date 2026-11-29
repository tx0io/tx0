use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{CLASS_SPEC, DELETE_KW, NEW_KW, OPERATOR_NAME, TRANSLATION_UNIT};
use tx0_rule::{Context, Rule};

use super::info;

/// A custom `operator new` hands out memory that the default `operator delete` may not be able
/// to free, and a custom `operator delete` receives memory the default `operator new`
/// allocated in its own way. Both are defined together, in the same class or scope.
pub(crate) struct AllocationFunctionWithoutPair(RuleInfo);

impl AllocationFunctionWithoutPair {
    pub(crate) fn new() -> Self {
        Self(info(
            "allocation-function-without-pair",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class or file defines `operator new` without the matching `operator delete`, or the other way round",
        ))
    }
}

impl Default for AllocationFunctionWithoutPair {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AllocationFunctionWithoutPair {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("operator new") && !cx.text().contains("operator delete") {
            return;
        }
        let mut scopes: Vec<(tx0_syntax::SyntaxNode<'_>, bool, bool, tx0_syntax::SyntaxNode<'_>)> =
            Vec::new();
        for name in cx.nodes_of(OPERATOR_NAME) {
            if name.parent().is_none_or(|p| p.kind() != tx0_cpp::kind::FUNCTION_DECLARATOR) {
                continue;
            }
            let new = name.child_token(NEW_KW).is_some();
            let delete = name.child_token(DELETE_KW).is_some();
            // Deleted functions forbid an allocation, and placement forms with arguments of
            // their own pair differently.
            let declarator = name.parent();
            let count = declarator.map_or(0, |d| crate::cxx::params(d).len());
            let holder = name
                .ancestors()
                .find(|a| a.kind() == tx0_cpp::kind::DECLARATION || a.kind() == tx0_cpp::kind::FUNCTION_DEF);
            let deleted = holder.is_some_and(|h| {
                h.child(tx0_cpp::kind::DEFAULT_BODY).is_some_and(|b| b.child_token(DELETE_KW).is_some())
                    || h.descendants().any(|d| {
                        d.kind() == tx0_cpp::kind::INIT_DECLARATOR && d.child_token(DELETE_KW).is_some()
                    })
            });
            // A class with a base class may inherit the other function.
            let inherits = name
                .ancestors()
                .find(|a| a.kind() == CLASS_SPEC)
                .is_some_and(|c| c.child(tx0_cpp::kind::BASE_CLAUSE).is_some());
            if inherits {
                continue;
            }
            let sized = declarator
                .and_then(|d| crate::cxx::params(d).get(1).copied())
                .is_some_and(|p| p.text().windows(6).any(|w| w == b"size_t"));
            let plain = if new { count == 1 } else { count == 1 || (count == 2 && sized) };
            if (!new && !delete) || deleted || !plain {
                continue;
            }
            let owner = name
                .ancestors()
                .find(|a| a.kind() == CLASS_SPEC || a.kind() == TRANSLATION_UNIT)
                .unwrap_or(name);
            match scopes.iter_mut().find(|s| s.0 == owner) {
                Some(entry) => {
                    entry.1 |= new;
                    entry.2 |= delete;
                }
                None => scopes.push((owner, new, delete, name)),
            }
        }
        for (_, new, delete, at) in scopes {
            if new == delete {
                continue;
            }
            let (has, lacks) =
                if new { ("operator new", "operator delete") } else { ("operator delete", "operator new") };
            cx.report(at, format!("`{has}` is defined without `{lacks}`"))
                .note("define both in the same class or scope")
                .emit();
        }
    }
}
