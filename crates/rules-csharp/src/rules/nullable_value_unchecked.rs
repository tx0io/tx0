use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{MEMBER_ACCESS, NAME_REF};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_body, mentions};
use crate::types::type_of;

use super::info;

/// `x.Value` on an empty `int?` throws `InvalidOperationException`. A method that reads it
/// without ever looking at `HasValue`, comparing `x` with `null`, using `??`,
/// `GetValueOrDefault`, a pattern on `x` or any other use of `x` that might test it, relies
/// on the value always being there, which
/// is what the type says it may not be. The rule looks at variables declared as nullable
/// built-in value types, `DateTime?`, `TimeSpan?` and `Guid?`.
pub(crate) struct NullableValueUnchecked(RuleInfo);

impl NullableValueUnchecked {
    pub(crate) fn new() -> Self {
        Self(info(
            "nullable-value-unchecked",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`.Value` is read from a nullable value that the method never tests for a value",
        ))
    }
}

impl Default for NullableValueUnchecked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullableValueUnchecked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &[".Value"]) {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            if access.child_tokens().last().is_none_or(|t| t.text() != b"Value") {
                continue;
            }
            let Some(target) = access.first_child().filter(|t| t.kind() == NAME_REF) else { continue };
            let Some(ty) = type_of(target) else { continue };
            let Some(inner) = ty.strip_suffix('?') else { continue };
            if !VALUE_TYPES.contains(&inner) {
                continue;
            }
            let Some(body) = enclosing_body(access) else { continue };
            let name = target.text();
            // Any use of the name other than reading `.Value` may be a test, such as a helper call.
            let tested = body.descendants().filter(|n| n.kind() == NAME_REF && n.text() == name).any(|n| {
                !n.parent().is_some_and(|p| {
                    p.kind() == MEMBER_ACCESS && p.child_tokens().last().is_some_and(|t| t.text() == b"Value")
                })
            }) || !mentions(body, name);
            if !tested {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(access, format!("`{shown}.Value` is read without testing `{shown}` for a value"))
                    .emit();
            }
        }
    }
}

const VALUE_TYPES: [&str; 13] = [
    "int",
    "long",
    "short",
    "byte",
    "bool",
    "double",
    "float",
    "decimal",
    "char",
    "DateTime",
    "TimeSpan",
    "Guid",
    "DateTimeOffset",
];
