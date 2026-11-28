use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, IDENT, LOCAL_DECL, NAME, NAME_REF, RETURN_STMT, USING_KW, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use crate::syntax::unparen;

use super::info;

/// `var result = Compute(); return result;` names a value only to return it on the next
/// line. `return Compute();` says the same; the name adds something only when it explains a
/// value that is not obvious, which the rule cannot judge, so it is in the `all` tier.
pub(crate) struct ReturnOfFreshLocal(RuleInfo);

impl ReturnOfFreshLocal {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-of-fresh-local",
            Tier::All,
            Level::Warning,
            &["style"],
            "a local variable is declared and returned right away, without being used in between",
        ))
    }
}

impl Default for ReturnOfFreshLocal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnOfFreshLocal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK) {
            let stmts: Vec<_> = block.children().collect();
            for pair in stmts.windows(2) {
                let [decl, ret] = pair else { continue };
                if decl.kind() != LOCAL_DECL
                    || ret.kind() != RETURN_STMT
                    || decl.child_tokens().any(|t| t.kind() == USING_KW)
                {
                    continue;
                }
                let mut declarators = decl.children().filter(|d| d.kind() == VAR_DECLARATOR);
                let (Some(declarator), None) = (declarators.next(), declarators.next()) else { continue };
                let Some(name) = declarator.child(NAME) else { continue };
                if declarator.children().filter(|c| c.kind() != NAME).count() == 0 {
                    continue;
                }
                let returned = ret
                    .first_child()
                    .map(unparen)
                    .filter(|v| v.kind() == NAME_REF)
                    .and_then(|v| v.child_token(IDENT));
                if returned.is_some_and(|t| t.text() == name.text()) {
                    let shown = String::from_utf8_lossy(name.text()).into_owned();
                    cx.report(*decl, format!("`{shown}` is returned right after it is declared")).emit();
                }
            }
        }
    }
}
