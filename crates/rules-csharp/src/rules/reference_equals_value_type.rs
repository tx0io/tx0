use crate::syntax::{Call, calls_named};
use crate::types::type_of;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `object.ReferenceEquals` compares references. A value of a struct, an `int` or a `bool`
/// passed to it is boxed into a fresh object for the call, so two such arguments are never the
/// same reference, even when the values are equal. The rule reports a call where an argument
/// is a numeric, `bool` or `char` literal, or a variable whose declared type is one of the
/// built-in value types or `DateTime`, `TimeSpan` or `Guid`.
pub(crate) struct ReferenceEqualsValueType(RuleInfo);

impl ReferenceEqualsValueType {
    pub(crate) fn new() -> Self {
        Self(info(
            "reference-equals-value-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`ReferenceEquals` is given a value type, which is boxed into a new object, so the result is always false",
        ))
    }
}

impl Default for ReferenceEqualsValueType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReferenceEqualsValueType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["ReferenceEquals"]) {
            if !(call.receiver.is_none() || call.receiver_is(&["object", "Object", "System.Object"]))
                || call.arg_count() != 2
            {
                continue;
            }
            let Some(ty) = call.arguments().filter_map(type_of).find(|t| VALUE_TYPES.contains(&t.as_str()))
            else {
                continue;
            };
            report(cx, &call, &ty);
        }
    }
}

const VALUE_TYPES: [&str; 20] = [
    "int",
    "uint",
    "long",
    "ulong",
    "short",
    "ushort",
    "byte",
    "sbyte",
    "char",
    "bool",
    "float",
    "double",
    "decimal",
    "nint",
    "nuint",
    "DateTime",
    "DateTimeOffset",
    "TimeSpan",
    "Guid",
    "Int32",
];

fn report(cx: &mut Context<'_>, call: &Call<'_>, ty: &str) {
    cx.report(
        call.node,
        format!("`ReferenceEquals` is given a `{ty}`, which is boxed and never the same reference"),
    )
    .note("compare the values with `==` or `Equals`")
    .emit();
}
