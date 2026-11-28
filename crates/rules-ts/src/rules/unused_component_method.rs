use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{EXPORT_KW, METHOD, PROPERTY_DECL};

use super::{info, react};

/// React calls the lifecycle methods and `render` of a class component; other methods run
/// only when the component calls them or hands them out as handlers. A method that is
/// never referenced is dead code.
///
/// Reported are methods and arrow function fields of classes that extend `Component` or
/// `PureComponent` whose name is not a lifecycle method and appears nowhere else in the
/// file. Members marked `public`, and the members of classes that the file exports, may be
/// called through a ref from elsewhere, which this rule cannot see, and are skipped.
pub(crate) struct UnusedComponentMethod(RuleInfo);

impl UnusedComponentMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-component-method",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a method of a class component is never called or passed anywhere in the file",
        ))
    }
}

impl Default for UnusedComponentMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedComponentMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const LIFECYCLE: &[&str] = &[
            "render",
            "constructor",
            "componentDidMount",
            "componentDidUpdate",
            "componentWillUnmount",
            "shouldComponentUpdate",
            "getSnapshotBeforeUpdate",
            "componentDidCatch",
            "getDerivedStateFromProps",
            "getDerivedStateFromError",
            "getChildContext",
            "componentWillMount",
            "componentWillReceiveProps",
            "componentWillUpdate",
            "UNSAFE_componentWillMount",
            "UNSAFE_componentWillReceiveProps",
            "UNSAFE_componentWillUpdate",
            "getDefaultProps",
            "getInitialState",
            "state",
            "props",
            "context",
            "contextType",
            "defaultProps",
            "propTypes",
            "displayName",
        ];
        let components = react::class_components(cx);
        if components.is_empty() {
            return;
        }
        let mut names: Vec<&[u8]> = cx
            .tree()
            .root()
            .tokens()
            .filter(|t| t.kind() == tx0_ts::kind::IDENT)
            .map(tx0_syntax::SyntaxToken::text)
            .collect();
        names.sort_unstable();
        for (class, body) in components {
            let class_name = class.child(tx0_ts::kind::NAME).map(tx0_syntax::SyntaxNode::text);
            let exported_later = class_name.is_some_and(|n| {
                cx.nodes_of(tx0_ts::kind::EXPORT_ASSIGNMENT)
                    .chain(cx.nodes_of(tx0_ts::kind::EXPORT_DECL))
                    .any(|e| e.tokens().any(|t| t.text() == n))
            });
            let exported = class.child_token(EXPORT_KW).is_some()
                || class.parent().is_some_and(|p| p.kind() == tx0_ts::kind::EXPORT_ASSIGNMENT);
            if exported || exported_later {
                continue;
            }
            for member in body.children().filter(|m| m.kind() == METHOD || m.kind() == PROPERTY_DECL) {
                if member.kind() == PROPERTY_DECL
                    && member.children().last().is_none_or(|v| v.kind() != tx0_ts::kind::ARROW_FUNCTION)
                {
                    continue;
                }
                if member.child_token(tx0_ts::kind::STATIC_KW).is_some()
                    || member.child_token(tx0_ts::kind::PUBLIC_KW).is_some()
                {
                    continue;
                }
                let Some(name) =
                    crate::syntax::member_name_token(member).filter(|t| t.kind() == tx0_ts::kind::IDENT)
                else {
                    continue;
                };
                let word = name.text();
                if LIFECYCLE.contains(&crate::syntax::token_str(name)) {
                    continue;
                }
                let start = names.partition_point(|n| *n < word);
                if names[start..].iter().take_while(|n| **n == word).count() <= 1 {
                    cx.report_span(
                        crate::syntax::token_span(name),
                        crate::symbol(member),
                        format!("`{}` is never used", crate::syntax::token_str(name)),
                    )
                    .emit();
                }
            }
        }
    }
}
