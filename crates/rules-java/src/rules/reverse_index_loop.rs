use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FOR_INIT, FOR_STMT, LOCAL_VAR_DECL, NAME, NAME_REF};

use crate::scope::Scopes;
use crate::syntax::{Call, operation, unparen};

/// `for (int i = list.size() - 1; i >= 0; i--) use(list.get(i));` manages an index only to
/// read the elements from the end. Since Java 21, `for (T item : list.reversed())` does the
/// same with nothing to get wrong.
///
/// Reported is a `for` loop that starts its index at `size() - 1` of a list, counts down
/// to 0 and uses the index only in `get` of that list.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 21 are left alone.
pub(crate) struct ReverseIndexLoop(RuleInfo);

impl ReverseIndexLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "reverse-index-loop",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a list is walked backwards by index only to read its elements, which a loop over `reversed()` does without indexes",
        ))
    }
}

impl Default for ReverseIndexLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReverseIndexLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `reversed()` came with Java 21.
        if crate::version::before(cx, 21) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(init) = stmt.child(FOR_INIT).and_then(|i| i.child(LOCAL_VAR_DECL)) else { continue };
            let Some(declarator) = init.child(DECLARATOR) else { continue };
            let Some(start) = super::support::initializer(declarator).map(unparen) else { continue };
            let Some(op) =
                operation(start).filter(|o| o.operator == "-" && super::facts::int_value(o.right) == Some(1))
            else {
                continue;
            };
            let Some(size) = Call::of(unparen(op.left)).filter(|c| c.named("size") && c.arg_count() == 0)
            else {
                continue;
            };
            let Some(list) = size.receiver.map(unparen).filter(|r| r.kind() == NAME_REF) else { continue };
            let Some(index) = declarator.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else {
                continue;
            };
            let Some(var) = scopes.variables().find(|v| v.name == index) else { continue };
            let Some(body) = stmt.children().last() else { continue };
            let mut in_body = 0;
            let mut only_get = true;
            for token in scopes.references(var) {
                let range = token.text_range();
                if range.start < body.text_range().start || range.end > body.text_range().end {
                    continue;
                }
                in_body += 1;
                let name_ref = token.parent();
                let get = name_ref
                    .parent()
                    .filter(|p| p.kind() == tx0_java::kind::ARG_LIST)
                    .and_then(tx0_syntax::SyntaxNode::parent)
                    .and_then(Call::of);
                let ok = get.is_some_and(|c| {
                    c.named("get")
                        && c.arg_count() == 1
                        && c.receiver.is_some_and(|r| unparen(r).text() == list.text())
                });
                only_get &= ok;
            }
            let counts_down =
                stmt.text().windows(3).any(|w| w == b"--)") || stmt.text().windows(2).any(|w| w == b"--");
            if in_body > 0 && only_get && counts_down {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "this loop reads a list backwards by index; `reversed()` would do it",
            );
        }
    }
}
