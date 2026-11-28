use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{IMPORT_CLAUSE, IMPORT_DECL, NAMED_IMPORTS, STRING};

use super::info;
use crate::syntax::string_constant;

/// `import _ from "lodash"` pulls the whole library into the bundle, since bundlers cannot
/// drop the functions that a default or namespace import might reach. Importing the
/// functions used, from `lodash-es` or per-method paths, keeps bundles small.
///
/// Reported are default and namespace imports, and `require` calls, of `lodash` and
/// `underscore`.
pub(crate) struct WholeLibraryImport(RuleInfo);

impl WholeLibraryImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "whole-library-import",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "all of Lodash or Underscore is imported where single functions would do",
        ))
    }
}

impl Default for WholeLibraryImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WholeLibraryImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("lodash") && !text.contains("underscore") {
            return;
        }
        for import in cx.nodes_of(IMPORT_DECL) {
            let Some(source) = import.child_tokens().find(|t| t.kind() == STRING) else { continue };
            let source = crate::syntax::string_value(source.text()).unwrap_or_default();
            if source != "lodash" && source != "underscore" {
                continue;
            }
            let Some(clause) = import.child(IMPORT_CLAUSE) else { continue };
            if clause.children().all(|c| c.kind() == NAMED_IMPORTS)
                || import.child_token(tx0_ts::kind::TYPE_KW).is_some()
            {
                continue;
            }
            cx.report(import, format!("this imports all of `{source}` into the bundle")).emit();
        }
        for call in cx.nodes_of(tx0_ts::kind::CALL_EXPR) {
            if crate::syntax::callee(call).is_some_and(|c| c.text() == b"require") {
                let arg = crate::syntax::arguments(call).first().and_then(|a| string_constant(*a));
                if let Some(source) = arg.filter(|s| s == "lodash" || s == "underscore") {
                    cx.report(call, format!("this imports all of `{source}` into the bundle")).emit();
                }
            }
        }
    }
}
