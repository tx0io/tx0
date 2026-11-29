use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};

/// `TypeVar("T", covariant=True, contravariant=True)`: a type variable cannot vary both
/// ways, and `typing` raises `ValueError` when it is made. The module then fails on
/// import, which a type checker does not report since it reads the declaration only.
pub(crate) struct TypevarTwoVariances(RuleInfo);

impl TypevarTwoVariances {
    pub(crate) fn new() -> Self {
        Self(info(
            "typevar-two-variances",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a type variable is declared with both variance flags set",
        ))
    }
}

impl Default for TypevarTwoVariances {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypevarTwoVariances {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["typing.TypeVar", "typing_extensions.TypeVar"]) {
            let Some(args) = Args::of(call) else { continue };
            let on = |k: &str| args.keyword(k).and_then(keyword_constant) == Some(Keyword::True);
            if on("covariant") && on("contravariant") {
                cx.report(
                    call,
                    "a type variable cannot be both covariant and contravariant, so this raises `ValueError`",
                )
                .emit();
            }
        }
    }
}
