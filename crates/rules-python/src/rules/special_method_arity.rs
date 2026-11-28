use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::defs::{Params, class_of, decorators, has_default, name};

/// `def __exit__(self):`, `def __eq__(self):`: Python calls special methods with a fixed
/// number of arguments, `__exit__` with the exception's type, value and traceback, and
/// `__eq__` with the other operand. A method that cannot take that many, or needs more,
/// raises `TypeError` when Python calls it, often far from the definition.
///
/// The counts include `self` and follow the data model of the language reference.
/// Methods with decorators, methods that take `*args`, and special methods whose
/// arguments vary, such as `__init__`, `__call__`, `__pow__` and `__round__`, are left
/// alone, and so are stubs, whose overloads describe each way of calling a method.
pub(crate) struct SpecialMethodArity(RuleInfo);

impl SpecialMethodArity {
    pub(crate) fn new() -> Self {
        Self(info(
            "special-method-arity",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a special method takes a different number of arguments than Python passes it",
        ))
    }
}

impl Default for SpecialMethodArity {
    fn default() -> Self {
        Self::new()
    }
}

/// How many arguments, `self` included, Python passes to a special method: the fewest and
/// the most.
fn expected(name: &[u8]) -> Option<(usize, usize)> {
    let name = std::str::from_utf8(name).ok()?.strip_prefix("__")?.strip_suffix("__")?;
    Some(match name {
        "del" | "repr" | "str" | "bytes" | "hash" | "bool" | "len" | "length_hint" | "iter" | "next"
        | "reversed" | "neg" | "pos" | "abs" | "invert" | "complex" | "int" | "float" | "index" | "enter"
        | "aenter" | "await" | "aiter" | "anext" | "ceil" | "floor" | "trunc" | "sizeof" | "fspath"
        | "copy" | "reduce" | "getnewargs" | "getnewargs_ex" => (1, 1),
        "format" | "lt" | "le" | "eq" | "ne" | "gt" | "ge" | "getattr" | "getattribute" | "delattr"
        | "getitem" | "delitem" | "contains" | "missing" | "reduce_ex" | "setstate" | "deepcopy"
        | "instancecheck" | "subclasscheck" | "delete" | "add" | "sub" | "mul" | "matmul" | "truediv"
        | "floordiv" | "mod" | "divmod" | "lshift" | "rshift" | "and" | "xor" | "or" | "radd" | "rsub"
        | "rmul" | "rmatmul" | "rtruediv" | "rfloordiv" | "rmod" | "rdivmod" | "rlshift" | "rrshift"
        | "rand" | "rxor" | "ror" | "iadd" | "isub" | "imul" | "imatmul" | "itruediv" | "ifloordiv"
        | "imod" | "ilshift" | "irshift" | "iand" | "ixor" | "ior" => (2, 2),
        "get" | "setattr" | "setitem" | "set" | "set_name" => (3, 3),
        "exit" | "aexit" => (4, 4),
        _ => return None,
    })
}

impl Rule for SpecialMethodArity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().rsplit_once('.').is_some_and(|(_, extension)| extension == "pyi") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(method) = name(def) else { continue };
            let Some((fewest, most)) = expected(method) else { continue };
            if class_of(def).is_none() || decorators(def).next().is_some() {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            if params.star.is_some() || params.keyword_only.iter().any(|p| !has_default(*p)) {
                continue;
            }
            let takes = params.positional.len();
            let needs = takes - params.defaults;
            if needs <= fewest && takes >= most {
                continue;
            }
            let shown = String::from_utf8_lossy(method).into_owned();
            let passed = if fewest == most { format!("{fewest}") } else { format!("{fewest} or {most}") };
            let range =
                def.child_token(IDENT).map_or_else(|| def.text_range(), tx0_syntax::SyntaxToken::text_range);
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(def),
                format!(
                    "Python calls `{shown}` with {passed} arguments counting `self`, but it takes {}",
                    described(needs, takes)
                ),
            )
            .emit();
        }
    }
}

fn described(needs: usize, takes: usize) -> String {
    if needs == takes { format!("{takes}") } else { format!("{needs} to {takes}") }
}
