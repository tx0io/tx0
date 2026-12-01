use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BLOCK, DEFER_STMT, EXPR_LIST, FOR_CLAUSE, FOR_STMT, FUNC_LIT, GO_STMT, IF_STMT, NAME, RANGE_CLAUSE,
    SHORT_VAR_DECL,
};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{If, for_clause, method_call, statement_call, statements, unparen};
use crate::version::{GO_MOD, before};

/// ```go
/// for _, job := range jobs {
///     go func() {
///         run(job)
///     }()
/// }
/// ```
/// Before Go 1.22, the variables a `for` statement declares are shared by all its
/// iterations. A goroutine or deferred function that reads one usually runs after the loop
/// has moved on, and then sees a later value, often the last one for every goroutine.
/// Passing the value as an argument, or copying it with `job := job`, gives each function
/// its own. Since Go 1.22 each iteration has its own variables.
///
/// The rule applies to files whose nearest `go.mod` names a version before 1.22. Reported
/// are uses of a loop variable inside a function literal that the last statement of the
/// loop body starts with `go` or `defer`, or passes to a method `Go`, as of an errgroup;
/// the last statement of an `if` at the end counts as well. So does a subtest passed to
/// `t.Run` that calls `t.Parallel()`: it pauses there until the loop has finished, so the
/// uses after that call see the last value. Literals that run before the iteration ends
/// are not reported, since the loop waits for nothing else there. A file without a
/// `go.mod` above it is taken to be for an old Go, as it is not a module.
pub(crate) struct LoopVariableCaptured(RuleInfo);

impl LoopVariableCaptured {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-variable-captured",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a goroutine or deferred function reads a loop variable that later iterations change, before Go 1.22",
        ))
    }
}

impl Default for LoopVariableCaptured {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopVariableCaptured {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !before(cx, 22) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let variables = loop_variables(&scopes, stmt);
            if variables.is_empty() {
                continue;
            }
            let Some(body) = stmt.child(BLOCK) else { continue };
            for (literal, from) in last_literals(body) {
                let used = literal.descendants().find(|n| {
                    n.kind() == NAME
                        && n.text_range().start >= from
                        && variables.contains(&scopes.resolve(*n))
                });
                if let Some(used) = used {
                    found.push(used);
                }
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        found.dedup_by_key(|n| n.id());
        for used in found {
            let name = String::from_utf8_lossy(used.text()).into_owned();
            cx.report(
                used,
                format!("`{name}` is shared by all iterations, so this function may see a later value"),
            )
            .note(format!("pass `{name}` as an argument, or copy it with `{name} := {name}` inside the loop"))
            .emit();
        }
    }
}

/// What the names a `for` statement declares refer to.
fn loop_variables<'a>(scopes: &Scopes<'a>, stmt: SyntaxNode<'_>) -> Vec<Target<'a>> {
    let declared: Vec<SyntaxNode<'_>> = if let Some(range) = stmt.child(RANGE_CLAUSE) {
        if range.child_token(tx0_go::kind::COLON_EQ).is_none() {
            return Vec::new();
        }
        range.child(EXPR_LIST).map(|l| l.children().collect()).unwrap_or_default()
    } else if let Some(clause) = stmt.child(FOR_CLAUSE) {
        match for_clause(clause) {
            [Some(init), ..] if init.kind() == SHORT_VAR_DECL => {
                init.child(EXPR_LIST).map(|l| l.children().collect()).unwrap_or_default()
            }
            _ => return Vec::new(),
        }
    } else {
        return Vec::new();
    };
    declared
        .into_iter()
        .filter(|n| n.kind() == NAME && n.text() != b"_")
        .map(|n| scopes.resolve(n))
        .filter(|t| matches!(t, Target::Decl(_)))
        .collect()
}

/// The function literals that the last statement of a block, or of an `if` that ends it,
/// starts with `go` or `defer` or passes to a method `Go`, or passes to a method `Run`
/// when they call `Parallel()`, each with the offset from which their code runs late.
fn last_literals(block: SyntaxNode<'_>) -> Vec<(SyntaxNode<'_>, u32)> {
    let mut out = Vec::new();
    let Some(last) = statements(block).last().copied() else { return out };
    if last.kind() == IF_STMT {
        if let Some(parts) = If::of(last) {
            out.extend(last_literals(parts.then));
            if let Some(otherwise) = parts.otherwise.filter(|o| o.kind() == BLOCK) {
                out.extend(last_literals(otherwise));
            }
        }
        return out;
    }
    let Some(call) = statement_call(last) else { return out };
    let callee = call.first_child().map(unparen);
    if last.kind() == GO_STMT || last.kind() == DEFER_STMT {
        if let Some(literal) = callee.filter(|c| c.kind() == FUNC_LIT) {
            out.push((literal, literal.text_range().start));
        }
    } else if matches!(method_call(call), Some((_, b"Go"))) {
        out.extend(
            call.child(tx0_go::kind::ARG_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .map(unparen)
                .filter(|a| a.kind() == FUNC_LIT)
                .map(|a| (a, a.text_range().start)),
        );
    } else if matches!(method_call(call), Some((_, b"Run"))) {
        for literal in call
            .child(tx0_go::kind::ARG_LIST)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .map(unparen)
            .filter(|a| a.kind() == FUNC_LIT)
        {
            let parallel = literal.descendants().find(|n| {
                n.kind() == tx0_go::kind::CALL_EXPR
                    && matches!(method_call(*n), Some((_, b"Parallel")))
                    && n.ancestors().find(|a| a.kind() == FUNC_LIT) == Some(literal)
            });
            if let Some(parallel) = parallel {
                out.push((literal, parallel.text_range().end));
            }
        }
    }
    out
}
