use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ASSIGN_EXPR, CLASS_DECL, FIELD_DECL, IDENT, LOCK_STMT, MEMBER_ACCESS, MINUS2, NAME, NAME_REF, PLUS2,
    POSTFIX_EXPR, PREFIX_EXPR, STRUCT_DECL, THIS_EXPR, VAR_DECLARATOR, VOLATILE_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{BODIES, enclosing_type, has_modifier, members, operation, text, unparen};

/// `volatile` makes each read and write visible to other threads, but `count++` is a read and
/// a write: two threads can read the same value and both write it back incremented once.
/// `Interlocked.Increment` or a lock makes the update atomic.
pub(crate) struct VolatileCompound(RuleInfo);

impl VolatileCompound {
    pub(crate) fn new() -> Self {
        Self(info(
            "volatile-compound",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `volatile` field is updated with `++`, `--` or a compound assignment, which is not atomic",
        ))
    }
}

impl Default for VolatileCompound {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VolatileCompound {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for ty in cx.nodes_of(CLASS_DECL).chain(cx.nodes_of(STRUCT_DECL)) {
            let fields: Vec<String> = members(ty)
                .filter(|m| m.kind() == FIELD_DECL && has_modifier(*m, VOLATILE_KW))
                .flat_map(|m| {
                    m.children()
                        .filter(|d| d.kind() == VAR_DECLARATOR)
                        .filter_map(|d| d.child(NAME))
                        .map(text)
                        .collect::<Vec<_>>()
                })
                .collect();
            if fields.is_empty() {
                continue;
            }
            for node in ty.descendants() {
                let target = match node.kind() {
                    k if k == PREFIX_EXPR || k == POSTFIX_EXPR => {
                        if !node.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2) {
                            continue;
                        }
                        node.first_child()
                    }
                    k if k == ASSIGN_EXPR => {
                        let Some(op) = operation(node) else { continue };
                        if op.operator == "=" || op.operator == "??=" {
                            continue;
                        }
                        Some(op.left)
                    }
                    _ => continue,
                };
                let Some(target) = target.map(unparen) else { continue };
                let name = match target.kind() {
                    k if k == NAME_REF => text(target),
                    k if k == MEMBER_ACCESS
                        && target.first_child().is_some_and(|r| r.kind() == THIS_EXPR) =>
                    {
                        target
                            .child_tokens()
                            .filter(|t| t.kind() == IDENT)
                            .last()
                            .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                            .unwrap_or_default()
                    }
                    _ => continue,
                };
                if fields.contains(&name)
                    && enclosing_type(node).is_some_and(|t| t.id() == ty.id())
                    && !locked(node)
                {
                    cx.report(node, format!("updating the volatile field `{name}` this way is not atomic"))
                        .note("use `Interlocked` or a lock")
                        .emit();
                }
            }
        }
    }
}

/// Whether a node runs under a `lock` within its member.
fn locked(node: SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| !BODIES.contains(&a.kind())).any(|a| a.kind() == LOCK_STMT)
}
