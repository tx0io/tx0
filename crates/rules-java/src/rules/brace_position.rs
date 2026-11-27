use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;
use tx0_java::kind::{
    BLOCK, CLASS_BODY, ENUM_BODY, INITIALIZER, L_BRACE, LAMBDA_EXPR, NEW_EXPR, SWITCH_BLOCK, SWITCH_GROUP,
    SWITCH_RULE,
};

use super::layout::{multiline, token_starts_line};

/// A code base reads easiest when every body opens the same way.
///
/// With the parameter `style` set to `end-of-line`, the default, the `{` of a class body,
/// method body or control statement ends the line of its declaration or statement; with
/// `own-line`, it stands on a line of its own. Braces of lambdas, anonymous classes, array
/// initializers, `case` rules and blocks that stand alone are left alone, and with
/// `own-line` so are bodies written on one line.
pub(crate) struct BracePosition(RuleInfo);

impl BracePosition {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "brace-position",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an opening brace is not placed where the configured brace style puts it",
            &[(
                "style",
                ParamValue::String("end-of-line".to_owned()),
                "where an opening brace goes: `end-of-line` or `own-line`",
            )],
        ))
    }
}

impl Default for BracePosition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BracePosition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let own_line = match cx.string("style") {
            "end-of-line" => false,
            "own-line" => true,
            _ => return,
        };
        let mut found = Vec::new();
        for kind in [CLASS_BODY, ENUM_BODY, BLOCK, SWITCH_BLOCK] {
            for body in cx.nodes_of(kind) {
                let Some(parent) = body.parent() else { continue };
                let skipped = [LAMBDA_EXPR, NEW_EXPR, BLOCK, SWITCH_GROUP, SWITCH_RULE, INITIALIZER];
                if skipped.contains(&parent.kind()) {
                    continue;
                }
                let Some(brace) = body.first_token().filter(|t| t.kind() == L_BRACE) else { continue };
                if brace.prev_token().is_none() {
                    continue;
                }
                let alone = token_starts_line(brace);
                if own_line != alone && (!own_line || multiline(body)) {
                    found.push(brace);
                }
            }
        }
        found.sort_by_key(|t| t.id());
        let message = if own_line {
            "this brace ends a line instead of standing on its own"
        } else {
            "this brace stands on its own line instead of ending the line before"
        };
        for brace in found {
            super::facts::report_token(cx, brace, message);
        }
    }
}
