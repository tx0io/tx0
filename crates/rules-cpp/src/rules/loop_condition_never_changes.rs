use tx0_cpp::kind::{
    BINARY_EXPR, BREAK_STMT, CO_RETURN_STMT, GOTO_STMT, LAMBDA_EXPR, NAME_REF, RETURN_STMT, THROW_EXPR,
    WHILE_STMT,
};

use crate::facts::{address_taken, changes, function_of, name_of};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// When nothing in the body assigns the variables of the condition, takes their address,
/// passes them to a call or leaves the loop, the condition keeps its first value. A forgotten
/// increment is the usual cause. Only plain local variables count, which nothing else can
/// change.
pub(crate) struct LoopConditionNeverChanges(RuleInfo);

impl LoopConditionNeverChanges {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-condition-never-changes",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the condition of a `while` loop compares local variables that the loop never changes, so it runs forever or not at all",
        ))
    }
}

impl Default for LoopConditionNeverChanges {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopConditionNeverChanges {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(WHILE_STMT) {
            let Some(condition) = statement.children().next().map(unparen) else { continue };
            let Some(body) = statement.children().last() else { continue };
            if condition.kind() != BINARY_EXPR
                || !operation(condition).is_some_and(|o| {
                    [
                        tx0_cpp::kind::LT,
                        tx0_cpp::kind::GT,
                        tx0_cpp::kind::LT_EQ,
                        tx0_cpp::kind::GT_EQ,
                        tx0_cpp::kind::NEQ,
                        tx0_cpp::kind::EQ2,
                    ]
                    .contains(&o.op())
                })
            {
                continue;
            }
            let names: Vec<_> = condition.descendants().filter(|n| n.kind() == NAME_REF).collect();
            let only_locals = !names.is_empty()
                && condition.descendants().all(|n| {
                    ![
                        tx0_cpp::kind::CALL_EXPR,
                        tx0_cpp::kind::FIELD_EXPR,
                        tx0_cpp::kind::INDEX_EXPR,
                        tx0_cpp::kind::PREFIX_EXPR,
                    ]
                    .contains(&n.kind())
                })
                && names.iter().all(|n| {
                    scopes.decl_of(*n).is_some_and(|d| {
                        matches!(d.kind, DeclKind::Local | DeclKind::Parameter)
                            && crate::cxx::by_value(&d)
                            && d.certain()
                            && !crate::cxx::has_keyword(d.specifiers, tx0_cpp::kind::VOLATILE_KW)
                            && crate::types::decl_type(&scopes, &d)
                                .is_some_and(|t| t.derived.is_empty() && t.is_integer_or_pointer())
                    })
                });
            if !only_locals {
                continue;
            }
            let leaves = body.descendants().any(|n| {
                [
                    BREAK_STMT,
                    RETURN_STMT,
                    GOTO_STMT,
                    THROW_EXPR,
                    CO_RETURN_STMT,
                    LAMBDA_EXPR,
                    tx0_cpp::kind::CALL_EXPR,
                    tx0_cpp::kind::MACRO_STMT,
                    tx0_cpp::kind::MACRO_ARG,
                    tx0_cpp::kind::ASM_STMT,
                ]
                .contains(&n.kind())
            });
            if leaves {
                continue;
            }
            let Some(function) = function_of(statement) else { continue };
            let Some(decls) = names.iter().map(|n| scopes.decl_of(*n)).collect::<Option<Vec<_>>>() else {
                continue;
            };
            if decls.iter().any(|d| {
                changes(&scopes, body, *d)
                    || changes(&scopes, condition, *d)
                    || address_taken(&scopes, function, *d)
            }) {
                continue;
            }
            if !super::as_written(&scopes, statement) {
                continue;
            }
            let listed =
                decls.iter().map(|d| format!("`{}`", name_of(d.name))).collect::<Vec<_>>().join(" and ");
            cx.report(condition, format!("the loop never changes {listed}, so its condition never changes"))
                .note("update the variable in the body, or leave the loop with `break`")
                .emit();
        }
    }
}
