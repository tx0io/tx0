use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{EXPORT_DECL, IMPORT_CLAUSE, IMPORT_DECL, NAMED_EXPORTS, NAMED_IMPORTS, STRING, TYPE_KW};

use super::{info, shape};

/// `import {} from "./setup"` lists no names, so it only runs the module for its side
/// effects, which `import "./setup"` says plainly; `export {} from "./x"` does nothing at
/// all. Both are usually what is left after the last name was removed.
///
/// `export {}` without a source, which TypeScript files use to mark themselves as modules,
/// and `import type {} from`, which brings in type declarations without running the
/// module, are left alone.
pub(crate) struct EmptyImportList(RuleInfo);

impl EmptyImportList {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-import-list",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an import or re-export declaration lists no names",
        ))
    }
}

impl Default for EmptyImportList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyImportList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IMPORT_DECL, EXPORT_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(IMPORT_DECL) {
            let Some(clause) = decl.child(IMPORT_CLAUSE) else { continue };
            // `import type {} from` loads type declarations without running the module.
            if decl.child_token(TYPE_KW).is_some() {
                continue;
            }
            let only_empty = clause.children().count() == 1 && clause.child(NAMED_IMPORTS).is_some_and(empty);
            if only_empty && clause.child_tokens().next().is_none() {
                report(cx, decl, "this import lists no names; write `import \"...\"` to run the module");
            }
        }
        for decl in cx.nodes_of(EXPORT_DECL) {
            if decl.child_token(STRING).is_some() && decl.child(NAMED_EXPORTS).is_some_and(empty) {
                report(cx, decl, "this re-export lists no names and does nothing");
            }
        }
    }
}

fn empty(list: SyntaxNode<'_>) -> bool {
    list.first_child().is_none()
}

fn report(cx: &mut Context<'_>, decl: SyntaxNode<'_>, message: &str) {
    let Some(keyword) = decl.first_token() else { return };
    cx.report_span(shape::span_of(keyword), crate::symbol(decl), message).emit();
}
