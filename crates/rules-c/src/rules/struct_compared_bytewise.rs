use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::types::{Base, type_of};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `memcmp(&a, &b, sizeof a)` on structs: the bytes of padding between fields have
/// unspecified values, so two structs with equal fields can compare unequal. Comparing
/// field by field is reliable.
///
/// One of the two must be a variable or the address of one whose type is a struct the file
/// defines.
pub(crate) struct StructComparedBytewise(RuleInfo);

impl StructComparedBytewise {
    pub(crate) fn new() -> Self {
        Self(info(
            "struct-compared-bytewise",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two structs are compared with `memcmp`, which also compares the padding between their fields",
        ))
    }
}

impl Default for StructComparedBytewise {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StructComparedBytewise {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"memcmp") {
            return;
        }
        for call in Calls::named(cx, &[b"memcmp"]) {
            let Some(args) = call.arguments() else { continue };
            if args.len() != 3 || !as_written(&scopes, call.node) {
                continue;
            }
            let structs = args[..2].iter().any(|a| {
                type_of(&scopes, *a).and_then(|t| t.pointee()).is_some_and(|t| {
                    t.derived.is_empty()
                        && matches!(t.base, Base::Record(Some(def)) if def.kind() == tx0_c::kind::STRUCT_SPEC)
                })
            });
            if !structs {
                continue;
            }
            cx.report(call.node, "`memcmp` compares the padding of these structs as well as their fields")
                .emit();
        }
    }
}
