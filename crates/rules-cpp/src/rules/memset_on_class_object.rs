use tx0_cpp::kind::{AMP, CLASS_SPEC, PREFIX_EXPR, THIS_EXPR};

use crate::cxx::{HEAVY, class_members, class_name, std_type};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Such objects are not plain bytes: overwriting them destroys the pointer to the virtual
/// table or the pointers inside the members, and copying them byte by byte shares heap memory
/// between two owners. Assignment, constructors or `std::fill` work on them correctly. The
/// class must be defined in the file.
pub(crate) struct MemsetOnClassObject(RuleInfo);

impl MemsetOnClassObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "memset-on-class-object",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`memset`, `memcpy` or `memmove` writes over an object of a class with virtual functions or with string or container members",
        ))
    }
}

impl Default for MemsetOnClassObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemsetOnClassObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::named(cx, &[b"memset", b"memcpy", b"memmove"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        // The classes of the file whose objects are not plain bytes.
        let mut unsafe_classes: Vec<(&[u8], tx0_syntax::SyntaxNode<'_>)> = Vec::new();
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            let members = class_members(class);
            let virtual_function = members.iter().any(|m| m.function.is_some() && m.is_virtual());
            let heavy = members.iter().any(|m| m.is_data() && std_type(cx, m.specifiers, &HEAVY).is_some());
            if virtual_function || heavy {
                unsafe_classes.push((name, class));
            }
        }
        if unsafe_classes.is_empty() {
            return;
        }
        for call in calls {
            if !super::library_function(&scopes, call.name()) {
                continue;
            }
            let Some(arguments) = call.arguments() else { continue };
            let Some(first) = arguments.first().map(|a| unparen(*a)) else { continue };
            let class = if first.kind() == THIS_EXPR {
                first
                    .ancestors()
                    .find(|a| a.kind() == CLASS_SPEC)
                    .and_then(|c| unsafe_classes.iter().find(|(_, n)| *n == c))
            } else if first.kind() == PREFIX_EXPR && first.child_token(AMP).is_some() {
                let decl = first.first_child().and_then(|o| scopes.decl_of(o)).filter(crate::cxx::by_value);
                let type_name = decl
                    .and_then(|d| d.specifiers)
                    .and_then(|s| s.child(tx0_cpp::kind::TYPEDEF_NAME))
                    .and_then(crate::cxx::segments)
                    .and_then(|s| s.last().copied());
                type_name.and_then(|t| unsafe_classes.iter().find(|(n, _)| *n == t))
            } else {
                None
            };
            let Some((name, _)) = class else { continue };
            let function = String::from_utf8_lossy(call.name());
            let class_name = String::from_utf8_lossy(name);
            cx.report(call.node, format!("`{function}` treats an object of `{class_name}` as plain bytes"))
                .note("the class has virtual functions or members that own memory; assign or construct the object instead")
                .emit();
        }
    }
}
