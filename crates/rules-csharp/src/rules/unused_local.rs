use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BLOCK, FOR_STMT, GLOBAL_STMT, LOCAL_DECL, NAME, NAME_REF, SWITCH_SECTION, USING_KW, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};

use super::info;

/// A local variable that nothing reads or writes after its declaration is dead: either its
/// use was forgotten, or the declaration is left over from an edit. Its initializer may still
/// be needed for its effect, in which case the call can stand alone or be assigned to `_`.
/// `using` declarations, which matter for their disposal, are left alone.
pub(crate) struct UnusedLocal(RuleInfo);

impl UnusedLocal {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-local",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a local variable is declared and never used afterwards",
        ))
    }
}

impl Default for UnusedLocal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLocal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(LOCAL_DECL) {
            let Some(scope) = decl.parent().filter(|p| p.kind() == BLOCK || p.kind() == SWITCH_SECTION)
            else {
                continue;
            };
            if decl.child_tokens().any(|t| t.kind() == USING_KW)
                || decl.parent().is_some_and(|p| p.kind() == FOR_STMT || p.kind() == GLOBAL_STMT)
            {
                continue;
            }
            for declarator in decl.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let Some(name) = declarator.child(NAME) else { continue };
                if name.text() == b"_" {
                    continue;
                }
                let used = scope.descendants().any(|n| {
                    n.kind() == NAME_REF
                        && n.text() == name.text()
                        && n.text_range().start > name.text_range().start
                });
                if !used {
                    let shown = String::from_utf8_lossy(name.text()).into_owned();
                    cx.report(name, format!("`{shown}` is never used")).emit();
                }
            }
        }
    }
}
