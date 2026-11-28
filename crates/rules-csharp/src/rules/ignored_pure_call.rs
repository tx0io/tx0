use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use crate::syntax::Call;

use super::info;

/// The methods of `Math` and `MathF`, the path functions of `Path`, `string.Format`,
/// `string.Join` and `string.Concat`, and the factories of `TimeSpan` and `Guid` have no
/// effect besides their result. A call whose result is dropped does nothing, which usually
/// means that an assignment was forgotten.
pub(crate) struct IgnoredPureCall(RuleInfo);

impl IgnoredPureCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-pure-call",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a static method that only computes a value, such as `Math.Max` or `Path.Combine`, is called and its result dropped",
        ))
    }
}

impl Default for IgnoredPureCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredPureCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Math", "Path", "string.", "String.", "TimeSpan", "Guid"]) {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            let Some(receiver) = call.receiver else { continue };
            let class = String::from_utf8_lossy(receiver.text()).into_owned();
            let class = class.strip_prefix("System.").unwrap_or(&class);
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            let pure = match class {
                "Math" | "MathF" => !name.starts_with("Throw"),
                "Path" | "IO.Path" => PATH_METHODS.contains(&name.as_str()),
                "string" | "String" => matches!(
                    name.as_str(),
                    "Format" | "Join" | "Concat" | "IsNullOrEmpty" | "IsNullOrWhiteSpace"
                ),
                "TimeSpan" => name.starts_with("From"),
                "Guid" => name == "NewGuid",
                _ => false,
            };
            if pure {
                cx.report(
                    call.node,
                    format!("the result of `{class}.{name}` is dropped, so the call does nothing"),
                )
                .note("assign the result")
                .emit();
            }
        }
    }
}

const PATH_METHODS: [&str; 10] = [
    "Combine",
    "Join",
    "GetFileName",
    "GetFileNameWithoutExtension",
    "GetExtension",
    "GetDirectoryName",
    "GetFullPath",
    "ChangeExtension",
    "GetRelativePath",
    "GetPathRoot",
];
