use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ARRAY_TYPE, PRIMITIVE_TYPE};

use super::support::calls_named;
use crate::scope::Scopes;

/// `Stream.of(T...)` spreads an array of objects into elements, but an `int[]` is a single
/// object: `Stream.of(numbers)` is a `Stream<int[]>` with one element. `Arrays.stream` or
/// `IntStream.of` stream the numbers.
///
/// Reported is `Stream.of` with one argument, a variable declared as an array of a
/// primitive type.
pub(crate) struct StreamOfPrimitiveArray(RuleInfo);

impl StreamOfPrimitiveArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "primitive-array-stream-of",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`Stream.of` is given an array of a primitive type, so it makes a stream of one element, the array",
        ))
    }
}

impl Default for StreamOfPrimitiveArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StreamOfPrimitiveArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["of"]) {
            if call.arg_count() != 1 || call.receiver.is_none_or(|r| r.text() != b"Stream") {
                continue;
            }
            let Some(var) = call.arguments().next().and_then(|a| scopes.variable_of(a)) else { continue };
            let Some(ty) = var.ty else { continue };
            let primitive_array =
                (ty.kind() == ARRAY_TYPE && ty.child(PRIMITIVE_TYPE).is_some() && !var.array)
                    || (ty.kind() == PRIMITIVE_TYPE && var.array);
            if primitive_array {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this makes a stream of one element, the primitive array").emit();
        }
    }
}
