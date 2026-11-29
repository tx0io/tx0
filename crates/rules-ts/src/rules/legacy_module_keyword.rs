use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{MODULE_DECL, MODULE_KW, NAME};

use super::info;
use crate::syntax::{recovered, token_span};

/// `module Shapes { ... }`: before ES modules, TypeScript called namespaces modules. The
/// keyword now reads as if it declared an ES module, which it does not, and newer
/// TypeScript versions report it as deprecated. `namespace Shapes` means the same.
///
/// Declarations of external modules, as `declare module "lib" { ... }`, are left alone. The
/// fix replaces the keyword with `namespace` and is safe.
pub(crate) struct LegacyModuleKeyword(RuleInfo);

impl LegacyModuleKeyword {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-module-keyword",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "a namespace is declared with the old keyword `module`",
        ))
    }
}

impl Default for LegacyModuleKeyword {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyModuleKeyword {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[MODULE_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(MODULE_DECL) {
            let Some(keyword) = decl.child_token(MODULE_KW) else { continue };
            if decl.child(NAME).is_none() || recovered(decl) {
                continue;
            }
            let span = token_span(keyword);
            cx.report_span(
                span,
                crate::symbol(decl),
                "`module` here declares a namespace; write `namespace`",
            )
            .fix(
                Applicability::Safe,
                "use `namespace`",
                vec![Edit { span, replacement: "namespace".to_owned() }],
            )
            .emit();
        }
    }
}
