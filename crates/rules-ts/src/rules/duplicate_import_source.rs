use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{IMPORT_CLAUSE, IMPORT_DECL, NAMESPACE_IMPORT, SOURCE_FILE, STRING, TYPE_KW};

use super::info;
use crate::syntax::string_value;

/// Two import declarations that read the same module split what the file uses from it
/// over two places, and invite adding a third. One declaration lists it all.
///
/// A declaration is reported when an earlier one in the file imports from the same module
/// string and the two could be merged: both import values or both only types with `import
/// type`, and neither is a namespace import, which other names cannot join. Imports for
/// side effects only, without names, and those inside `declare module` are left alone.
pub(crate) struct DuplicateImportSource(RuleInfo);

impl DuplicateImportSource {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-import-source",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "two import declarations read the same module",
        ))
    }
}

impl Default for DuplicateImportSource {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(PartialEq, Eq)]
struct Key {
    module: String,
    type_only: bool,
    namespace: bool,
}

impl Rule for DuplicateImportSource {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IMPORT_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut seen: Vec<Key> = Vec::new();
        for decl in cx.nodes_of(IMPORT_DECL) {
            // Imports inside `declare module` blocks belong to those blocks.
            if decl.parent().is_none_or(|p| p.kind() != SOURCE_FILE) {
                continue;
            }
            let Some(key) = key(decl) else { continue };
            let mergeable = !key.namespace
                && seen
                    .iter()
                    .any(|k| k.module == key.module && k.type_only == key.type_only && !k.namespace);
            if mergeable {
                let Some(source) = decl.child_token(STRING) else { continue };
                let range = source.text_range();
                let message = format!("`{}` is already imported above; merge the two imports", key.module);
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(decl),
                    message,
                )
                .emit();
            }
            seen.push(key);
        }
    }
}

fn key(decl: SyntaxNode<'_>) -> Option<Key> {
    let clause = decl.child(IMPORT_CLAUSE)?;
    let module = string_value(decl.child_token(STRING)?.text())?;
    let type_only = decl.child_token(TYPE_KW).is_some();
    Some(Key { module, type_only, namespace: clause.child(NAMESPACE_IMPORT).is_some() })
}
