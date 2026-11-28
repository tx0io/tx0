use tx0_cpp::kind::{ARG_LIST, DECLARATION, INIT_DECLARATOR, INITIALIZER_LIST, THIS_EXPR};

use crate::cxx::{std_calls, std_type};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::shared_ptr<T>(this)` makes a new control block; if another `shared_ptr` already owns
/// the object, both delete it. A class derived from `std::enable_shared_from_this` gets a
/// shared pointer to itself with `shared_from_this()`.
pub(crate) struct SharedPtrFromThis(RuleInfo);

impl SharedPtrFromThis {
    pub(crate) fn new() -> Self {
        Self(info(
            "shared-ptr-from-this",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `std::shared_ptr` is created from `this`, which starts a second, independent owner count for the object",
        ))
    }
}

impl Default for SharedPtrFromThis {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SharedPtrFromThis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("shared_ptr") {
            return;
        }
        let mut found = Vec::new();
        for (call, _) in std_calls(cx, &["shared_ptr"]) {
            if let Some([only]) = call.arguments().as_deref() {
                found.push(*only);
            }
        }
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["shared_ptr"]).is_none() {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let args = init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST);
                if let Some(first) = args.and_then(|a| a.children().next()) {
                    found.push(first);
                }
            }
        }
        for value in found {
            if unparen(value).kind() != THIS_EXPR {
                continue;
            }
            cx.report(value, "a `std::shared_ptr` is made from `this`, with an owner count of its own")
                .note("derive from `std::enable_shared_from_this` and call `shared_from_this()`")
                .emit();
        }
    }
}
