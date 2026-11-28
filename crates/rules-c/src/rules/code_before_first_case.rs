use tx0_c::kind::{COMPOUND_STMT, DECLARATION, EQ, INIT_DECLARATOR, LABELED_STMT, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{is_directive, is_statement};

/// `switch (op) { log_op(op); case ADD: ... }`: a switch jumps straight to a label, so
/// statements before the first `case` or `default` never run, and initializers of
/// declarations there are never applied.
///
/// Statements count, and declarations with an initializer other than `static` ones, whose
/// initializer applies before the program starts; declarations without one are a
/// legitimate way to declare variables for all cases. A statement that calls something
/// other than a function of the C library or of the file may be a macro that expands to
/// labels, and is left alone.
pub(crate) struct CodeBeforeFirstCase(RuleInfo);

impl CodeBeforeFirstCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "code-before-first-case",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-561"],
            "a statement in a `switch` comes before its first label and never runs",
        ))
    }
}

impl Default for CodeBeforeFirstCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CodeBeforeFirstCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for switch in cx.nodes_of(SWITCH_STMT) {
            let Some(body) = switch.children().last().filter(|b| b.kind() == COMPOUND_STMT) else { continue };
            for child in body.children() {
                let kind = child.kind();
                // A label inside a loop there, as in Duff's device and protothreads, is a target.
                let holds_label = child
                    .descendants()
                    .any(|d| d.kind() == tx0_c::kind::CASE_LABEL || d.kind() == tx0_c::kind::DEFAULT_LABEL);
                if kind == LABELED_STMT
                    || is_directive(kind)
                    || kind == tx0_c::kind::MACRO_STMT
                    || holds_label
                {
                    break;
                }
                let initialized = kind == DECLARATION
                    && child.children().any(|d| d.kind() == INIT_DECLARATOR && d.child_token(EQ).is_some())
                    && !child
                        .child(tx0_c::kind::SPECIFIERS)
                        .is_some_and(|s| s.child_tokens().any(|t| tx0_c::kind::STORAGE.contains(t.kind())));
                let statement = is_statement(kind) && kind != tx0_c::kind::EMPTY_STMT;
                if !(initialized || statement) {
                    continue;
                }
                // A call of something that may be a macro, which may expand to labels.
                let maybe_labels = kind == tx0_c::kind::EXPR_STMT
                    && child.descendants().any(|d| {
                        d.kind() == tx0_c::kind::CALL_EXPR
                            && crate::syntax::Call::of(d)
                                .is_none_or(|c| !super::known_function(&scopes, c.name()))
                    });
                if maybe_labels {
                    break;
                }
                if !as_written(&scopes, switch) {
                    break;
                }
                let message = if initialized {
                    "this declaration comes before the first label of the switch, so its initializer never runs"
                } else {
                    "this statement comes before the first label of the switch and never runs"
                };
                cx.report(child, message).emit();
                break;
            }
        }
    }
}
