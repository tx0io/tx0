use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, BLOCK, CLASS_DEF, FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::defs::decorator_names;
use crate::metrics::name_span;

use super::info;

/// Python does not derive the missing comparisons from the ones a class defines: with only
/// `__lt__`, `a <= b` raises `TypeError` unless the other operand handles it. Defining all
/// four, or decorating the class with `functools.total_ordering`, which fills in the rest,
/// makes every comparison work. Classes with bases, which may define the others, are not
/// checked.
pub(crate) struct IncompleteOrdering(RuleInfo);

impl IncompleteOrdering {
    pub(crate) fn new() -> Self {
        Self(info(
            "incomplete-ordering",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a class defines some of `__lt__`, `__le__`, `__gt__` and `__ge__` but not all, and is not marked `total_ordering`",
        ))
    }
}

impl Default for IncompleteOrdering {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncompleteOrdering {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DEF) {
            if decorator_names(class).any(|d| d == b"total_ordering" || d == b"dataclass") {
                continue;
            }
            if class.child(ARG_LIST).is_some_and(|a| a.children().any(|b| b.text() != b"object")) {
                continue;
            }
            let Some(body) = class.child(BLOCK) else { continue };
            let names: Vec<&[u8]> = body
                .children()
                .filter(|s| s.kind() == FUNCTION_DEF)
                .filter_map(|s| s.child_token(IDENT))
                .map(tx0_syntax::SyntaxToken::text)
                .collect();
            let all = [&b"__lt__"[..], b"__le__", b"__gt__", b"__ge__"];
            let defined: Vec<&str> = all
                .iter()
                .filter(|n| names.contains(n))
                .map(|n| std::str::from_utf8(n).unwrap_or(""))
                .collect();
            if defined.is_empty() || defined.len() == all.len() {
                continue;
            }
            let span = name_span(class);
            let list = defined.iter().map(|d| format!("`{d}`")).collect::<Vec<_>>().join(", ");
            cx.report_span(
                span,
                crate::symbol(class),
                format!("this class defines only {list} of the four ordering methods"),
            )
            .emit();
        }
    }
}
