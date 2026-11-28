use tx0_c::kind::{ASSIGN_EXPR, ATOMIC_KW, ATOMIC_SPEC, FIELD_EXPR, VOLATILE_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::facts::Calls;
use crate::scope::{DeclKind, Scopes};

/// `static int stop; void on_term(int s) { stop = 1; }`: a handler can interrupt the
/// program between any two instructions, and only writes to objects of type `volatile
/// sig_atomic_t` (or lock-free atomics) are defined there; the main loop may also never
/// see a plain variable change, since the compiler keeps it in a register.
///
/// The handler must be a function of the file passed to `signal` or stored in the
/// `sa_handler` of a `struct sigaction`.
pub(crate) struct SignalHandlerWritesPlainGlobal(RuleInfo);

impl SignalHandlerWritesPlainGlobal {
    pub(crate) fn new() -> Self {
        Self(info(
            "signal-handler-writes-plain-global",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-662"],
            "a signal handler assigns a variable at file scope that is not `volatile sig_atomic_t`",
        ))
    }
}

impl Default for SignalHandlerWritesPlainGlobal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SignalHandlerWritesPlainGlobal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut handlers: Vec<&[u8]> = Vec::new();
        for call in Calls::named(cx, &[b"signal"]) {
            if let Some(args) = call.arguments()
                && let Some(handler) = args.get(1).filter(|a| a.kind() == tx0_c::kind::NAME_REF)
            {
                handlers.push(handler.text());
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = crate::syntax::operation(assign) else { continue };
            let left = crate::syntax::unparen(op.left);
            if left.kind() == FIELD_EXPR
                && left.last_token().is_some_and(|t| t.text() == b"sa_handler" || t.text() == b"sa_sigaction")
                && crate::syntax::unparen(op.right).kind() == tx0_c::kind::NAME_REF
            {
                handlers.push(crate::syntax::unparen(op.right).text());
            }
        }
        if handlers.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for def in cx.nodes_of(tx0_c::kind::FUNCTION_DEF) {
            let Some((name, _)) = super::defined_name(def) else { continue };
            if !handlers.contains(&name.as_bytes()) {
                continue;
            }
            for assign in def.descendants().filter(|n| n.kind() == ASSIGN_EXPR) {
                let Some(op) = crate::syntax::operation(assign) else { continue };
                let Some(decl) =
                    scopes.decl_of(op.left).filter(|d| d.kind == DeclKind::Global && d.certain())
                else {
                    continue;
                };
                let Some(specifiers) = decl.specifiers else { continue };
                let text = specifiers.text();
                let safe = (specifiers.child_token(VOLATILE_KW).is_some()
                    && text.windows(12).any(|w| w == b"sig_atomic_t"))
                    || specifiers.child_token(ATOMIC_KW).is_some()
                    || specifiers.child(ATOMIC_SPEC).is_some()
                    || text.windows(7).any(|w| w == b"atomic_");
                if !safe
                    && crate::types::derivations(decl.declarator.unwrap_or(decl.node))
                        .is_some_and(|d| d.is_empty())
                {
                    found.push((assign, decl.name));
                }
            }
        }
        for (assign, name) in found {
            let shown = crate::facts::name_of(name);
            cx.report(
                assign,
                format!("the signal handler writes `{shown}`, which is not `volatile sig_atomic_t`"),
            )
            .emit();
        }
    }
}
