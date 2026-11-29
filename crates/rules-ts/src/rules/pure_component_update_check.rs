use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::METHOD;

use super::{info, react};

/// `PureComponent` decides whether to render by comparing props and state shallowly. A
/// `shouldComponentUpdate` of its own replaces that comparison, and React warns about it;
/// a plain `Component` is meant for that.
///
/// Reported are `shouldComponentUpdate` methods of classes that extend `PureComponent`.
pub(crate) struct PureComponentUpdateCheck(RuleInfo);

impl PureComponentUpdateCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "pure-component-update-check",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `PureComponent` defines `shouldComponentUpdate`, which replaces its own comparison",
        ))
    }
}

impl Default for PureComponentUpdateCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PureComponentUpdateCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (class, body) in react::class_components(cx) {
            if react::class_base(class) != Some("PureComponent") {
                continue;
            }
            for method in body.children().filter(|m| m.kind() == METHOD) {
                if let Some(name) =
                    crate::syntax::member_name_token(method).filter(|t| t.text() == b"shouldComponentUpdate")
                {
                    cx.report_span(
                        crate::syntax::token_span(name),
                        crate::symbol(method),
                        "a `PureComponent` with `shouldComponentUpdate` ignores its own comparison",
                    )
                    .emit();
                }
            }
        }
    }
}
