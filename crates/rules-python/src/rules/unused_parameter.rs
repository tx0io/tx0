use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, IDENT, NAME, PARAM, PASS_STMT, RAISE_STMT};
use tx0_rule::{Context, Rule};

use crate::defs::{Params, body, class_of};

use super::info;

/// A parameter the body never reads makes every caller pass a value for nothing, or hides a
/// bug where another name is used instead. Methods are left alone because they often keep a
/// signature for an override or a callback, as are parameters named with a leading
/// underscore, `*args`, `**kwargs`, decorated functions and bodies that are only a stub.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct UnusedParameter(RuleInfo);

impl UnusedParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-parameter",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a parameter of a function is never used in its body",
        ))
    }
}

impl Default for UnusedParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        for def in cx.nodes_of(tx0_python::kind::FUNCTION_DEF) {
            if class_of(def).is_some() || def.children().any(|c| c.kind() == tx0_python::kind::DECORATOR) {
                continue;
            }
            let statements = body(def);
            let stub = statements
                .iter()
                .all(|s| s.kind() == PASS_STMT || s.kind() == RAISE_STMT || s.text() == b"...");
            if stub {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            let Some(block) = def.child(BLOCK) else { continue };
            let mut names: Option<Vec<&[u8]>> = None;
            let locals = cx.text_of(block).contains("locals()");
            for param in params.positional.iter().chain(&params.keyword_only).filter(|p| p.kind() == PARAM) {
                let Some(name) = param.child_token(IDENT) else { continue };
                if name.text().starts_with(b"_") || locals {
                    continue;
                }
                let names = names.get_or_insert_with(|| {
                    let mut all: Vec<&[u8]> = block
                        .descendants()
                        .filter(|n| n.kind() == NAME)
                        .map(tx0_syntax::SyntaxNode::text)
                        .collect();
                    all.sort_unstable();
                    all
                });
                if names.binary_search(&name.text()).is_err() {
                    cx.report(*param, "this parameter is never used").emit();
                }
            }
        }
    }
}
