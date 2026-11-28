use tx0_cpp::kind::TEMPLATE_ID;

use crate::cxx::std_name;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Copying a `std::auto_ptr` moves the pointer out of the source and leaves it null, which
/// containers and algorithms do not expect. It was deprecated in C++11 and removed in C++17;
/// `std::unique_ptr` has the same purpose with explicit moves.
pub(crate) struct AutoPtr(RuleInfo);

impl AutoPtr {
    pub(crate) fn new() -> Self {
        Self(info(
            "auto-ptr",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`std::auto_ptr` is used, whose copies silently transfer ownership and which C++17 removed",
        ))
    }
}

impl Default for AutoPtr {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AutoPtr {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("auto_ptr") {
            return;
        }
        for id in cx.nodes_of(TEMPLATE_ID) {
            let Some(name) = id.parent().filter(|p| p.kind() == tx0_cpp::kind::QUALIFIED_NAME).or(Some(id))
            else {
                continue;
            };
            if name != id && name.children().last() != Some(id) {
                continue;
            }
            if std_name(cx, name, &["auto_ptr"]).is_none() {
                continue;
            }
            cx.report(id, "`std::auto_ptr` transfers ownership on copy and was removed in C++17")
                .note("use `std::unique_ptr`, which moves only when asked with `std::move`")
                .emit();
        }
    }
}
