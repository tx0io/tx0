use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CATCH_DECL, MEMBER_ACCESS, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, calls_named, in_catch};

use super::info;

/// `ex.ToString()` and `ex.StackTrace` contain type names, file paths and the structure of
/// the code, which help an attacker more than a user. A generic message with a correlation
/// id, and the details in the log, serve both. The rule reports them passed to the result
/// helpers of ASP.NET controllers and to `WriteAsync` inside a `catch` that names the
/// exception.
pub(crate) struct ExceptionDetailsInResponse(RuleInfo);

impl ExceptionDetailsInResponse {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-details-in-response",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-209"],
            "a caught exception's stack trace or full text is sent back in a response",
        ))
    }
}

impl Default for ExceptionDetailsInResponse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionDetailsInResponse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(
            cx,
            &["Content", "Ok", "BadRequest", "StatusCode", "Problem", "WriteAsync", "Json", "ObjectResult"],
        ) {
            let Some(catch) = in_catch(call.node) else { continue };
            let Some(name) =
                catch.child(CATCH_DECL).and_then(|d| d.child(NAME)).map(tx0_syntax::SyntaxNode::text)
            else {
                continue;
            };
            let leaks = call.args.descendants().any(|n| {
                (n.kind() == MEMBER_ACCESS
                    && n.first_child().is_some_and(|r| r.text() == name)
                    && n.text().ends_with(b"StackTrace"))
                    || Call::of(n).is_some_and(|c| {
                        c.named("ToString")
                            && c.arg_count() == 0
                            && c.receiver.is_some_and(|r| r.text() == name)
                    })
            });
            if leaks {
                let method = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`{method}` sends the exception's details to the client"))
                    .emit();
            }
        }
    }
}
