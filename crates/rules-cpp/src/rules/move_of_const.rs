use crate::cxx::{const_object, std_calls};
use crate::facts::name_of;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Moving needs a non-const rvalue; `std::move` of a `const` object yields a `const` rvalue that
/// binds to the copy constructor or copy assignment. The call reads as a move and copies.
pub(crate) struct MoveOfConst(RuleInfo);

impl MoveOfConst {
    pub(crate) fn new() -> Self {
        Self(info(
            "move-of-const",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "`std::move` is applied to a `const` object, which cannot be moved from and is copied instead",
        ))
    }
}

impl Default for MoveOfConst {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MoveOfConst {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("move") {
            return;
        }
        let scopes = Scopes::of(cx);
        for (call, _) in std_calls(cx, &["move"]) {
            let Some(arguments) = call.arguments() else { continue };
            let [moved] = arguments.as_slice() else { continue };
            let Some(decl) = scopes.decl_of(*moved) else { continue };
            let rvalue = decl.declarator.is_some_and(|d| d.child_token(tx0_cpp::kind::AMP2).is_some());
            if !decl.is_object() || !decl.certain() || !const_object(&decl) || rvalue {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(call.call, format!("`{name}` is `const`, so `std::move` copies it"))
                .note("drop `const` from the variable if it is to be moved, or drop `std::move`")
                .emit();
        }
    }
}
