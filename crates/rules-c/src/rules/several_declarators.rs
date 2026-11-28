use tx0_c::kind::{DECLARATION, FOR_STMT, INIT_DECLARATOR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `int width, height = 0, *cells;`: several declarators share the specifiers but not the
/// pointers or the initializers, and a reader has to work out which name gets which.
/// The head of a `for` loop is left alone.
pub(crate) struct SeveralDeclarators(RuleInfo);

impl SeveralDeclarators {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-declarators",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "one declaration declares several names",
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
        let found: Vec<_> = cx
            .nodes_of(DECLARATION)
            .filter(|d| d.parent().is_none_or(|p| p.kind() != FOR_STMT))
            .filter(|d| d.children().filter(|c| c.kind() == INIT_DECLARATOR).nth(1).is_some())
            .collect();
        for declaration in found {
            if crate::syntax::recovered(declaration) || crate::syntax::has_directive(declaration) {
                continue;
            }
            let count = declaration.children().filter(|c| c.kind() == INIT_DECLARATOR).count();
            let Some(second) = declaration.children().filter(|c| c.kind() == INIT_DECLARATOR).nth(1) else {
                continue;
            };
            cx.report(second, format!("this declaration declares {count} names")).emit();
        }
    }
}
