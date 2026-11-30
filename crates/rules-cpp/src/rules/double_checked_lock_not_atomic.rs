use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    ASSIGN_EXPR, BINARY_EXPR, DECLARATION, EQ2, IF_STMT, INIT_DECLARATOR, NAME_REF, PREFIX_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::cxx::MemberCall;
use crate::syntax::{same_tokens, unparen};

/// `if (!instance) { std::lock_guard<std::mutex> lock(m); if (!instance) instance = new T; }`:
/// the first test reads `instance` without the lock while another thread may be writing
/// it under the lock. That is a data race, undefined in C++, and in practice the reader
/// may see the pointer before the object it points to is fully built.
///
/// Declaring the variable `std::atomic`, or using `std::call_once` or a function-local
/// `static`, which the language initializes once and safely, avoids the race.
///
/// The rule looks for an `if` whose condition tests a variable, a lock taken in its body
/// with `std::lock_guard`, `std::unique_lock`, `std::scoped_lock` or `.lock()`, and the
/// same test again after it, guarding an assignment to the variable. The variable must be
/// declared in the file without `atomic` in its type.
pub(crate) struct DoubleCheckedLockNotAtomic(RuleInfo);

impl DoubleCheckedLockNotAtomic {
    pub(crate) fn new() -> Self {
        Self(info(
            "double-checked-lock-not-atomic",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "cwe-362"],
            "a variable is tested before and after taking a lock, and the first test reads it without the lock and without `std::atomic`",
        ))
    }
}

impl Default for DoubleCheckedLockNotAtomic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleCheckedLockNotAtomic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("lock") {
            return;
        }
        let scopes = crate::scope::Scopes::of(cx);
        let mut found = Vec::new();
        for outer in cx.nodes_of(IF_STMT) {
            let Some(test) = condition(outer) else { continue };
            let Some(variable) = tested(test) else { continue };
            let Some(then) = outer.children().filter(|c| c.kind() != DECLARATION).nth(1) else { continue };
            let Some(lock) = then.descendants().find(|n| takes_lock(cx, *n)) else { continue };
            let start = lock.text_range().end;
            let inner = then.descendants().find(|n| {
                n.kind() == IF_STMT
                    && n.text_range().start >= start
                    && condition(*n).is_some_and(|c| same_tokens(c, test))
                    && n.descendants().any(|a| {
                        a.kind() == ASSIGN_EXPR
                            && a.first_child()
                                .map(unparen)
                                .is_some_and(|t| t.kind() == NAME_REF && t.text() == variable)
                    })
            });
            if inner.is_none() || !declared_plain(cx, variable) || !as_written(&scopes, outer) {
                continue;
            }
            found.push((test, String::from_utf8_lossy(variable).into_owned()));
        }
        for (condition, variable) in found {
            cx.report(condition, format!("`{variable}` is read here without the lock that guards its assignment"))
                .note("declare it `std::atomic`, or initialize it with `std::call_once` or a function-local `static`")
                .emit();
        }
    }
}

/// The condition of an `if`, if it is an expression.
fn condition(statement: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let first = statement.first_child()?;
    (first.kind() != DECLARATION && first.kind() != tx0_cpp::kind::EXPR_STMT).then(|| unparen(first))
}

/// The variable a condition tests: `p`, `!p`, `p == nullptr` or `nullptr == p`.
fn tested(condition: SyntaxNode<'_>) -> Option<&[u8]> {
    let name = match condition.kind() {
        k if k == NAME_REF => condition,
        k if k == PREFIX_EXPR && condition.child_token(tx0_cpp::kind::BANG).is_some() => {
            unparen(condition.first_child()?)
        }
        k if k == BINARY_EXPR => {
            let op = crate::syntax::operation(condition)?;
            if op.op() != EQ2 {
                return None;
            }
            let null = |n: SyntaxNode<'_>| matches!(unparen(n).text(), b"nullptr" | b"NULL" | b"0");
            match (unparen(op.left), unparen(op.right)) {
                (l, r) if l.kind() == NAME_REF && null(r) => l,
                (l, r) if r.kind() == NAME_REF && null(l) => r,
                _ => return None,
            }
        }
        _ => return None,
    };
    (name.kind() == NAME_REF).then(|| name.first_token().map(tx0_syntax::SyntaxToken::text)).flatten()
}

/// Whether a node takes a lock: a declaration of a lock of the standard library, or a call
/// of `.lock()`.
fn takes_lock(cx: &Context<'_>, node: SyntaxNode<'_>) -> bool {
    if node.kind() == DECLARATION {
        return crate::cxx::std_type(
            cx,
            node.child(tx0_cpp::kind::SPECIFIERS),
            &["lock_guard", "unique_lock", "scoped_lock"],
        )
        .is_some();
    }
    MemberCall::of(node).is_some_and(|c| c.name == b"lock" && c.arguments().is_some_and(|a| a.is_empty()))
}

/// Whether the file declares a variable of the name, and every such declaration names a
/// type without `atomic`.
fn declared_plain(cx: &Context<'_>, name: &[u8]) -> bool {
    let mut any = false;
    for init in cx.nodes_of(INIT_DECLARATOR) {
        let Some(declared) = init.first_child().and_then(crate::syntax::declarator_name) else { continue };
        if declared.text() != name {
            continue;
        }
        let Some(declaration) = init.parent().filter(|p| p.kind() == DECLARATION) else { return false };
        let atomic = declaration.tokens().take_while(|t| t.text() != name).any(|t| {
            let text = t.text();
            text.windows(6).any(|w| w == b"atomic") || text == b"volatile"
        });
        if atomic || crate::types::declares_function(init.first_child().unwrap_or(init)) {
            return false;
        }
        any = true;
    }
    any
}
