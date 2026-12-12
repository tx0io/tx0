use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, DICT_EXPR, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::format_arguments::parse;
use super::info;
use crate::api::{Args, callee, callee_last, qualified, sole_value};
use crate::scope::Scopes;
use crate::syntax::{string_value, unparen};

/// `logger.info("moved %s to %s", path)`: logging formats the message with `%` only when
/// the record is emitted, and a format that does not fit its arguments makes logging print
/// `--- Logging error ---` with a traceback instead of the message, so the line is lost.
///
/// Checked are calls of `debug`, `info`, `warning`, `error`, `critical`, `exception` and
/// `log` on the name of the `logging` module, of a variable bound once to
/// `logging.getLogger(...)`, or
/// a name such as `logger`, `log`, `_logger`, `_log`, `LOGGER` or `LOG`, whose message
/// is a string literal and that pass arguments to fill it.
///
/// loguru and structlog loggers fill `{}` placeholders instead, so a logger imported from
/// them or made by them is left alone, and so is a message without `%` conversions but with
/// `{` when the logger is known only by its name.
pub(crate) struct LoggingFormatMismatch(RuleInfo);

impl LoggingFormatMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "logging-format-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a logging call's `%` format and its arguments do not fit together",
        ))
    }
}

impl Default for LoggingFormatMismatch {
    fn default() -> Self {
        Self::new()
    }
}

const METHODS: &[&[u8]] =
    &[b"debug", b"info", b"warning", b"warn", b"error", b"critical", b"exception", b"log"];

/// What a receiver is known to be.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Logger {
    /// The `logging` module or a `logging.getLogger(...)` result.
    Stdlib,
    /// A name such as `logger`, of which nothing else is known.
    ByName,
}

/// Modules whose loggers format with `{}` rather than `%`.
fn is_brace_logging(name: &str) -> bool {
    ["loguru", "structlog"]
        .iter()
        .any(|m| name == *m || name.strip_prefix(m).is_some_and(|rest| rest.starts_with('.')))
}

/// Whether a receiver is a logger, and what kind.
fn logger(scopes: &Scopes<'_>, receiver: SyntaxNode<'_>) -> Option<Logger> {
    let receiver = unparen(receiver);
    if let Some(name) = qualified(scopes, receiver) {
        if name == "logging" {
            return Some(Logger::Stdlib);
        }
        if is_brace_logging(&name) {
            return None;
        }
    }
    if let Some(made) =
        sole_value(scopes, receiver).filter(|v| v.kind() == CALL_EXPR).and_then(|v| callee(scopes, v))
    {
        if made == "logging.getLogger" {
            return Some(Logger::Stdlib);
        }
        if is_brace_logging(&made) {
            return None;
        }
    }
    (receiver.kind() == NAME
        && matches!(receiver.text(), b"logger" | b"log" | b"_logger" | b"_log" | b"LOGGER" | b"LOG"))
    .then_some(Logger::ByName)
}

impl Rule for LoggingFormatMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(method) = callee_last(call).filter(|m| METHODS.contains(m)) else { continue };
            let Some(receiver) = call
                .first_child()
                .filter(|c| c.kind() == ATTRIBUTE_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            // A logger is a name, or `logging`; the arguments are read only then.
            if unparen(receiver).kind() != NAME {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            if args.unpacked {
                continue;
            }
            let skip = usize::from(method == b"log");
            let Some(message) = args.positional.get(skip).map(|m| unparen(*m)) else { continue };
            let values = &args.positional[skip + 1..];
            if values.is_empty() {
                continue;
            }
            let Some(format) = string_value(message).filter(|v| !v.bytes) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(kind) = logger(scopes, receiver) else { continue };
            let problem = match parse(&format.value, false) {
                Err(_) => Some("the message is not a valid `%` format".to_owned()),
                // `"job {} failed: {}"` is a loguru or structlog message.
                Ok(conversions)
                    if kind == Logger::ByName && conversions.is_empty() && format.value.contains(&b'{') =>
                {
                    None
                }
                Ok(conversions) => {
                    let named = conversions.iter().filter(|c| c.key.is_some()).count();
                    if named > 0 {
                        let mapping = values.len() == 1 && unparen(values[0]).kind() == DICT_EXPR;
                        (!mapping && values.len() != 1)
                            .then(|| "the message names its values, so it needs one mapping".to_owned())
                    } else {
                        let needed: usize = conversions.iter().map(|c| 1 + c.stars).sum();
                        (needed != values.len()).then(|| {
                            format!(
                                "the message has {needed} conversions, but {} values are given",
                                values.len()
                            )
                        })
                    }
                }
            };
            if let Some(problem) = problem {
                cx.report(message, format!("{problem}, so logging prints an error instead of this line"))
                    .emit();
            }
        }
    }
}
