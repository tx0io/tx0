use tx0_c::kind::{DEFINE_DIRECTIVE, HASH, HASH2};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::Define;

/// `#define FIELD(n) #n ## _name`: the standard leaves the order in which `#` and `##`
/// are applied unspecified, so a body that combines them may give different tokens, or
/// an invalid one, with different preprocessors.
pub(crate) struct StringizeWithPaste(RuleInfo);

impl StringizeWithPaste {
    pub(crate) fn new() -> Self {
        Self(info(
            "stringize-with-paste",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a macro body applies both `#` and `##`, which the preprocessor may evaluate in either order",
        ))
    }
}

impl Default for StringizeWithPaste {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringizeWithPaste {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let defines: Vec<_> = cx.nodes_of(DEFINE_DIRECTIVE).filter_map(Define::of).collect();
        for define in defines {
            if define.params.is_none() {
                continue;
            }
            let body = define.body_tokens();
            let stringize = body.iter().any(|t| t.kind() == HASH);
            let paste = body.iter().any(|t| t.kind() == HASH2);
            if !(stringize && paste) {
                continue;
            }
            let name = String::from_utf8_lossy(define.name.text()).into_owned();
            cx.report(
                define.node,
                format!("the body of `{name}` applies `#` and `##`, in an unspecified order"),
            )
            .emit();
        }
    }
}
