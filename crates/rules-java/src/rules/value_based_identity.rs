use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{BINARY_EXPR, LITERAL};

use super::facts::has_class;
use crate::scope::Scopes;
use crate::syntax::{one_line, operation, unparen};

/// `LocalDate`, `Instant`, `Duration`, `Optional` and the other value-based classes of the
/// JDK make no promise about identity: two equal values may or may not be the same object,
/// as their documentation says, so `==` gives results that change between runs and
/// versions. `equals` compares their values.
///
/// Reported is `==` or `!=` between two operands of which one has one of these classes, by
/// its declaration or creation, and neither is `null`, outside the JDK's own `java.`
/// packages, which compare their cached instances on purpose.
pub(crate) struct ValueBasedIdentity(RuleInfo);

impl ValueBasedIdentity {
    pub(crate) fn new() -> Self {
        Self(info(
            "value-based-identity",
            Tier::Default,
            Level::Error,
            &["bug"],
            "values of a value-based class such as LocalDate or Optional are compared with == or !=",
        ))
    }
}

impl Default for ValueBasedIdentity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ValueBasedIdentity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        // The JDK's own classes compare their cached instances on purpose.
        if scopes.package().is_some_and(|p| p.starts_with("java.")) {
            return;
        }
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            if unparen(op.left).kind() == LITERAL || unparen(op.right).kind() == LITERAL {
                continue;
            }
            let class = VALUE_BASED.iter().find(|q| {
                has_class(&scopes, op.left, q, &["now", "of", "parse"])
                    || has_class(&scopes, op.right, q, &["now", "of", "parse"])
            });
            if let Some(class) = class {
                let simple = class.rsplit('.').next().unwrap_or(class);
                found
                    .push((expr, format!("`{}` compares `{simple}` values by identity", one_line(cx, expr))));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Value-based classes of the JDK.
const VALUE_BASED: [&str; 14] = [
    "java.time.LocalDate",
    "java.time.LocalTime",
    "java.time.LocalDateTime",
    "java.time.Instant",
    "java.time.Duration",
    "java.time.Period",
    "java.time.ZonedDateTime",
    "java.time.OffsetDateTime",
    "java.time.Year",
    "java.time.YearMonth",
    "java.time.MonthDay",
    "java.util.Optional",
    "java.util.OptionalInt",
    "java.util.OptionalLong",
];
