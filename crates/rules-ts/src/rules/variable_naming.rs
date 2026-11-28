use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{DECLARATOR, NAME, PARAM};

use super::{info, naming, shape};

/// Variables named in one case style read alike across a code base; a constant in
/// `UPPER_CASE` or a component in `PascalCase` stands out by convention.
///
/// The names of variables and parameters declared as plain names are checked against the
/// case styles of the parameter `style`, `camelCase|PascalCase|UPPER_CASE` by default;
/// several styles are separated by `|`. Names bound by destructuring often mirror external
/// data, such as `{ user_id }` from a JSON response, and are left alone, as are leading and
/// trailing underscores and dollar signs.
pub(crate) struct VariableNaming(RuleInfo);

impl VariableNaming {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "variable-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable or parameter name does not follow the configured case style",
        );
        info.params =
            vec![shape::string_param("style", "camelCase|PascalCase|UPPER_CASE", naming::STYLES_HELP)];
        Self(info)
    }
}

impl Default for VariableNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VariableNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut names: Vec<_> = cx
            .nodes_of(DECLARATOR)
            .chain(cx.nodes_of(PARAM))
            .filter_map(|d| d.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token))
            .collect();
        names.sort_by_key(|t| t.text_range().start);
        for name in names {
            naming::check(cx, name, "variable name");
        }
    }
}
