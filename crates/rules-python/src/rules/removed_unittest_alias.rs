use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{CALL_EXPR, FUNCTION_DEF, IDENT, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `assertEquals`, `failUnless`, `assertRegexpMatches` and the other old names of
/// `TestCase` assertions were deprecated for years and removed in Python 3.12, where calling
/// them raises `AttributeError`. Each has a current name, which the fix writes; the fix is
/// safe. `assertDictContainsSubset`, removed at the same time, has no direct replacement and
/// is reported without a fix. Reported are calls on `self`, unless the file defines a method
/// of that name itself.
pub(crate) struct RemovedUnittestAlias(RuleInfo);

impl RemovedUnittestAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "removed-unittest-alias",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a test calls an old alias of a `unittest` assertion, such as `assertEquals`, which Python 3.12 removed",
        ))
    }
}

impl Default for RemovedUnittestAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemovedUnittestAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::api::imports_package(cx, "unittest") && !crate::api::imports_package(cx, "django") {
            return;
        }
        let mut defined: Option<Vec<&[u8]>> = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, name)) = crate::api::method_call(call) else { continue };
            let current = current_name(name);
            if current.is_none() && name != b"assertDictContainsSubset" {
                continue;
            }
            if receiver.kind() != NAME || receiver.text() != b"self" {
                continue;
            }
            let defined = defined.get_or_insert_with(|| {
                cx.nodes_of(FUNCTION_DEF)
                    .filter_map(|f| f.child_token(IDENT))
                    .map(tx0_syntax::SyntaxToken::text)
                    .collect()
            });
            if defined.contains(&name) {
                continue;
            }
            let old = String::from_utf8_lossy(name).into_owned();
            let Some(current) = current else {
                cx.report(call, format!("`{old}` was removed in Python 3.12; compare the items instead"))
                    .emit();
                continue;
            };
            let Some(token) = call.first_child().and_then(|c| c.child_token(IDENT)) else { continue };
            let range = token.text_range();
            let edit = Edit { span: Span::new(range.start, range.end), replacement: current.to_owned() };
            cx.report(call, format!("`{old}` was removed in Python 3.12; its name is `{current}`"))
                .fix(Applicability::Safe, format!("call `{current}`"), vec![edit])
                .emit();
        }
    }
}

/// The current name of a removed `TestCase` alias.
fn current_name(old: &[u8]) -> Option<&'static str> {
    Some(match old {
        b"assertEquals" | b"failUnlessEqual" => "assertEqual",
        b"assertNotEquals" | b"failIfEqual" => "assertNotEqual",
        b"assertAlmostEquals" | b"failUnlessAlmostEqual" => "assertAlmostEqual",
        b"assertNotAlmostEquals" | b"failIfAlmostEqual" => "assertNotAlmostEqual",
        b"assert_" | b"failUnless" => "assertTrue",
        b"failIf" => "assertFalse",
        b"failUnlessRaises" => "assertRaises",
        b"assertRegexpMatches" => "assertRegex",
        b"assertNotRegexpMatches" => "assertNotRegex",
        b"assertRaisesRegexp" => "assertRaisesRegex",
        _ => return None,
    })
}
