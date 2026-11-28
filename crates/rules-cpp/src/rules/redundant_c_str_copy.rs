use tx0_cpp::kind::{DECLARATION, EQ, INIT_DECLARATOR, NAME};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{MemberCall, std_type, string_variable};
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::string t = s.c_str();` and `std::string(s.c_str())` copy `s` through a C string: the
/// length is recomputed with `strlen`, and the copy stops at the first zero byte inside `s`.
/// Copying `s` itself is shorter and correct. The fix removes `.c_str()`.
pub(crate) struct RedundantCStrCopy(RuleInfo);

impl RedundantCStrCopy {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-c-str-copy",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a `std::string` is built from `c_str()` of another string, which measures it again and drops the length",
        ))
    }
}

impl Default for RedundantCStrCopy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantCStrCopy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("c_str") {
            return;
        }
        let scopes = Scopes::of(cx);
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["string"]).is_none() {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if init.first_child().is_none_or(|d| d.kind() != NAME) || init.child_token(EQ).is_none() {
                    continue;
                }
                let Some(value) = init.children().last().map(unparen) else { continue };
                let Some(call) = MemberCall::of(value).filter(|c| c.name == b"c_str") else { continue };
                if !string_variable(cx, &scopes, call.object) {
                    continue;
                }
                let range = value.text_range();
                let replacement = cx.text_of(call.object).to_owned();
                cx.report(value, "the string is copied through `c_str()`")
                    .fix(
                        Applicability::Safe,
                        "copy the string itself",
                        vec![Edit { span: Span::new(range.start, range.end), replacement }],
                    )
                    .emit();
            }
        }
    }
}
