use tx0_cpp::kind::{BASE_CLAUSE, BASE_SPEC, CATCH_CLAUSE, CLASS_SPEC, PARAM, TRY_STMT, TYPEDEF_NAME};

use crate::cxx::{class_name, segments};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Handlers are tried in order, and a handler for a base class catches the derived classes
/// too: after `catch (const std::exception &)`, a `catch (const std::runtime_error &)` never
/// runs. The more derived handler goes first. The rule knows the exception classes of the
/// standard library and the classes of the file with one base class.
pub(crate) struct UnreachableHandler(RuleInfo);

impl UnreachableHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "unreachable-handler",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an exception handler comes after a handler for one of its base classes, which catches everything it would",
        ))
    }
}

impl Default for UnreachableHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreachableHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const STANDARD: [(&str, &str); 22] = [
            ("logic_error", "exception"),
            ("runtime_error", "exception"),
            ("bad_alloc", "exception"),
            ("bad_cast", "exception"),
            ("bad_typeid", "exception"),
            ("bad_exception", "exception"),
            ("bad_function_call", "exception"),
            ("bad_weak_ptr", "exception"),
            ("bad_variant_access", "exception"),
            ("bad_optional_access", "exception"),
            ("domain_error", "logic_error"),
            ("invalid_argument", "logic_error"),
            ("length_error", "logic_error"),
            ("out_of_range", "logic_error"),
            ("future_error", "logic_error"),
            ("range_error", "runtime_error"),
            ("overflow_error", "runtime_error"),
            ("underflow_error", "runtime_error"),
            ("system_error", "runtime_error"),
            ("bad_array_new_length", "bad_alloc"),
            ("bad_any_cast", "bad_cast"),
            ("format_error", "runtime_error"),
        ];
        if !cx.text().contains("catch") {
            return;
        }
        // Classes of the file with one base class, by name.
        let mut local: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            let Some(clause) = class.child(BASE_CLAUSE) else { continue };
            let bases: Vec<_> = clause.children().filter(|c| c.kind() == BASE_SPEC).collect();
            let [base] = bases.as_slice() else { continue };
            let Some(base_name) =
                base.child(TYPEDEF_NAME).and_then(segments).and_then(|s| s.last().map(|l| l.to_vec()))
            else {
                continue;
            };
            local.push((name.to_vec(), base_name));
        }
        let base_of = |name: &[u8]| -> Option<Vec<u8>> {
            local.iter().find(|(n, _)| n.as_slice() == name).map(|(_, b)| b.clone()).or_else(|| {
                STANDARD.iter().find(|(n, _)| n.as_bytes() == name).map(|(_, b)| b.as_bytes().to_vec())
            })
        };
        let inherits = |mut name: Vec<u8>, ancestor: &[u8]| {
            for _ in 0..16 {
                match base_of(&name) {
                    Some(base) if base == ancestor => return true,
                    Some(base) => name = base,
                    None => return false,
                }
            }
            false
        };
        let caught = |clause: tx0_syntax::SyntaxNode<'_>| -> Option<Vec<u8>> {
            let param = clause.child(PARAM)?;
            let name = param.child(tx0_cpp::kind::SPECIFIERS)?.child(TYPEDEF_NAME)?;
            segments(name).and_then(|s| s.last().map(|l| l.to_vec()))
        };
        let mut found = Vec::new();
        for statement in cx.nodes_of(TRY_STMT) {
            let clauses: Vec<_> = statement.children().filter(|c| c.kind() == CATCH_CLAUSE).collect();
            for (i, later) in clauses.iter().enumerate() {
                let Some(derived) = caught(*later) else { continue };
                let earlier =
                    clauses[..i].iter().find(|e| caught(**e).is_some_and(|b| inherits(derived.clone(), &b)));
                if let Some(earlier) = earlier {
                    found.push((
                        later.child(PARAM).unwrap_or(*later),
                        earlier.child(PARAM).unwrap_or(*earlier),
                        derived,
                    ));
                }
            }
        }
        for (later, earlier, derived) in found {
            let class = String::from_utf8_lossy(&derived).into_owned();
            cx.report(
                later,
                format!("this handler for `{class}` never runs; an earlier handler catches its base class"),
            )
            .label(earlier, "catches it first")
            .note("put handlers for derived classes before those for their bases")
            .emit();
        }
    }
}
