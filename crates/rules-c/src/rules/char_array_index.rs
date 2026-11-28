use tx0_c::kind::INDEX_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::types::{int_width, type_of};

/// `table[c]` with `char c`: whether a plain `char` is signed depends on the compiler,
/// and where it is, characters above 127 give negative indices that read before the array.
/// Converting to `unsigned char` first makes the index the same everywhere.
///
/// The index must be a variable declared as plain `char`, and the indexed value an array
/// or pointer as the file shows it.
pub(crate) struct CharArrayIndex(RuleInfo);

impl CharArrayIndex {
    pub(crate) fn new() -> Self {
        Self(info(
            "char-array-index",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-129"],
            "an array is indexed with a plain `char`, which is negative for some characters where `char` is signed",
        ))
    }
}

impl Default for CharArrayIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharArrayIndex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INDEX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(INDEX_EXPR) {
            let mut children = expr.children();
            let (Some(base), Some(index)) = (children.next(), children.next()) else { continue };
            let Some(decl) = scopes.decl_of(index) else { continue };
            if !int_width(&decl).is_some_and(|w| w.plain_char) {
                continue;
            }
            if !type_of(&scopes, base).is_some_and(|t| t.is_array() || t.is_pointer())
                || !as_written(&scopes, expr)
            {
                continue;
            }
            let name = super::parts::text(decl.name);
            cx.report(
                index,
                format!("`{name}` is a plain `char`, which is a negative index for some characters"),
            )
            .note("convert it to `unsigned char` first")
            .emit();
        }
    }
}
