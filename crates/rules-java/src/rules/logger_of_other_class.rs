use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_LITERAL, DECLARATOR, FIELD_DECL};

use super::support::{calls_named, initializer};
use crate::decl;
use crate::syntax::unparen;

/// `private static final Logger LOG = LoggerFactory.getLogger(OrderService.class);` in
/// `UserService` sends its messages under the name of `OrderService`, so they are filtered
/// and configured as if they came from there. This usually happens when a class is copied.
///
/// Reported is a field initialized with `getLogger` of a class literal whose class is
/// neither the class of the field nor a class around it.
pub(crate) struct LoggerOfOtherClass(RuleInfo);

impl LoggerOfOtherClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "logger-of-other-class",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a logger is named after another class than the one it is declared in",
        ))
    }
}

impl Default for LoggerOfOtherClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoggerOfOtherClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["getLogger"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getLogger"]) {
            let Some(declarator) = node.parent().filter(|p| p.kind() == DECLARATOR) else { continue };
            if initializer(declarator) != Some(node)
                || declarator.parent().is_none_or(|f| f.kind() != FIELD_DECL)
            {
                continue;
            }
            let Some(literal) = call.arguments().next().map(unparen).filter(|a| a.kind() == CLASS_LITERAL)
            else {
                continue;
            };
            let Some(named) = literal
                .first_child()
                .and_then(|t| t.tokens().filter(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind())).last())
            else {
                continue;
            };
            let enclosing: Vec<&[u8]> = node
                .ancestors()
                .filter(|a| {
                    [
                        tx0_java::kind::CLASS_DECL,
                        tx0_java::kind::ENUM_DECL,
                        tx0_java::kind::RECORD_DECL,
                        tx0_java::kind::INTERFACE_DECL,
                    ]
                    .contains(&a.kind())
                })
                .filter_map(decl::name)
                .collect();
            if !enclosing.is_empty() && !enclosing.contains(&named.text()) {
                let name = String::from_utf8_lossy(named.text());
                found.push((
                    literal,
                    format!("this logger is named after `{name}`, not the class it belongs to"),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
