use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{
    CALL_EXPR, COLON, COMMA, DICT_COMP, DICT_EXPR, DOUBLE_STAR_PARAM, NAME, PARAM, SUBSCRIPT_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::api::{Args, Keyword, callee, keyword_constant, method_call, qualified, sole_value};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

use super::info;

/// `d.get(key, None)` spells out the default of `get`; `d.get(key)` says the same. The fix
/// removes the argument, and is offered only when the receiver is known to be a dict or a
/// mapping: a class of the project may define a `get` whose default is required.
pub(crate) struct GetWithNoneDefault(RuleInfo);

impl GetWithNoneDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "get-with-none-default",
            Tier::All,
            Level::Note,
            &["style"],
            "`dict.get` is given `None` as its default, which is already what it returns for a missing key",
        ))
    }
}

impl Default for GetWithNoneDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GetWithNoneDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has(".get(") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, b"get")) = method_call(call) else { continue };
            let Some(args) = Args::of(call) else { continue };
            let [key, default] = args.positional.as_slice() else { continue };
            if !args.keywords.is_empty() || args.unpacked || keyword_constant(*default) != Some(Keyword::None)
            {
                continue;
            }
            let start = key.text_range().end;
            let end = default.text_range().end;
            let comma = call
                .child(tx0_python::kind::ARG_LIST)
                .is_some_and(|l| l.child_tokens().filter(|t| t.kind() == COMMA).count() == 1);
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let fixable = comma && known_mapping(scopes, receiver);
            let mut report = cx.report(*default, "`None` is already the default of `get`");
            if fixable {
                report = report.fix(
                    Applicability::Safe,
                    "remove the default",
                    vec![Edit { span: Span::new(start, end), replacement: String::new() }],
                );
            }
            report.emit();
        }
    }
}

/// Types whose `get` takes `None` as its default.
fn is_mapping_type(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or(name);
    matches!(
        last,
        "dict"
            | "Dict"
            | "Mapping"
            | "MutableMapping"
            | "OrderedDict"
            | "defaultdict"
            | "DefaultDict"
            | "Counter"
    ) && (name == last || name.starts_with("typing.") || name.starts_with("collections."))
}

/// Whether an expression is known to be a dict or a mapping of the standard library: a dict
/// display or comprehension, a call of `dict` and the like, `os.environ`, `**kwargs`, a
/// parameter annotated with such a type, or a name bound once to one of these.
fn known_mapping(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if matches!(expr.kind(), k if k == DICT_EXPR || k == DICT_COMP) {
        return true;
    }
    if expr.kind() == CALL_EXPR {
        return callee(scopes, expr).is_some_and(|c| is_mapping_type(&c));
    }
    if qualified(scopes, expr).is_some_and(|q| q == "os.environ") {
        return true;
    }
    if expr.kind() != NAME {
        return false;
    }
    let Target::Variable(var) = scopes.resolve(expr) else { return false };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
    if binding.kind == BindingKind::Parameter {
        let param = binding.node;
        if param.kind() == DOUBLE_STAR_PARAM {
            return true;
        }
        if param.kind() != PARAM || param.child_token(COLON).is_none() {
            return false;
        }
        let Some(annotation) = param.first_child().map(unparen) else { return false };
        let base =
            if annotation.kind() == SUBSCRIPT_EXPR { annotation.first_child() } else { Some(annotation) };
        return base.and_then(|b| qualified(scopes, b)).is_some_and(|q| is_mapping_type(&q));
    }
    sole_value(scopes, expr).is_some_and(|v| {
        let v = unparen(v);
        v.kind() != NAME && known_mapping(scopes, v)
    })
}
