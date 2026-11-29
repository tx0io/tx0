use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::sizeof_pointer_length::sizeof_operand;
use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::Call;

/// `strncat(buf, s, sizeof(buf))`: the last argument of `strncat` is the most it appends,
/// not the size of the buffer. It writes that many characters after those already in the
/// buffer and then a terminating zero, so even into an empty buffer it can write one byte
/// past the end. The room left, `sizeof(buf) - strlen(buf) - 1`, was meant.
///
/// The length must be exactly `sizeof` of the destination, a variable declared in the
/// file, and the function the C library's.
pub(crate) struct StrncatSize(RuleInfo);

impl StrncatSize {
    pub(crate) fn new() -> Self {
        Self(info(
            "strncat-size",
            Tier::Default,
            Level::Warning,
            &["bug", "security", "cwe-805"],
            "`strncat` is given the size of its destination as the number of characters to append",
        ))
    }
}

impl Default for StrncatSize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrncatSize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["strncat"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("strncat") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(tx0_c::kind::CALL_EXPR).filter_map(Call::of) {
            if call.name() != b"strncat" || !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [destination, _, length] = args.as_slice() else { continue };
            let Some(sized) = sizeof_operand(*length) else { continue };
            let Some(decl) = scopes.decl_of(sized).filter(super::super::scope::Decl::is_object) else {
                continue;
            };
            if scopes.decl_of(*destination) != Some(decl) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(decl.name.text()).into_owned();
            cx.report(
                *length,
                format!("`strncat` can append `sizeof({name})` characters after those already in `{name}`"),
            )
            .note(format!("the limit is the room left: `sizeof({name}) - strlen({name}) - 1`"))
            .emit();
        }
    }
}
