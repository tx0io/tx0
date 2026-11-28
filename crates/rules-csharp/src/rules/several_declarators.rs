use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{FIELD_DECL, FOR_STMT, LOCAL_DECL, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use super::info;

/// `int width, height;` declares two variables in one statement. Separate declarations are
/// easier to read, to comment and to change one at a time. The header of a `for` loop is
/// left alone.
pub(crate) struct SeveralDeclarators(RuleInfo);

impl SeveralDeclarators {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-declarators",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "one declaration introduces several fields or local variables",
        ))
    }
}

impl Default for SeveralDeclarators {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralDeclarators {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [FIELD_DECL, LOCAL_DECL] {
            for decl in cx.nodes_of(kind) {
                if decl.parent().is_some_and(|p| p.kind() == FOR_STMT) {
                    continue;
                }
                let mut declarators = decl.children().filter(|c| c.kind() == VAR_DECLARATOR);
                let (Some(_), Some(second)) = (declarators.next(), declarators.next()) else { continue };
                cx.report(second, "this declaration declares several variables").emit();
            }
        }
    }
}
