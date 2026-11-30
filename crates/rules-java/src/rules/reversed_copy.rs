use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, EXPR_STMT, LOCAL_VAR_DECL, NEW_EXPR};

use crate::syntax::{Call, unparen};

/// `List<T> copy = new ArrayList<>(items); Collections.reverse(copy);` copies every element
/// and then moves each one. Since Java 21, `items.reversed()` is a view in reverse order;
/// when the copy is only read, the view does the job without either step.
///
/// Reported is a local variable initialized with `new ArrayList<>(...)` or `new
/// LinkedList<>(...)` of one argument whose next statement is `Collections.reverse` of it.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 21 are left alone.
pub(crate) struct ReversedCopy(RuleInfo);

impl ReversedCopy {
    pub(crate) fn new() -> Self {
        Self(info(
            "reversed-copy",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a list is copied only to be reversed, where `reversed()` gives a reversed view without copying",
        ))
    }
}

impl Default for ReversedCopy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReversedCopy {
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
        let mut found = Vec::new();
        for local in cx.nodes_of(LOCAL_VAR_DECL) {
            let Some(declarator) = local.child(DECLARATOR) else { continue };
            let Some(init) =
                super::support::initializer(declarator).map(unparen).filter(|i| i.kind() == NEW_EXPR)
            else {
                continue;
            };
            let class = init.child(tx0_java::kind::CLASS_TYPE).and_then(crate::decl::simple_name);
            let copies = matches!(class, Some(b"ArrayList" | b"LinkedList"))
                && init.child(tx0_java::kind::ARG_LIST).is_some_and(|a| a.children().count() == 1);
            if !copies {
                continue;
            }
            let Some(name) = declarator.child(tx0_java::kind::NAME) else { continue };
            let Some(next) = local.next_sibling().filter(|n| n.kind() == EXPR_STMT) else { continue };
            let reverses = next.first_child().and_then(Call::of).is_some_and(|c| {
                c.named("reverse")
                    && c.receiver.is_some_and(|r| r.text() == b"Collections")
                    && c.arg_count() == 1
                    && c.arguments().next().is_some_and(|a| unparen(a).text() == name.text())
            });
            if reverses {
                found.push(next);
            }
        }
        for node in found {
            cx.report(node, "this copy is made only to be reversed; `reversed()` gives a view").emit();
        }
    }
}
