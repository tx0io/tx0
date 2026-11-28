use tx0_c::kind::NAME_REF;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `open(path, O_WRONLY | O_CREAT)`: with `O_CREAT` or `O_TMPFILE`, `open` reads a third
/// argument for the permissions of the new file; without one it takes whatever is on the
/// stack or in a register, and the file gets arbitrary permissions.
pub(crate) struct OpenCreateWithoutMode(RuleInfo);

impl OpenCreateWithoutMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "open-create-without-mode",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-732"],
            "`open` is asked to create a file but is not given the permissions for it",
        ))
    }
}

impl Default for OpenCreateWithoutMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OpenCreateWithoutMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["open", "openat"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"open", b"openat"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let flags_index = usize::from(call.name() == b"openat") + 1;
            if args.len() != flags_index + 1 {
                continue;
            }
            let creates = args[flags_index].descendants().any(|n| {
                n.kind() == NAME_REF
                    && (n.text() == b"O_CREAT" || n.text() == b"O_TMPFILE")
                    && !scopes.mentions(n.text())
            });
            if !creates || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.node, format!("`{name}` may create the file but is not given its permissions"))
                .note("pass the mode, such as `0644`, as the last argument")
                .emit();
        }
    }
}
