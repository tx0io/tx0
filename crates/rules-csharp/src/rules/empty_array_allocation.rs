use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARRAY_CREATION, BRACKETED_ARG_LIST, INITIALIZER_EXPR, RANK_SPEC};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};

use super::info;
use crate::types::{type_child, type_text};

/// `new int[0]` allocates a new empty array each time it runs; `Array.Empty<int>()` returns
/// one shared instance, since an empty array cannot change.
pub(crate) struct EmptyArrayAllocation(RuleInfo);

impl EmptyArrayAllocation {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-array-allocation",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an empty array is allocated where `Array.Empty` would reuse one",
        ))
    }
}

impl Default for EmptyArrayAllocation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyArrayAllocation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let uses_system = cx.text_has("using System;") || cx.text_has("global using System;");
        for creation in cx.nodes_of(ARRAY_CREATION) {
            let Some(args) = creation.child(BRACKETED_ARG_LIST) else { continue };
            let sizes: Vec<_> = args.children().filter_map(tx0_syntax::SyntaxNode::first_child).collect();
            if matches!(sizes.as_slice(), [s] if s.text() == b"0")
                && creation.child(INITIALIZER_EXPR).is_none()
                && creation.child(RANK_SPEC).is_none()
            {
                let ty = type_child(creation).map(type_text).unwrap_or_default();
                let element = ty.strip_suffix("[]").unwrap_or(&ty).to_owned();
                let class = if uses_system { "Array" } else { "System.Array" };
                let replacement = format!("{class}.Empty<{element}>()");
                cx.report(creation, format!("an empty `{ty}` array is allocated"))
                    .note("use `Array.Empty`")
                    .fix(Applicability::Unsafe, "use `Array.Empty`", vec![replace(creation, replacement)])
                    .emit();
            }
        }
    }
}
