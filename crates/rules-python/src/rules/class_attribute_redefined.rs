use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, ASSIGN_STMT, BLOCK, CLASS_DEF, EQ, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// `timeout = 10` and later `timeout = 30` in the same class body: the second replaces the
/// first before the class is even finished, so the first value is never used. Usually one
/// of them was meant to have another name.
///
/// Only plain assignments of one name directly in the class body are compared;
/// assignments inside `if` and `try` blocks, which pick a value, are left alone, and so
/// is an annotation without a value followed by an assignment.
pub(crate) struct ClassAttributeRedefined(RuleInfo);

impl ClassAttributeRedefined {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-attribute-redefined",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class body assigns the same attribute twice",
        ))
    }
}

impl Default for ClassAttributeRedefined {
    fn default() -> Self {
        Self::new()
    }
}

/// The name a statement assigns, if it assigns a value to one name.
fn assigned(stmt: SyntaxNode<'_>) -> Option<&[u8]> {
    let kind = stmt.kind();
    if kind == ASSIGN_STMT {
        let (target, _) = crate::syntax::two_children(stmt)?;
        return (target.kind() == NAME).then(|| target.text());
    }
    if kind == ANN_ASSIGN_STMT && stmt.child_token(EQ).is_some() {
        return stmt.first_child().filter(|t| t.kind() == NAME).map(tx0_syntax::SyntaxNode::text);
    }
    None
}

impl Rule for ClassAttributeRedefined {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(body) = class.child(BLOCK) else { continue };
            let mut seen: Vec<&[u8]> = Vec::new();
            for stmt in body.children() {
                let Some(name) = assigned(stmt) else { continue };
                if name.starts_with(b"__") && name.ends_with(b"__") {
                    continue;
                }
                if seen.contains(&name) {
                    let shown = String::from_utf8_lossy(name).into_owned();
                    let target = stmt.first_child().unwrap_or(stmt);
                    cx.report(
                        target,
                        format!(
                            "`{shown}` was already assigned in this class body, and that value is never used"
                        ),
                    )
                    .emit();
                } else {
                    seen.push(name);
                }
            }
        }
    }
}
