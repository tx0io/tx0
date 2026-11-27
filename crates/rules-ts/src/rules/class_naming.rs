use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CLASS_DECL, CLASS_EXPR, ENUM_DECL, INTERFACE_DECL, NAME, TYPE_ALIAS_DECL};

use super::{info, naming, shape};

/// Names of classes and types written in one case style tell a reader at a glance that a
/// name stands for a type or constructor, and keep a code base consistent.
///
/// The names of classes, interfaces, type aliases and enums are checked against the case
/// styles of the parameter `style`, `PascalCase` by default; several styles can be given
/// separated by `|`. Leading and trailing underscores and dollar signs are ignored.
pub(crate) struct ClassNaming(RuleInfo);

impl ClassNaming {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "class-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class or type name does not follow the configured case style",
        );
        info.params = vec![shape::string_param("style", "PascalCase", naming::STYLES_HELP)];
        Self(info)
    }
}

impl Default for ClassNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let kinds = [CLASS_DECL, CLASS_EXPR, INTERFACE_DECL, TYPE_ALIAS_DECL, ENUM_DECL];
        let mut names: Vec<_> = kinds
            .iter()
            .flat_map(|k| cx.nodes_of(*k))
            .filter_map(|d| d.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token))
            .collect();
        names.sort_by_key(|t| t.text_range().start);
        for name in names {
            naming::check(cx, name, "type name");
        }
    }
}
