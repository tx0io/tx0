use tx0_cpp::kind::{CLASS_SPEC, VIRT_SPECIFIER, VIRTUAL_KW};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::class_members;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `override` and `final` apply only to virtual functions and already say that the function
/// is one. The fix removes `virtual`.
pub(crate) struct VirtualWithOverride(RuleInfo);

impl VirtualWithOverride {
    pub(crate) fn new() -> Self {
        Self(info(
            "virtual-with-override",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a member function says both `virtual` and `override` or `final`, and `virtual` adds nothing",
        ))
    }
}

impl Default for VirtualWithOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VirtualWithOverride {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("virtual") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            for member in class_members(class) {
                let Some(function) = member.function else { continue };
                if function.child(VIRT_SPECIFIER).is_none() {
                    continue;
                }
                let Some(keyword) = member.specifiers.and_then(|s| s.child_token(VIRTUAL_KW)) else {
                    continue;
                };
                let Some(next) = keyword.next_token() else { continue };
                let end = next.text_range().start;
                cx.report(keyword.parent(), "`virtual` is redundant next to `override` or `final`")
                    .fix(
                        Applicability::Safe,
                        "remove `virtual`",
                        vec![Edit {
                            span: Span::new(keyword.text_range().start, end),
                            replacement: String::new(),
                        }],
                    )
                    .emit();
            }
        }
    }
}
