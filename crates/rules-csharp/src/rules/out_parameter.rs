use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{EXTERN_KW, METHOD_DECL, NAME, OUT_KW, OVERRIDE_KW, PARAM, PARAM_LIST, PUBLIC_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, modifiers, name_text};

use super::info;

/// `out` parameters make a method harder to call and to compose: the caller has to declare a
/// variable first, and the call cannot be used in an expression. A tuple or a small result
/// type returns several values directly. The `Try...` pattern and `Deconstruct` methods are
/// the accepted uses, and are left alone, as are overrides and `extern` methods.
pub(crate) struct OutParameter(RuleInfo);

impl OutParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "out-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a public method returns a value through an `out` parameter",
        ))
    }
}

impl Default for OutParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OutParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL) {
            if !has_modifier(decl, PUBLIC_KW)
                || has_modifier(decl, OVERRIDE_KW)
                || has_modifier(decl, EXTERN_KW)
            {
                continue;
            }
            let name = name_text(decl);
            if name.starts_with("Try") || name == "Deconstruct" {
                continue;
            }
            let out = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .find(|p| {
                    modifiers(*p).any(|t| t.kind() == OUT_KW) || p.child_tokens().any(|t| t.kind() == OUT_KW)
                });
            if let Some(param) = out {
                let param_name = name_text(param);
                cx.report(
                    param.child(NAME).unwrap_or(param),
                    format!("`{name}` returns `{param_name}` through an `out` parameter"),
                )
                .emit();
            }
        }
    }
}
