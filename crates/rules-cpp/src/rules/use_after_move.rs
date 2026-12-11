use tx0_cpp::kind::{ASSIGN_EXPR, COMPOUND_STMT, FIELD_EXPR, LAMBDA_EXPR, NAME_REF};

use crate::cxx::{MemberCall, std_calls};
use crate::facts::name_of;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// After `g(std::move(x))`, `x` is in a valid but unspecified state for most types: a string or
/// vector is usually empty. Reading it later in the same block, without assigning it first,
/// uses that leftover value. The rule follows the statements of one block from the move on;
/// assignments, `clear()`, `reset()` and `assign()` give the variable a value again.
///
/// Operands that are not evaluated (`noexcept(...)`, `decltype(...)`, `sizeof`, `alignof`,
/// `static_assert`, requires expressions) neither move nor read, and taking the address of the
/// variable does not read its value.
pub(crate) struct UseAfterMove(RuleInfo);

impl UseAfterMove {
    pub(crate) fn new() -> Self {
        Self(info(
            "use-after-move",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a local variable is read after it was passed to `std::move`, when its value is unspecified",
        ))
    }
}

impl Default for UseAfterMove {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UseAfterMove {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = std_calls(cx, &["move"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for (call, _) in calls {
            if unevaluated(call.call) {
                continue;
            }
            let Some(arguments) = call.arguments() else { continue };
            let [moved] = arguments.as_slice() else { continue };
            let Some(decl) = scopes.decl_of(*moved) else { continue };
            if !matches!(decl.kind, DeclKind::Local | DeclKind::Parameter)
                || !crate::cxx::by_value(&decl)
                || !decl.certain()
            {
                continue;
            }
            // The statement of the block that holds the move, with no loop or lambda between.
            let mut statement = call.call;
            let mut block = None;
            for ancestor in call.call.ancestors() {
                let kind = ancestor.kind();
                if kind == COMPOUND_STMT {
                    block = Some(ancestor);
                    break;
                }
                if [
                    tx0_cpp::kind::FOR_STMT,
                    tx0_cpp::kind::WHILE_STMT,
                    tx0_cpp::kind::DO_STMT,
                    tx0_cpp::kind::FOR_RANGE_STMT,
                    LAMBDA_EXPR,
                    tx0_cpp::kind::IF_STMT,
                    tx0_cpp::kind::SWITCH_STMT,
                ]
                .contains(&kind)
                {
                    break;
                }
                statement = ancestor;
            }
            let Some(block) = block else { continue };
            if statement.parent() != Some(block) {
                continue;
            }
            // `x = f(std::move(x));` gives `x` its value again.
            let reassigned = statement.descendants().any(|n| {
                n.kind() == ASSIGN_EXPR && n.first_child().is_some_and(|t| scopes.decl_of(t) == Some(decl))
            });
            if reassigned || !super::as_written(&scopes, call.call) {
                continue;
            }
            let mut read = None;
            'statements: for next in block.children().skip_while(|c| *c != statement).skip(1) {
                // Statements in another branch of a conditional directive do not follow.
                if crate::syntax::is_directive(next.kind()) {
                    break;
                }
                for name in std::iter::once(next).chain(next.descendants()).filter(|n| n.kind() == NAME_REF) {
                    if scopes.decl_of(name) != Some(decl) || unevaluated(name) || address_taken(name) {
                        continue;
                    }
                    let parent = name.parent();
                    let assigned =
                        parent.is_some_and(|p| p.kind() == ASSIGN_EXPR && p.first_child() == Some(name));
                    let reset = parent
                        .filter(|p| p.kind() == FIELD_EXPR)
                        .and_then(tx0_syntax::SyntaxNode::parent)
                        .and_then(MemberCall::of)
                        .is_some_and(|c| {
                            matches!(c.name, b"clear" | b"reset" | b"assign" | b"emplace" | b"swap")
                        });
                    if assigned || reset {
                        break 'statements;
                    }
                    read = Some(name);
                    break 'statements;
                }
            }
            let Some(read) = read.filter(|r| super::as_written(&scopes, *r)) else { continue };
            let name = name_of(decl.name);
            cx.report(read, format!("`{name}` is read after it was moved from"))
                .label(unparen(call.call), "moved here")
                .note("assign the variable a new value before using it again, or use it before the move")
                .emit();
        }
    }
}

/// Whether a node is part of an operand that is not evaluated.
fn unevaluated(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    use tx0_cpp::kind::{
        ALIGNOF_EXPR, DECLTYPE_SPEC, NOEXCEPT_EXPR, NOEXCEPT_SPEC, REQUIRES_CLAUSE, REQUIRES_EXPR,
        SIZEOF_EXPR, STATIC_ASSERT,
    };
    node.ancestors().any(|a| {
        [
            NOEXCEPT_EXPR,
            NOEXCEPT_SPEC,
            DECLTYPE_SPEC,
            SIZEOF_EXPR,
            ALIGNOF_EXPR,
            STATIC_ASSERT,
            REQUIRES_EXPR,
            REQUIRES_CLAUSE,
        ]
        .contains(&a.kind())
    })
}

/// Whether a name is the operand of `&`, which takes its address.
fn address_taken(name: tx0_syntax::SyntaxNode<'_>) -> bool {
    name.parent().is_some_and(|p| {
        p.kind() == tx0_cpp::kind::PREFIX_EXPR
            && p.first_token().is_some_and(|t| t.kind() == tx0_cpp::kind::AMP)
    })
}
