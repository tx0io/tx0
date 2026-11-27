use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{FALSE_KW, LITERAL, NULL_KW, TRUE_KW};

use super::support::calls_named;
use crate::syntax::unparen;

/// `assertEquals(true, done)` and `assertEquals(null, value)` hide the check in an
/// argument. `assertTrue(done)` and `assertNull(value)` name it, and fail with a clearer
/// message.
///
/// Reported is `assertEquals`, `assertNotEquals`, `assertSame` or `assertNotSame` with a
/// literal `true`, `false` or `null` among its first two arguments.
pub(crate) struct LiteralInAssertion(RuleInfo);

impl LiteralInAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-in-assertion",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an equality assertion compares with `true`, `false` or `null`, where a dedicated assertion says it plainly",
        ))
    }
}

impl Default for LiteralInAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralInAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in
            calls_named(cx, &["assertEquals", "assertNotEquals", "assertSame", "assertNotSame"])
        {
            let literal = call.arguments().take(2).map(unparen).find_map(|a| {
                let token = a.first_token().filter(|_| a.kind() == LITERAL)?;
                [TRUE_KW, FALSE_KW, NULL_KW]
                    .contains(&token.kind())
                    .then(|| String::from_utf8_lossy(token.text()).into_owned())
            });
            if let Some(literal) = literal {
                found.push((node, literal));
            }
        }
        for (node, literal) in found {
            cx.report(
                node,
                format!("this assertion compares with `{literal}`; a dedicated assertion says it plainly"),
            )
            .emit();
        }
    }
}
