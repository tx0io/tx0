use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{CALL_EXPR, COMMA};
use tx0_rule::{Context, Rule};

use crate::api::{Args, Keyword, keyword_constant, method_call};

use super::info;

/// `d.get(key, None)` spells out the default of `get`; `d.get(key)` says the same. The fix
/// removes the argument.
pub(crate) struct GetWithNoneDefault(RuleInfo);

impl GetWithNoneDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "get-with-none-default",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`dict.get` is given `None` as its default, which is already what it returns for a missing key",
        ))
    }
}

impl Default for GetWithNoneDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GetWithNoneDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".get(") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(method_call(call), Some((_, b"get"))) {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            let [key, default] = args.positional.as_slice() else { continue };
            if !args.keywords.is_empty() || args.unpacked || keyword_constant(*default) != Some(Keyword::None)
            {
                continue;
            }
            let start = key.text_range().end;
            let end = default.text_range().end;
            let comma = call
                .child(tx0_python::kind::ARG_LIST)
                .is_some_and(|l| l.child_tokens().filter(|t| t.kind() == COMMA).count() == 1);
            let mut report = cx.report(*default, "`None` is already the default of `get`");
            if comma {
                report = report.fix(
                    Applicability::Safe,
                    "remove the default",
                    vec![Edit { span: Span::new(start, end), replacement: String::new() }],
                );
            }
            report.emit();
        }
    }
}
