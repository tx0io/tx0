use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// A plain `MagicMock` accepts every attribute and every signature, so a test keeps passing
/// after the patched function's parameters change or when a method name is mistyped.
/// `autospec=True` makes the mock check calls against the real object.
pub(crate) struct PatchWithoutSpec(RuleInfo);

impl PatchWithoutSpec {
    pub(crate) fn new() -> Self {
        Self(info(
            "patch-without-spec",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "`mock.patch` replaces an object with a mock that accepts any call, because neither `autospec` nor `spec` is given",
        ))
    }
}

impl Default for PatchWithoutSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PatchWithoutSpec {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("patch") {
            return;
        }
        let names = ["unittest.mock.patch", "mock.patch", "unittest.mock.patch.object", "mock.patch.object"];
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let replaced = if name.ends_with("object") { 2 } else { 1 };
            let given =
                ["autospec", "spec", "spec_set", "new", "new_callable", "side_effect", "return_value"]
                    .iter()
                    .any(|k| args.keyword(k).is_some());
            if !given && args.positional.len() <= replaced && !args.unpacked {
                cx.report(
                    call,
                    "this mock accepts any call; `autospec=True` checks calls against the real object",
                )
                .emit();
            }
        }
    }
}
