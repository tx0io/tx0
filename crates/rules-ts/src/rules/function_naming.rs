use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CLASS_BODY, FUNCTION_DECL, IDENT, METHOD, NAME, OBJECT_EXPR};

use super::{info, naming, shape};
use crate::syntax::member_name_token;

/// Functions and methods named in one case style read alike across a code base, and a
/// different style for constructors and components makes those stand out.
///
/// The names of function declarations and of methods in classes and object literals are
/// checked against the case styles of the parameter `style`, `camelCase|PascalCase` by
/// default so that constructors and components fit; several styles are separated by `|`.
/// Quoted, numeric and computed method names are left alone, as are leading and trailing
/// underscores and dollar signs.
pub(crate) struct FunctionNaming(RuleInfo);

impl FunctionNaming {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "function-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function or method name does not follow the configured case style",
        );
        info.params = vec![shape::string_param("style", "camelCase|PascalCase", naming::STYLES_HELP)];
        Self(info)
    }
}

impl Default for FunctionNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut names: Vec<_> = cx
            .nodes_of(FUNCTION_DECL)
            .filter_map(|f| f.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token))
            .collect();
        names.extend(
            cx.nodes_of(METHOD)
                .filter(|m| m.parent().is_some_and(|p| p.kind() == CLASS_BODY || p.kind() == OBJECT_EXPR))
                .filter_map(member_name_token)
                .filter(|t| t.kind() == IDENT),
        );
        names.sort_by_key(|t| t.text_range().start);
        names.dedup();
        for name in names {
            naming::check(cx, name, "function name");
        }
    }
}
