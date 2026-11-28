use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::{MODIFIERS, PROPERTY_DECL, VAR_KW};
use tx0_rule::{Context, Rule};

use super::info;

/// `var $name;` is the PHP 4 way to declare a property and means `public`. Writing the
/// visibility says it plainly; the fix writes `public`.
pub(crate) struct VarProperty(RuleInfo);

impl VarProperty {
    pub(crate) fn new() -> Self {
        Self(info(
            "var-property",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a property is declared with `var` instead of a visibility",
        ))
    }
}

impl Rule for VarProperty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(PROPERTY_DECL)
            .filter_map(|p| {
                p.child(MODIFIERS)?.child_tokens().find(|t| t.kind() == VAR_KW).map(|t| (p, t.text_range()))
            })
            .collect();
        for (node, range) in found {
            let edit = Edit { span: Span::new(range.start, range.end), replacement: "public".to_owned() };
            cx.report(node, "this property is declared with `var`")
                .note("`var` means `public`; write the visibility")
                .fix(Applicability::Safe, "replace `var` with `public`", vec![edit])
                .emit();
        }
    }
}
