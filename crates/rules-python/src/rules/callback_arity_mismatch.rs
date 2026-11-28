use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, LAMBDA_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, callee_last};
use crate::defs::{Params, has_default};
use crate::scope::Scopes;

/// `sorted(items, key=lambda: rank)`, `map(lambda a, b: a + b, values)`: the builtins call
/// their function with a fixed number of arguments, one for `key=` and for `filter`, and
/// one per iterable for `map`. A lambda that takes another number raises `TypeError` on
/// the first element.
///
/// Checked are lambdas given as `key=` to `sorted`, `min`, `max` and `.sort()`, and as the
/// function of `map` and `filter`.
pub(crate) struct CallbackArityMismatch(RuleInfo);

impl CallbackArityMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "callback-arity-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a lambda takes a different number of arguments than the builtin calls it with",
        ))
    }
}

impl Default for CallbackArityMismatch {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a lambda can be called with `count` positional arguments.
fn accepts(lambda: SyntaxNode<'_>, count: usize) -> bool {
    let Some(params) = Params::of(lambda) else { return true };
    let takes = params.positional.len();
    let needs = takes - params.defaults;
    let keyword_needed = params.keyword_only.iter().any(|p| !has_default(*p));
    !keyword_needed && needs <= count && (count <= takes || params.star.is_some())
}

impl Rule for CallbackArityMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = callee_last(call) else { continue };
            if !matches!(name, b"sorted" | b"min" | b"max" | b"sort" | b"map" | b"filter") {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            let (lambda, count) = if matches!(name, b"map" | b"filter") {
                let Some(first) = args.positional.first().copied() else { continue };
                if args.unpacked {
                    continue;
                }
                let count = if name == b"map" { args.positional.len() - 1 } else { 1 };
                (first, count)
            } else {
                let Some(key) = args.keyword("key") else { continue };
                (key, 1)
            };
            if lambda.kind() != LAMBDA_EXPR || count == 0 || accepts(lambda, count) {
                continue;
            }
            // `.sort` is a method of any receiver; the others must be the builtins.
            if name != b"sort" {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if call.first_child().and_then(|c| scopes.builtin(c)).is_none() {
                    continue;
                }
            }
            let shown = String::from_utf8_lossy(name).into_owned();
            let arguments = if count == 1 { "1 argument".to_owned() } else { format!("{count} arguments") };
            cx.report(
                lambda,
                format!("`{shown}` calls this lambda with {arguments}, which it does not take"),
            )
            .emit();
        }
    }
}
