use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXEC_STMT, OBJECT_NAME};

use super::info;
use crate::syntax::last_part;

/// `sp_OACreate` and the other OLE Automation procedures, and the registry procedures such
/// as `xp_regwrite`, let T-SQL drive COM objects and the Windows registry with the server's
/// rights, a common way from SQL injection to the operating system.
pub(crate) struct AutomationProcedure(RuleInfo);

impl AutomationProcedure {
    pub(crate) fn new() -> Self {
        Self(info(
            "automation-procedure",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-250"],
            "T-SQL calls OLE Automation or registry procedures, which act with the server's rights",
        ))
    }
}

impl Default for AutomationProcedure {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AutomationProcedure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for exec in cx.nodes_of(EXEC_STMT) {
            let Some(name) = exec.child(OBJECT_NAME).and_then(last_part) else { continue };
            if name.starts_with("sp_oa") || name.starts_with("xp_reg") {
                super::report(cx, exec, format!("`{name}` acts on the system with the server's rights"))
                    .emit();
            }
        }
    }
}
