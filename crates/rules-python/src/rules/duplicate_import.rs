use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, IMPORT_ALIAS, IMPORT_FROM_STMT, IMPORT_STMT, MODULE};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// A second import of the same name in the same block does nothing new; it is usually left
/// over from merging two edits. Compared are the imports that are direct statements of the
/// same module body, function body or class body, by the module and the name they bind.
/// Imports in `if`, `try` and other blocks, which often choose between alternatives, are not
/// compared.
pub(crate) struct DuplicateImport(RuleInfo);

impl DuplicateImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-import",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the same module or name is imported twice in one scope",
        ))
    }
}

impl Default for DuplicateImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // The bodies that hold two imports or more, found from the imports.
        let mut parents: Vec<SyntaxNode<'_>> = cx
            .nodes_of(IMPORT_STMT)
            .chain(cx.nodes_of(IMPORT_FROM_STMT))
            .filter_map(SyntaxNode::parent)
            .collect();
        parents.sort_unstable_by_key(|p| p.id());
        let mut bodies: Vec<SyntaxNode<'_>> =
            parents.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0]).collect();
        bodies.dedup();
        bodies.retain(|b| {
            b.kind() == MODULE
                || b.parent().is_some_and(|p| {
                    p.kind() == tx0_python::kind::FUNCTION_DEF || p.kind() == tx0_python::kind::CLASS_DEF
                })
        });
        for body in bodies {
            if body.kind() != MODULE && body.kind() != BLOCK {
                continue;
            }
            if body
                .children()
                .filter(|s| s.kind() == IMPORT_STMT || s.kind() == IMPORT_FROM_STMT)
                .nth(1)
                .is_none()
            {
                continue;
            }
            let mut seen: Vec<String> = Vec::new();
            for stmt in body.children().filter(|s| s.kind() == IMPORT_STMT || s.kind() == IMPORT_FROM_STMT) {
                let module = if stmt.kind() == IMPORT_FROM_STMT {
                    stmt.children()
                        .find(|c| c.kind() == tx0_python::kind::DOTTED_NAME)
                        .map_or(String::new(), |m| m.text().iter().map(|&b| b as char).collect())
                } else {
                    String::new()
                };
                for alias in stmt.children().filter(|a| a.kind() == IMPORT_ALIAS) {
                    let key = format!(
                        "{module}:{}",
                        String::from_utf8_lossy(alias.text())
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                    if seen.contains(&key) {
                        let text = String::from_utf8_lossy(alias.text()).into_owned();
                        cx.report(alias, format!("`{text}` is imported a second time")).emit();
                    } else {
                        seen.push(key);
                    }
                }
            }
        }
    }
}
