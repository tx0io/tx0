use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::METHOD;

use super::{info, react};

/// These lifecycle methods run before a render that React may start several times or
/// abandon, so side effects in them can run twice or leak. React renamed them with the
/// prefix `UNSAFE_` and warns about the old names. `componentDidMount`,
/// `componentDidUpdate` and `getDerivedStateFromProps` cover their uses.
///
/// Reported are methods with these names, with or without the prefix, in classes that
/// extend `Component` or `PureComponent`.
pub(crate) struct UnsafeWillLifecycle(RuleInfo);

impl UnsafeWillLifecycle {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsafe-will-lifecycle",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class component defines `componentWillMount`, `componentWillReceiveProps` or `componentWillUpdate`",
        ))
    }
}

impl Default for UnsafeWillLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsafeWillLifecycle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (_, body) in react::class_components(cx) {
            for method in body.children().filter(|m| m.kind() == METHOD) {
                let Some(name) = crate::syntax::member_name_token(method) else { continue };
                let text = crate::syntax::token_str(name);
                let base = text.strip_prefix("UNSAFE_").unwrap_or(text);
                if matches!(base, "componentWillMount" | "componentWillReceiveProps" | "componentWillUpdate")
                {
                    cx.report_span(
                        crate::syntax::token_span(name),
                        crate::symbol(method),
                        format!("`{text}` runs before renders that React may repeat or abandon"),
                    )
                    .emit();
                }
            }
        }
    }
}
