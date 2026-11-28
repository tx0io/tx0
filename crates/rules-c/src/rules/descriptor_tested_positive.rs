use tx0_c::kind::{BINARY_EXPR, GT, LT_EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant, function_of};
use crate::scope::Scopes;
use crate::syntax::operation;

/// `fd = open(path, O_RDONLY); if (fd > 0)`: these functions return -1 on failure and any
/// non-negative descriptor on success, 0 included when standard input is closed, as in
/// daemons. Testing `fd >= 0` or `fd != -1` handles every descriptor.
///
/// The variable must be assigned the result in the same function.
pub(crate) struct DescriptorTestedPositive(RuleInfo);

impl DescriptorTestedPositive {
    pub(crate) fn new() -> Self {
        Self(info(
            "descriptor-tested-positive",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-253"],
            "a file descriptor from `open`, `socket` or the like is tested with `> 0`, which treats descriptor 0 as a failure",
        ))
    }
}

impl Default for DescriptorTestedPositive {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DescriptorTestedPositive {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let opens = Calls::named(
            cx,
            &[
                b"open",
                b"openat",
                b"socket",
                b"accept",
                b"accept4",
                b"dup",
                b"creat",
                b"memfd_create",
                b"eventfd",
                b"epoll_create1",
                b"inotify_init1",
                b"timerfd_create",
                b"signalfd",
            ],
        );
        let mut descriptors = Vec::new();
        for call in opens {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(parent) = call.node.parent() else { continue };
            let target = match parent.kind() {
                k if k == tx0_c::kind::ASSIGN_EXPR => {
                    operation(parent).filter(|o| o.right == call.node).and_then(|o| scopes.decl_of(o.left))
                }
                k if k == tx0_c::kind::INIT_DECLARATOR => parent
                    .first_child()
                    .and_then(crate::syntax::declarator_name)
                    .and_then(|n| scopes.declared(n)),
                _ => None,
            };
            if let (Some(decl), Some(function)) = (target, function_of(call.node)) {
                descriptors.push((decl, function, call.name()));
            }
        }
        if descriptors.is_empty() {
            return;
        }
        let found: Vec<_> = cx.nodes_of(BINARY_EXPR).collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            let variable = if (op.op() == GT || op.op() == LT_EQ) && constant(op.right) == Some(0) {
                op.left
            } else {
                continue;
            };
            let Some(decl) = scopes.decl_of(variable) else { continue };
            let Some((_, _, from)) =
                descriptors.iter().find(|(d, f, _)| *d == decl && function_of(expr) == Some(*f))
            else {
                continue;
            };
            if !as_written(&scopes, expr) {
                continue;
            }
            let (name, from) = (crate::facts::name_of(decl.name), String::from_utf8_lossy(from).into_owned());
            cx.report(expr, format!("`{name}` comes from `{from}`, for which 0 is a valid descriptor"))
                .note("test for -1, or `>= 0`")
                .emit();
        }
    }
}
