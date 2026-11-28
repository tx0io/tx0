use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, IDENT, NAME, PARAM};
use tx0_rule::{Context, Rule};

use crate::defs::{Params, body, has_default};

use super::info;

/// When the first thing a function does with a parameter is to assign it, whatever the caller
/// passed is thrown away, which usually means a wrong name on one side. Assignments that read
/// the parameter, such as `x = x or []`, use it and are not reported; `self` and `cls` and
/// parameters with defaults are left alone.
pub(crate) struct ParameterOverwritten(RuleInfo);

impl ParameterOverwritten {
    pub(crate) fn new() -> Self {
        Self(info(
            "parameter-overwritten",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function assigns a new value to a parameter before reading it, so the argument passed in is never used",
        ))
    }
}

impl Default for ParameterOverwritten {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterOverwritten {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(tx0_python::kind::FUNCTION_DEF) {
            let Some(params) = Params::of(def) else { continue };
            let names: Vec<&[u8]> = params
                .positional
                .iter()
                .chain(&params.keyword_only)
                .filter(|p| p.kind() == PARAM && !has_default(**p))
                .filter_map(|p| p.child_token(IDENT).map(tx0_syntax::SyntaxToken::text))
                .filter(|n| !matches!(*n, b"self" | b"cls" | b"_"))
                .collect();
            if names.is_empty() {
                continue;
            }
            let mut read: Vec<&[u8]> = Vec::new();
            for stmt in body(def) {
                if stmt.kind() == ASSIGN_STMT {
                    let parts: Vec<_> = stmt.children().collect();
                    if let [target, value] = parts.as_slice()
                        && target.kind() == NAME
                        && names.contains(&target.text())
                        && !read.contains(&target.text())
                        && !mentions(*value, target.text())
                    {
                        cx.report(
                            *target,
                            "the parameter is assigned before it is read, so its argument is lost",
                        )
                        .emit();
                    }
                }
                if !matches!(stmt.kind(), k if k == ASSIGN_STMT || k == tx0_python::kind::EXPR_STMT) {
                    break;
                }
                for name in &names {
                    if mentions(stmt, name) {
                        read.push(name);
                    }
                }
            }
        }
    }
}

/// Whether a node uses a name anywhere inside it.
fn mentions(node: tx0_syntax::SyntaxNode<'_>, name: &[u8]) -> bool {
    std::iter::once(node).chain(node.descendants()).any(|n| n.kind() == NAME && n.text() == name)
}
