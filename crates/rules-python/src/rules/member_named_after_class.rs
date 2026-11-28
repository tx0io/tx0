use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{BLOCK, CLASS_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::naming::member_names;

use super::info;

/// In `class Item:` a member named `item` makes `item.item` read like a mistake and hides what
/// the member holds. Compared without regard to case are the methods and the names assigned
/// in the class body; `__init__` and other special methods are not affected, and neither are stubs, whose names are those of the code
/// they describe.
pub(crate) struct MemberNamedAfterClass(RuleInfo);

impl MemberNamedAfterClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "member-named-after-class",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method or attribute of a class has the class's own name",
        ))
    }
}

impl Default for MemberNamedAfterClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemberNamedAfterClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            let (Some(body), Some(class_name)) = (class.child(BLOCK), class.child_token(IDENT)) else {
                continue;
            };
            for name in member_names(body) {
                if !name.text().eq_ignore_ascii_case(class_name.text()) {
                    continue;
                }
                let text = String::from_utf8_lossy(name.text()).into_owned();
                let range = name.text_range();
                cx.report_span(
                    Span::new(range.start, range.end),
                    crate::symbol(class),
                    format!("the member `{text}` repeats the name of its class"),
                )
                .emit();
            }
        }
    }
}
