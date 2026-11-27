use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, IDENT, KEYWORD_ARG, NAME};
use tx0_rule::{Context, Rule};

use crate::calls::arguments;

use super::info;

/// `defaultdict` takes its factory only by position; keyword arguments go to `dict` and
/// become entries. `defaultdict(default_factory=list)` is a dict with the key
/// `"default_factory"` and no factory, and a missing key raises `KeyError`. Reported are
/// calls of a name or attribute `defaultdict` with that keyword and no factory given by
/// position.
pub(crate) struct DefaultdictFactoryKeyword(RuleInfo);

impl DefaultdictFactoryKeyword {
    pub(crate) fn new() -> Self {
        Self(info(
            "defaultdict-factory-keyword",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`defaultdict` is given `default_factory=` as a keyword, which becomes a dict entry instead of the factory",
        ))
    }
}

impl Default for DefaultdictFactoryKeyword {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultdictFactoryKeyword {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            let named = match callee.kind() {
                k if k == NAME => callee.text() == b"defaultdict",
                k if k == ATTRIBUTE_EXPR => {
                    callee.child_token(IDENT).is_some_and(|t| t.text() == b"defaultdict")
                }
                _ => false,
            };
            if !named {
                continue;
            }
            let args = arguments(call);
            if args.iter().any(|a| a.kind() != KEYWORD_ARG) {
                continue;
            }
            let keyword = args.into_iter().find(|a| {
                a.kind() == KEYWORD_ARG
                    && a.child_token(IDENT).is_some_and(|t| t.text() == b"default_factory")
            });
            if let Some(keyword) = keyword {
                cx.report(keyword, "`default_factory=` becomes a dict entry; `defaultdict` takes the factory only by position")
                    .emit();
            }
        }
    }
}
