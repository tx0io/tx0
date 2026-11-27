use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_TYPE, METHOD_DECL, PUBLIC_KW, THROWS_CLAUSE};

/// Each checked exception in a `throws` clause is a case every caller must catch or pass
/// on. Several of them make a method costly to call; wrapping them in one exception of the
/// method's own level keeps the contract short.
///
/// Reported is a public method whose `throws` clause names at least two types, none of
/// which is a well-known unchecked exception or ends in `RuntimeException` or `Error`.
pub(crate) struct SeveralCheckedExceptions(RuleInfo);

impl SeveralCheckedExceptions {
    pub(crate) fn new() -> Self {
        Self(info(
            "wide-checked-throws",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a public method declares more than one checked exception, so every caller has to handle each",
        ))
    }
}

impl Default for SeveralCheckedExceptions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralCheckedExceptions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let unchecked = [
            "IllegalArgumentException",
            "IllegalStateException",
            "NullPointerException",
            "UnsupportedOperationException",
            "IndexOutOfBoundsException",
            "ArithmeticException",
            "ClassCastException",
            "NumberFormatException",
            "ConcurrentModificationException",
            "NoSuchElementException",
            "SecurityException",
            "DateTimeException",
            "UncheckedIOException",
            "ArrayIndexOutOfBoundsException",
        ];
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !crate::decl::has_modifier(method, PUBLIC_KW) || crate::decl::annotated(method, "Override") {
                continue;
            }
            let Some(throws) = method.child(THROWS_CLAUSE) else { continue };
            let types: Vec<_> = throws.children().filter(|t| t.kind() == CLASS_TYPE).collect();
            if types.len() < 2 {
                continue;
            }
            let all_checked = types.iter().all(|t| {
                let name = crate::decl::simple_name(*t)
                    .map(|n| String::from_utf8_lossy(n).into_owned())
                    .unwrap_or_default();
                !unchecked.contains(&name.as_str())
                    && !name.ends_with("RuntimeException")
                    && !name.ends_with("Error")
            });
            if all_checked {
                found.push(throws);
            }
        }
        for throws in found {
            cx.report(throws, "this method declares several checked exceptions").emit();
        }
    }
}
