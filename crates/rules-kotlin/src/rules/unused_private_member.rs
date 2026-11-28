use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A private declaration can only be used in its file. When its name appears nowhere else in
/// the file, not even in a callable reference or a string template, it is dead code.
/// Declarations with annotations, which frameworks may call by reflection, and operator,
/// override and serialization functions are left alone.
pub(crate) struct UnusedPrivateMember(RuleInfo);

impl UnusedPrivateMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "private-member-never-used",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a private function or property is never used in its file",
        ))
    }
}

impl Default for UnusedPrivateMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedPrivateMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        for kind in [FUN_DECL, PROPERTY_DECL] {
            for decl in cx.nodes_of(kind) {
                if !has_modifier(decl, PRIVATE_KW)
                    || is_local(decl)
                    || has_modifier(decl, OVERRIDE_KW)
                    || has_modifier(decl, OPERATOR_KW)
                {
                    continue;
                }
                if !annotations(decl).is_empty() {
                    continue;
                }
                let Some(name) = decl.child(NAME) else { continue };
                let name_text = text(name).trim_matches('`');
                if SERIALIZATION.contains(&name_text) || mentions(tree, name_text) > 1 {
                    continue;
                }
                let what = if kind == FUN_DECL { "function" } else { "property" };
                cx.report(name, format!("the private {what} `{name_text}` is never used")).emit();
            }
        }
    }
}

/// How often a name occurs as a token of the file, declarations included.
fn mentions(tree: &tx0_syntax::SyntaxTree, name: &str) -> usize {
    let quoted = format!("`{name}`");
    tree.root()
        .tokens()
        .filter(|t| {
            t.kind() != STRING_CONTENT && (t.text() == name.as_bytes() || t.text() == quoted.as_bytes())
        })
        .count()
}

/// Members that serialization calls by name.
const SERIALIZATION: &[&str] =
    &["serialVersionUID", "readResolve", "writeReplace", "readObject", "writeObject", "readObjectNoData"];
