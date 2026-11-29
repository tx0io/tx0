use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::Event;

/// `if (p == NULL) log("missing"); ... p->len`: the code tests a pointer for NULL, and a
/// path on which the test found it NULL goes on to dereference it. Either the test or the
/// missing `return` after it is wrong.
///
/// ```cpp
/// if (cfg == NULL)
///     fprintf(stderr, "no configuration\n");
/// size = cfg->size;   // crashes when cfg is NULL
/// ```
///
/// The rule follows each function on its paths as `null-dereference` does, and reports a
/// dereference that is NULL on some of the paths that reach it, but not on all; those are
/// `null-dereference`'s. The NULL comes from a test or from the constant. Conditions that
/// tie the pointer to another variable, as `len = p ? strlen(p) : 0` does, are not
/// followed, so some reports are paths that cannot happen; the rule is in the strict tier.
pub(crate) struct NullOnSomePath(RuleInfo);

impl NullOnSomePath {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-on-some-path",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-476"],
            "a pointer that a test found NULL on some path is dereferenced on that path",
        ))
    }
}

impl Default for NullOnSomePath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullOnSomePath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let scopes = crate::scope::Scopes::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::NullDeref { span, name, always: false } = event
                && !flow.uncertain(cx, &scopes, *span)
            {
                flow.emit(
                    cx,
                    *span,
                    format!("`{name}` may be NULL here"),
                    None,
                    "on some path that reaches this point it is NULL",
                );
            }
        }
    }
}
