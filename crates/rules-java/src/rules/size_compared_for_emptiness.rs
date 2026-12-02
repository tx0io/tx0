use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};

use super::info;
use tx0_java::kind::BINARY_EXPR;

use super::facts::int_value;
use super::support::{calls_named, string_value};
use crate::scope::Scopes;
use crate::syntax::{Call, operation, unparen};
use crate::types::{STRING, type_of};

/// `list.size() == 0`, `name.length() > 0` and `name.equals("")` ask whether something is
/// empty the long way round; `isEmpty()` says it directly, and for some collections it is
/// also cheaper than counting.
///
/// Reported is `size()` or `length()` without arguments compared with 0 by `==`, `!=`, `>`
/// or `<=`, or with 1 by `<` or `>=`, and `equals("")` or `"".equals(x)` on strings.
/// Where the build file names a Java before 15, which has `isEmpty()` on strings but not on
/// other character sequences, `length()` counts only on a `String`.
pub(crate) struct SizeComparedForEmptiness(RuleInfo);

impl SizeComparedForEmptiness {
    pub(crate) fn new() -> Self {
        Self(info(
            "size-compared-for-emptiness",
            Tier::All,
            Level::Warning,
            &["style"],
            "emptiness is tested by comparing a size or length with 0 or by equality with an empty string",
        ))
    }
}

impl Default for SizeComparedForEmptiness {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeComparedForEmptiness {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR, tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let (call, operator, value) = if let Some(v) = int_value(op.right) {
                (op.left, op.operator, v)
            } else if let Some(v) = int_value(op.left) {
                let flipped = match op.operator {
                    ">" => "<",
                    "<" => ">",
                    ">=" => "<=",
                    "<=" => ">=",
                    other => other,
                };
                (op.right, flipped, v)
            } else {
                continue;
            };
            let Some(parts) = Call::of(unparen(call)) else { continue };
            if !(parts.named("size") || parts.named("length"))
                || parts.arg_count() != 0
                || parts.receiver.is_none()
            {
                continue;
            }
            // `CharSequence.isEmpty`, as on a `StringBuilder`, came with Java 15.
            if parts.named("length")
                && crate::version::before(cx, 15)
                && parts.receiver.is_none_or(|r| type_of(&scopes, r) != Some(STRING))
            {
                continue;
            }
            let emptiness = matches!((operator, value), ("==" | "!=" | ">" | "<=", 0) | ("<" | ">=", 1));
            if emptiness {
                found.push((
                    expr,
                    format!("`{}` tests for emptiness; `isEmpty()` says so directly", cx.one_line(expr)),
                ));
            }
        }
        for (node, call) in calls_named(cx, &["equals"]) {
            let Some(arg) = call.arguments().next().filter(|_| call.arg_count() == 1) else { continue };
            let Some(receiver) = call.receiver else { continue };
            let empty_arg =
                string_value(arg).is_some_and(|s| s.is_empty()) && type_of(&scopes, receiver) == Some(STRING);
            let empty_receiver = string_value(receiver).is_some_and(|s| s.is_empty());
            if empty_arg || empty_receiver {
                found.push((
                    node,
                    format!("`{}` tests for emptiness; `isEmpty()` says so directly", cx.one_line(node)),
                ));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
