use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};

use super::info;
use tx0_java::kind::{BLOCK, CATCH_CLAUSE, PARAM, TRY_STMT};

use crate::syntax::same_tokens;

/// `catch (IOException e) { fail(e); } catch (SQLException e) { fail(e); }` repeats the
/// handler; `catch (IOException | SQLException e)` states once what both do, and a later
/// change cannot reach only one of them.
///
/// Reported is a `catch` clause whose block is the same as that of an earlier clause of the
/// same `try`.
///
/// Not reported where the build file names a Java before 7.
pub(crate) struct MergeableCatches(RuleInfo);

impl MergeableCatches {
    pub(crate) fn new() -> Self {
        Self(info(
            "mergeable-catches",
            Tier::All,
            Level::Warning,
            &["style"],
            "two catch clauses of one try have the same body and could be one multi-catch",
        ))
    }
}

impl Default for MergeableCatches {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MergeableCatches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TRY_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 7) {
            return;
        }
        let mut found = Vec::new();
        for stmt in cx.nodes_of(TRY_STMT) {
            let clauses: Vec<_> = stmt.children().filter(|c| c.kind() == CATCH_CLAUSE).collect();
            for (i, clause) in clauses.iter().enumerate() {
                let (Some(block), Some(name)) =
                    (clause.child(BLOCK), clause.child(PARAM).and_then(crate::decl::name))
                else {
                    continue;
                };
                let same = clauses[..i].iter().any(|earlier| {
                    earlier.child(BLOCK).is_some_and(|b| same_tokens(b, block))
                        && earlier.child(PARAM).and_then(crate::decl::name) == Some(name)
                });
                if same && block.first_child().is_some() {
                    found.push((
                        clause.child(PARAM).unwrap_or(*clause),
                        "this handler repeats an earlier one of the same `try`",
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
