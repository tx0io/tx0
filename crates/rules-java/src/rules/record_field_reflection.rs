use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_LITERAL, RECORD_DECL};
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// The fields of a record are final even to reflection: `Field.set` on one throws
/// `IllegalAccessException` whatever `setAccessible` was called with.
///
/// Reported is `setAccessible(true)` on the result of `getDeclaredField` of a record class
/// declared in the file, called directly or through a local variable.
pub(crate) struct RecordFieldReflection(RuleInfo);

impl RecordFieldReflection {
    pub(crate) fn new() -> Self {
        Self(info(
            "record-field-reflection",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "reflection makes a field of a record accessible to change it, which records never allow",
        ))
    }
}

impl Default for RecordFieldReflection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecordFieldReflection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.nodes_of(RECORD_DECL).next().is_none() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setAccessible"]) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let source = match super::facts::local_var(&scopes, receiver) {
                Some(var) => super::support::initializer(var.node).map(unparen),
                None => Some(receiver),
            };
            if source.is_some_and(|s| record_field(cx, s)) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the fields of a record cannot be changed through reflection").emit();
        }
    }
}

/// Whether an expression is `R.class.getDeclaredField(...)` for a record `R` of the file.
fn record_field(cx: &Context<'_>, expr: SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(expr).filter(|c| c.named("getDeclaredField")) else { return false };
    let Some(class) = call.receiver.map(unparen).filter(|r| r.kind() == CLASS_LITERAL) else { return false };
    let Some(name) = class.first_child().and_then(tx0_syntax::SyntaxNode::last_token) else { return false };
    super::local_types::declared(cx, name.text()).is_some_and(|d| d.kind() == RECORD_DECL)
}
