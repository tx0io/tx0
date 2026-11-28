use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{
    CLASS_BODY, FUNCTION_DECL, METHOD, METHOD_SIGNATURE, MODULE_BLOCK, NAME, OBJECT_TYPE, SOURCE_FILE,
};

use super::info;

/// Overloads describe one function. Spread over a class or module with other members in
/// between, readers miss some of the signatures, and TypeScript requires the
/// implementation to follow the signatures directly.
///
/// Reported are overload signatures and implementations of the same name that are
/// separated by other declarations, in classes, interfaces and modules.
pub(crate) struct ScatteredOverloads(RuleInfo);

impl ScatteredOverloads {
    pub(crate) fn new() -> Self {
        Self(info(
            "scattered-overloads",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the overload signatures of a function or method are not next to each other",
        ))
    }
}

impl Default for ScatteredOverloads {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ScatteredOverloads {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::syntax::flow_file(cx.text())
            || [".js", ".jsx", ".mjs", ".cjs"].iter().any(|e| cx.path().ends_with(e))
        {
            return;
        }
        let containers: Vec<_> = cx
            .nodes_of(CLASS_BODY)
            .chain(cx.nodes_of(OBJECT_TYPE))
            .chain(cx.nodes_of(MODULE_BLOCK))
            .chain(std::iter::once(cx.tree().root()).filter(|r| r.kind() == SOURCE_FILE))
            .collect();
        for container in containers {
            let mut last: std::collections::BTreeMap<Vec<u8>, usize> = std::collections::BTreeMap::new();
            for (index, member) in container.children().enumerate() {
                let declaration = if member.kind() == tx0_ts::kind::EXPORT_DECL {
                    member.first_child().unwrap_or(member)
                } else {
                    member
                };
                let name = match declaration.kind() {
                    k if k == FUNCTION_DECL => declaration.child(NAME).map(|n| n.text().to_vec()),
                    k if k == METHOD || k == METHOD_SIGNATURE => {
                        crate::syntax::member_name_token(declaration).map(|t| {
                            let mut key = t.text().to_vec();
                            if declaration.child_token(tx0_ts::kind::STATIC_KW).is_some() {
                                key.insert(0, b'.');
                            }
                            key
                        })
                    }
                    _ => None,
                };
                let Some(name) = name else { continue };
                if let Some(previous) = last.get(&name)
                    && *previous + 1 != index
                {
                    cx.report(
                        declaration,
                        format!(
                            "this overload of `{}` is separated from the others",
                            String::from_utf8_lossy(&name).trim_start_matches('.')
                        ),
                    )
                    .emit();
                }
                last.insert(name, index);
            }
        }
    }
}
