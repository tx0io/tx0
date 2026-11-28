use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{BLOCK, DECLARATOR, LOCAL_VAR_DECL, NAME_REF, RETURN_STMT, THROW_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{annotated, initializer};
use crate::syntax::unparen;

/// `Result r = compute(); return r;` names a value only to return it on the next line. The
/// name adds nothing that the method's name does not say, and the two statements can be one.
/// The same holds for a variable that is created and then thrown.
///
/// Reported when a local variable with an initializer, declared alone and without
/// annotations, is returned or thrown by the very next statement and used nowhere else. The
/// fix returns the initializer; it is unsafe because the declared type of the variable may
/// convert the value differently from the return type.
pub(crate) struct ReturnFreshLocal(RuleInfo);

impl ReturnFreshLocal {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-fresh-local",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a local variable is returned or thrown right after it is declared",
        ))
    }
}

impl Default for ReturnFreshLocal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnFreshLocal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LOCAL_VAR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for local in cx.nodes_of(LOCAL_VAR_DECL) {
            if local.parent().is_none_or(|p| p.kind() != BLOCK) || annotated(local, &[]) {
                continue;
            }
            let mut declarators = local.children().filter(|c| c.kind() == DECLARATOR);
            let (Some(decl), None) = (declarators.next(), declarators.next()) else { continue };
            let Some(init) = initializer(decl) else { continue };
            if init.kind() == tx0_java::kind::ARRAY_INIT {
                continue;
            }
            let Some(next) = local.next_sibling() else { continue };
            if next.kind() != RETURN_STMT && next.kind() != THROW_STMT {
                continue;
            }
            let Some(value) = next.first_child().map(unparen) else { continue };
            let Some(name) = decl.child(tx0_java::kind::NAME).and_then(tx0_syntax::SyntaxNode::first_token)
            else {
                continue;
            };
            if value.kind() != NAME_REF || value.text() != name.text() {
                continue;
            }
            found.push((local, decl, init, next, String::from_utf8_lossy(name.text()).into_owned()));
        }
        for (local, decl, init, next, name) in found {
            let (keyword, done) =
                if next.kind() == RETURN_STMT { ("return", "returned") } else { ("throw", "thrown") };
            let init_text = cx.text_of(init).to_owned();
            let span = Span::new(local.text_range().start, next.text_range().end);
            let edit = Edit { span, replacement: format!("{keyword} {init_text};") };
            let commented = tx0_syntax::SyntaxNode::tokens(next)
                .chain(local.tokens().skip(1))
                .any(|t| t.leading_trivia().any(|p| matches!(p.class(), tx0_syntax::TriviaClass::Comment)));
            let report = cx.report(decl, format!("`{name}` is only declared to be {done} on the next line"));
            if commented {
                report.emit();
            } else {
                report.fix(Applicability::Unsafe, format!("{keyword} the value directly"), vec![edit]).emit();
            }
        }
    }
}
