use crate::cxx::{MemberCall, std_calls, template_args};
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::accumulate` computes in the type of its initial value: with `0` the sum of a
/// `std::vector<double>` is an `int`, and each addition truncates. The initial value `0.0`
/// keeps the sum floating.
pub(crate) struct AccumulateTruncatesToInteger(RuleInfo);

impl AccumulateTruncatesToInteger {
    pub(crate) fn new() -> Self {
        Self(info(
            "accumulate-truncates-to-integer",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`std::accumulate` over floating values starts from an integer literal, so every partial sum is converted to an integer",
        ))
    }
}

impl Default for AccumulateTruncatesToInteger {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AccumulateTruncatesToInteger {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (call, _) in std_calls(cx, &["accumulate"]) {
            let Some(arguments) = call.arguments() else { continue };
            let [first, _, init, ..] = arguments.as_slice() else { continue };
            let integer = unparen(*init).kind() == tx0_cpp::kind::LITERAL
                && unparen(*init).first_token().is_some_and(|t| t.kind() == tx0_cpp::kind::INT_LITERAL);
            let Some(begin) = MemberCall::of(unparen(*first)) else { continue };
            let Some(decl) = scopes.decl_of(begin.object) else { continue };
            let floating = decl
                .specifiers
                .and_then(|s| s.child(tx0_cpp::kind::TYPEDEF_NAME))
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .and_then(template_args)
                .and_then(|a| a.children().next())
                .is_some_and(|t| {
                    t.tokens()
                        .filter(|k| !k.text().is_empty())
                        .map(tx0_syntax::SyntaxToken::kind)
                        .eq([tx0_cpp::kind::DOUBLE_KW])
                        || t.tokens()
                            .filter(|k| !k.text().is_empty())
                            .map(tx0_syntax::SyntaxToken::kind)
                            .eq([tx0_cpp::kind::FLOAT_KW])
                });
            if !integer || !floating {
                continue;
            }
            cx.report(*init, "the sum of floating values is computed as an integer from this initial value")
                .note("start from `0.0`")
                .emit();
        }
    }
}
