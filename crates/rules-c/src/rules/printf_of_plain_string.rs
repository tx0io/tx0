use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `printf("%s", line)` and `printf("%s\n", line)` parse a format only to copy one string,
/// which `fputs(line, stdout)` and `puts(line)` do directly.
pub(crate) struct PrintfOfPlainString(RuleInfo);

impl PrintfOfPlainString {
    pub(crate) fn new() -> Self {
        Self(info(
            "printf-of-plain-string",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`printf` prints a single string through `\"%s\"`, which `fputs` or `puts` does without parsing a format",
        ))
    }
}

impl Default for PrintfOfPlainString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrintfOfPlainString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"printf"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            if args.len() != 2 {
                continue;
            }
            let Some(format) = literal_string(args[0]) else { continue };
            let instead = match format.as_slice() {
                b"%s" => "fputs(s, stdout)",
                b"%s\\n" => "puts(s)",
                _ => continue,
            };
            if call.node.parent().is_none_or(|p| p.kind() != tx0_c::kind::EXPR_STMT) {
                continue;
            }
            cx.report(call.node, format!("`printf` copies one string here; `{instead}` does the same"))
                .emit();
        }
    }
}
