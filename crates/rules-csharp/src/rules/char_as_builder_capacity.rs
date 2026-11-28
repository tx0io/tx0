use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG_LIST, CHAR_LITERAL, LITERAL, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use crate::syntax::one_line;
use crate::types::{type_child, type_text};

use super::info;

/// `StringBuilder` has no constructor that takes a `char`; `new StringBuilder('[')` converts
/// the character to its code, 91, and creates an empty builder with that capacity. Passing a
/// string, `new StringBuilder("[")`, starts the builder with the text.
pub(crate) struct CharAsBuilderCapacity(RuleInfo);

impl CharAsBuilderCapacity {
    pub(crate) fn new() -> Self {
        Self(info(
            "char-as-builder-capacity",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `StringBuilder` is created with a `char`, which is taken as its capacity and not as its text",
        ))
    }
}

impl Default for CharAsBuilderCapacity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharAsBuilderCapacity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["StringBuilder"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            let Some(ty) = type_child(new).map(type_text) else { continue };
            if ty != "StringBuilder" && ty != "System.Text.StringBuilder" {
                continue;
            }
            let Some(args) = new.child(ARG_LIST) else { continue };
            let mut values = args.children().filter_map(tx0_syntax::SyntaxNode::first_child);
            let (Some(first), None) = (values.next(), values.next()) else { continue };
            if first.kind() == LITERAL && first.first_token().is_some_and(|t| t.kind() == CHAR_LITERAL) {
                let shown = one_line(cx, first);
                cx.report(new, format!("`{shown}` is taken as the capacity of the builder, not as its text"))
                    .note("pass a string instead")
                    .emit();
            }
        }
    }
}
