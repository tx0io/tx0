use tx0_c::kind::{BANG, PREFIX_EXPR, WHILE_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `while (!feof(f)) { fgets(line, n, f); ... }`: the end-of-file flag is set only after a
/// read has failed, so the body runs once more with the last line again or with nothing
/// read. Testing the result of the read itself ends the loop at the right time.
pub(crate) struct FeofLoop(RuleInfo);

impl FeofLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "feof-loop",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop tests `feof` before reading, so it runs once more after the last read fails",
        ))
    }
}

impl Default for FeofLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FeofLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[WHILE_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"feof") {
            return;
        }
        for stmt in cx.nodes_of(WHILE_STMT) {
            let Some(condition) = stmt.first_child().map(unparen) else { continue };
            if condition.kind() != PREFIX_EXPR || condition.child_token(BANG).is_none() {
                continue;
            }
            let Some(call) = condition.first_child().map(unparen).and_then(Call::of) else { continue };
            if call.name() != b"feof" || !as_written(&scopes, stmt) {
                continue;
            }
            cx.report(condition, "`feof` is true only after a read has failed")
                .note("test the result of the read in the loop condition instead")
                .emit();
        }
    }
}
