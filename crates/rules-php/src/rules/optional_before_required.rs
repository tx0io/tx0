use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{
    DOT3, EQ, INTERSECTION_TYPE, NAMED_TYPE, NULL_KW, NULLABLE_TYPE, PARAM, PARAM_LIST, PAREN_TYPE,
    UNION_TYPE, VARIABLE,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::literal_keyword;

/// `function f($a = 1, $b)`: a parameter with a default before one without can never use
/// its default, since a caller who passes `$b` must pass `$a` too. PHP 8 deprecates it.
/// A typed parameter defaulting to `null`, the old way to write a nullable type, is left
/// alone.
pub(crate) struct OptionalBeforeRequired(RuleInfo);

impl OptionalBeforeRequired {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-before-required",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a parameter with a default comes before one without, so the default is never used",
        ))
    }
}

fn has_default(param: SyntaxNode<'_>) -> bool {
    param.child_token(EQ).is_some()
}

fn nullable_shorthand(param: SyntaxNode<'_>) -> bool {
    let typed = param.children().any(|c| {
        matches!(c.kind(), NAMED_TYPE | NULLABLE_TYPE | UNION_TYPE | INTERSECTION_TYPE | PAREN_TYPE)
    });
    typed && param.children().last().is_some_and(|d| literal_keyword(d) == Some(NULL_KW))
}

impl Rule for OptionalBeforeRequired {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for list in cx.nodes_of(PARAM_LIST) {
            let params: Vec<_> = list.children().filter(|p| p.kind() == PARAM).collect();
            let Some(last_required) =
                params.iter().rposition(|p| !has_default(*p) && p.child_token(DOT3).is_none())
            else {
                continue;
            };
            for param in &params[..last_required] {
                if !has_default(*param) || nullable_shorthand(*param) {
                    continue;
                }
                let name = param
                    .child(VARIABLE)
                    .map(|v| String::from_utf8_lossy(v.text()).into_owned())
                    .unwrap_or_default();
                cx.report(*param, format!("the default of `{name}` can never be used"))
                    .note("a required parameter follows it; move the optional parameters to the end")
                    .emit();
            }
        }
    }
}
