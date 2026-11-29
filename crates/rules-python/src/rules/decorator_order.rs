use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::FUNCTION_DEF;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::last_name;
use crate::defs::{class_of, decorators};
use crate::metrics::name_span;

/// Decorators applied in an order that does not work:
///
/// - `@classmethod` stacked on `@property`: class properties made this way were
///   deprecated in Python 3.11 and stopped working in 3.13, where the attribute is a
///   bound method instead of a value;
/// - `@abstractmethod` above `@property`, `@classmethod` or `@staticmethod`: decorators
///   apply from the bottom up, and `abstractmethod` cannot mark the object those return,
///   so defining the class raises `AttributeError`. It belongs closest to the function.
pub(crate) struct DecoratorOrder(RuleInfo);

impl DecoratorOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "decorator-order",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method's decorators are stacked in an order that fails or no longer works",
        ))
    }
}

impl Default for DecoratorOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DecoratorOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Nothing in a stub file runs; its decorators only describe the module to type checkers.
        if std::path::Path::new(cx.path()).extension().is_some_and(|e| e.eq_ignore_ascii_case("pyi")) {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if class_of(def).is_none() {
                continue;
            }
            let names: Vec<&[u8]> = decorators(def).filter_map(last_name).collect();
            if names.len() < 2 {
                continue;
            }
            let position = |wanted: &[u8]| names.iter().position(|n| *n == wanted);
            let message =
                if let (Some(class), Some(property)) = (position(b"classmethod"), position(b"property")) {
                    (class < property).then(|| {
                        "`@classmethod` over `@property` no longer makes a class property since Python 3.13"
                            .to_owned()
                    })
                } else {
                    None
                };
            let message = message.or_else(|| {
                let abstract_at = position(b"abstractmethod")?;
                let wrapped = names[abstract_at + 1..]
                    .iter()
                    .find(|n| matches!(**n, b"property" | b"classmethod" | b"staticmethod"))?;
                Some(format!(
                    "`@abstractmethod` above `@{}` raises `AttributeError`; it belongs closest to the function",
                    String::from_utf8_lossy(wrapped)
                ))
            });
            let Some(message) = message else { continue };
            cx.report_span(name_span(def), crate::symbol(def), message).emit();
        }
    }
}
