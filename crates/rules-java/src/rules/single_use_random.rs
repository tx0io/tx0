use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, METHOD_CALL, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `new Random().nextInt(10)` creates a generator for one number. Generators created in
/// quick succession may start from related seeds, so the numbers are less random than they
/// look, and each creation costs time. One `Random` kept in a field, or
/// `ThreadLocalRandom.current()`, serves every call.
pub(crate) struct SingleUseRandom(RuleInfo);

impl SingleUseRandom {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-use-random",
            Tier::Recommended,
            Level::Warning,
            &["smell", "performance"],
            "a `Random` is created to produce a single value and then dropped",
        ))
    }
}

impl Default for SingleUseRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleUseRandom {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            let Some(new) = call.receiver.map(unparen).filter(|r| r.kind() == NEW_EXPR) else { continue };
            let random = new.child(CLASS_TYPE).is_some_and(|t| names_type(&scopes, t, "java.util.Random"));
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            if !random || !name.starts_with("next") {
                continue;
            }
            cx.report(expr, format!("a new `Random` is created for one call of `{name}`"))
                .note("keep one generator in a field, or use `ThreadLocalRandom.current()`")
                .emit();
        }
    }
}
