use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// The `equals` and `hashCode` that a data class generates compare an array property by
/// reference, so two instances with equal contents are not equal. A `List`, or `equals` and
/// `hashCode` written with `contentEquals` and `contentHashCode`, compares the elements.
pub(crate) struct DataClassArray(RuleInfo);

impl DataClassArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "data-class-array-property",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a data class has an array property, which its `equals` and `hashCode` compare by identity",
        ))
    }
}

impl Default for DataClassArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DataClassArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(CLASS_DECL) {
            if !has_modifier(decl, DATA_KW) {
                continue;
            }
            let overrides = decl
                .child(CLASS_BODY)
                .is_some_and(|b| b.children().any(|c| c.kind() == FUN_DECL && name_of(c) == Some("equals")));
            if overrides {
                continue;
            }
            for param in params(decl) {
                if param.child_token(VAL_KW).is_none() && param.child_token(VAR_KW).is_none() {
                    continue;
                }
                let Some(ty) = declared_type(param) else { continue };
                let Some(name) = type_name(ty) else { continue };
                if name != "Array" && !(name.ends_with("Array") && name.len() > 5 && ARRAYS.contains(&name)) {
                    continue;
                }
                let Some(at) = param.child(NAME) else { continue };
                cx.report(at, format!("the generated `equals` compares the array `{}` by identity", text(at)))
                    .note("use a `List`, or override `equals` and `hashCode` with `contentEquals` and `contentHashCode`")
                    .emit();
            }
        }
    }
}

const ARRAYS: &[&str] = &[
    "IntArray",
    "LongArray",
    "ByteArray",
    "CharArray",
    "ShortArray",
    "FloatArray",
    "DoubleArray",
    "BooleanArray",
];
