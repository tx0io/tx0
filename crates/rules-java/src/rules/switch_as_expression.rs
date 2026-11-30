use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{
    ASSIGN_EXPR, BREAK_STMT, DEFAULT_KW, EXPR_STMT, NAME_REF, RETURN_STMT, SWITCH_BLOCK, SWITCH_GROUP,
    SWITCH_LABEL, SWITCH_STMT,
};
use tx0_syntax::SyntaxNode;

/// When each `case` of a `switch` only assigns one variable and breaks, or only returns a
/// value, the statement is computing a value. A `switch` expression, since Java 14, says so,
/// cannot fall through, and must cover every case.
///
/// Reported is a `switch` statement with a `default` and at least two groups of
/// statements, each of which is an assignment with `=` to the same variable followed by
/// `break`, or each of which is a single `return` with a value.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 14 are left alone.
pub(crate) struct SwitchAsExpression(RuleInfo);

impl SwitchAsExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "value-switch-statement",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "every branch of a `switch` statement assigns the same variable or returns, which a `switch` expression says once",
        ))
    }
}

impl Default for SwitchAsExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchAsExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `switch` expressions came with Java 14.
        if crate::version::before(cx, 14) {
            return;
        }
        let mut found = Vec::new();
        for stmt in cx.nodes_of(SWITCH_STMT) {
            let Some(block) = stmt.child(SWITCH_BLOCK) else { continue };
            let groups: Vec<_> = block.children().filter(|g| g.kind() == SWITCH_GROUP).collect();
            if groups.is_empty() || groups.len() != block.children().count() {
                continue;
            }
            let has_default = groups.iter().any(|g| {
                g.child(SWITCH_LABEL)
                    .is_some_and(|l| l.child_token(DEFAULT_KW).is_some() || l.text().ends_with(b"default"))
            });
            if !has_default {
                continue;
            }
            let mut target: Option<&[u8]> = None;
            let mut assigns = 0;
            let mut returns = 0;
            let mut ok = true;
            for group in &groups {
                let body: Vec<SyntaxNode<'_>> =
                    group.children().filter(|c| c.kind() != SWITCH_LABEL).collect();
                match body.as_slice() {
                    [] => {}
                    [ret] if ret.kind() == RETURN_STMT && ret.first_child().is_some() => returns += 1,
                    [assign, brk]
                        if assign.kind() == EXPR_STMT
                            && brk.kind() == BREAK_STMT
                            && brk.child_tokens().count() == 2 =>
                    {
                        let Some(name) = assigned_name(*assign) else {
                            ok = false;
                            break;
                        };
                        if target.is_some_and(|t| t != name) {
                            ok = false;
                            break;
                        }
                        target = Some(name);
                        assigns += 1;
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && ((assigns >= 2 && returns == 0) || (returns >= 2 && assigns == 0)) {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "this switch computes one value, as a switch expression would",
            );
        }
    }
}

/// The variable an expression statement assigns with plain `=`.
fn assigned_name(stmt: SyntaxNode<'_>) -> Option<&[u8]> {
    let assign = stmt.first_child().filter(|a| a.kind() == ASSIGN_EXPR)?;
    let op = crate::syntax::operation(assign).filter(|o| o.operator == "=")?;
    (op.left.kind() == NAME_REF).then(|| op.left.text())
}
