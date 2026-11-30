use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, PREFIX_EXPR, TYPEOF_KW};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Constant, constant, operation, recovered, unparen};

/// `typeof x === "strnig"`: `typeof` gives one of eight strings, so a comparison of its
/// result with any other string, or with something that is not a string at all such as
/// `undefined`, has a fixed outcome and is almost always a typo.
///
/// The eight are `undefined`, `object`, `boolean`, `number`, `bigint`, `string`, `symbol`
/// and `function`, and old versions of Internet Explorer also gave `unknown` for some
/// host objects, which code that supports them still tests. Only literals are compared,
/// and `undefined` only when it is the global one.
///
/// Where the misspelled name is close to one of the eight, or `undefined` is compared
/// rather than `"undefined"`, the fix writes the name that was probably meant. It changes
/// what the comparison gives, so it is offered as unsafe.
pub(crate) struct TypeofComparison(RuleInfo);

impl TypeofComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "typeof-comparison",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of `typeof` is compared with a value it never has",
        ))
    }
}

impl Default for TypeofComparison {
    fn default() -> Self {
        Self::new()
    }
}

const TYPES: [&str; 8] =
    ["bigint", "boolean", "function", "number", "object", "string", "symbol", "undefined"];

impl Rule for TypeofComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !["===", "!==", "==", "!="].contains(&op.operator) || recovered(expr) {
                continue;
            }
            let other = if is_typeof(op.left) {
                unparen(op.right)
            } else if is_typeof(op.right) {
                unparen(op.left)
            } else {
                continue;
            };
            if is_typeof(other) {
                continue;
            }
            let (message, meant) = match constant(other) {
                Some(Constant::String(s)) if TYPES.contains(&s.as_str()) || s == "unknown" => continue,
                Some(Constant::String(s)) => match closest(&s) {
                    Some(meant) => {
                        let quote = char::from(other.text().first().copied().unwrap_or(b'"'));
                        let quote = if quote == '`' || quote == '\'' { quote } else { '"' };
                        (
                            format!("`typeof` never gives \"{s}\"; did you mean \"{meant}\"?"),
                            Some(format!("{quote}{meant}{quote}")),
                        )
                    }
                    None => (format!("`typeof` never gives \"{s}\""), None),
                },
                Some(_) => {
                    ("`typeof` gives a string, so this comparison has a fixed result".to_owned(), None)
                }
                None => {
                    let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                    if scopes.global(other) != Some("undefined") {
                        continue;
                    }
                    (
                        "`typeof` gives a string, never `undefined`; compare with \"undefined\"".to_owned(),
                        Some("\"undefined\"".to_owned()),
                    )
                }
            };
            let mut report = cx.report(other, message);
            if let Some(meant) = meant {
                report = report.fix(
                    Applicability::Unsafe,
                    format!("compare with {meant}"),
                    vec![replace(other, meant)],
                );
            }
            report.emit();
        }
    }
}

fn is_typeof(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == TYPEOF_KW)
}

/// The type name that a misspelling most likely stands for: one at most two edits away.
fn closest(word: &str) -> Option<&'static str> {
    let lower = word.to_ascii_lowercase();
    TYPES.iter().map(|t| (distance(&lower, t), *t)).filter(|(d, _)| *d <= 2).min().map(|(_, t)| t)
}

/// The Levenshtein distance between two ASCII words.
fn distance(a: &str, b: &str) -> usize {
    let b = b.as_bytes();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.bytes().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous + usize::from(ca != *cb);
            previous = row[j + 1];
            row[j + 1] = substitution.min(row[j] + 1).min(previous + 1);
        }
    }
    row[b.len()]
}
