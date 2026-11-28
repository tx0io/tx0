use tx0_c::kind::{BINARY_EXPR, ENUM_SPEC, EQ2, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::operation;

/// `enum color c; ... if (c == SHAPE_ROUND)`: the enumerator belongs to another enum, so
/// the comparison mixes two unrelated sets of values and holds only by coincidence of
/// their numbers. Usually the enumerator of the right enum was meant.
///
/// The variable must be declared in the file with an `enum` type whose definition the file
/// has, and the enumerator must be defined in the file in another enum.
pub(crate) struct EnumComparedWithOtherEnum(RuleInfo);

impl EnumComparedWithOtherEnum {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-compared-with-other-enum",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a variable of one enum type is compared with an enumerator of another enum",
        ))
    }
}

impl Default for EnumComparedWithOtherEnum {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumComparedWithOtherEnum {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(BINARY_EXPR)
            .filter(|e| operation(*e).is_some_and(|o| o.op() == EQ2 || o.op() == NEQ))
            .collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            for (variable, constant) in [(op.left, op.right), (op.right, op.left)] {
                let Some(var) = scopes.decl_of(variable).filter(Decl::is_object) else { continue };
                let Some(enumerator) = scopes.decl_of(constant).filter(|d| d.kind == DeclKind::Enumerator)
                else {
                    continue;
                };
                let Some(own) = enum_of_variable(&scopes, var) else { continue };
                let Some(other) = enumerator.node.ancestors().find(|a| a.kind() == ENUM_SPEC) else {
                    continue;
                };
                if own == other || !var.certain() || !enumerator.certain() || !as_written(&scopes, expr) {
                    continue;
                }
                let (v, e) = (crate::facts::name_of(var.name), crate::facts::name_of(enumerator.name));
                cx.report(expr, format!("`{v}` is compared with `{e}`, an enumerator of another enum"))
                    .emit();
                break;
            }
        }
    }
}

/// The definition of the enum a variable is declared with, if the file has it.
fn enum_of_variable<'a>(scopes: &Scopes<'a>, var: Decl<'a>) -> Option<SyntaxNode<'a>> {
    if !crate::types::derivations(var.declarator?)?.is_empty() {
        return None;
    }
    let spec = var.specifiers?.child(ENUM_SPEC)?;
    Some(scopes.tag_of(spec)?.node)
}
