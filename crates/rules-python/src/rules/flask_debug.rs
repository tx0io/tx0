use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{Args, Keyword, callee, callee_last, keyword_constant, sole_value};
use crate::scope::Scopes;

/// `app.run(debug=True)`: Flask's debug mode shows tracebacks with the program's source
/// and offers a console in the browser that runs any Python code typed into it. On a
/// server others can reach, that hands them the machine (CWE-489).
///
/// The receiver must be a variable bound once to `flask.Flask(...)`.
pub(crate) struct FlaskDebug(RuleInfo);

impl FlaskDebug {
    pub(crate) fn new() -> Self {
        Self(info(
            "flask-debug",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-489"],
            "a Flask application is run in debug mode",
        ))
    }
}

impl Default for FlaskDebug {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FlaskDebug {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_last(call) != Some(b"run") {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("debug").and_then(keyword_constant) != Some(Keyword::True) {
                continue;
            }
            let Some(receiver) = call
                .first_child()
                .filter(|c| c.kind() == ATTRIBUTE_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let made = sole_value(scopes, receiver).filter(|v| v.kind() == CALL_EXPR);
            if made.and_then(|v| callee(scopes, v)).is_none_or(|q| q != "flask.Flask") {
                continue;
            }
            cx.report(call, "this Flask application runs in debug mode")
                .note("the debugger runs any code typed into the browser; keep it to development machines")
                .emit();
        }
    }
}
