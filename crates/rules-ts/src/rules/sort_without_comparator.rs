use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, AWAIT_EXPR, CALL_EXPR, DECLARATOR, LITERAL, NAME_REF, STRING, TYPE_ANNOTATION,
};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{arguments, member, recovered, token_str, unparen};

/// `scores.sort()`: without a compare function, `sort` and `toSorted` convert the elements
/// to strings and order them by UTF-16 code units, so `[10, 9, 1]` becomes `[1, 10, 9]`
/// and names sort upper case before lower case. A compare function, as `(a, b) => a - b`
/// or `a.localeCompare(b)`, says which order is meant.
///
/// Arrays of strings that are meant to be in code unit order are sorted this way on
/// purpose, which is why the rule is strict. Arrays known to hold strings are left alone:
/// the keys of an object, the pieces of `split`, the names `readdir` gives, a list of string
/// literals, a variable or parameter declared `string[]`, and a variable whose only value is
/// one of these; and so is `URLSearchParams.sort()`, which takes no compare function.
pub(crate) struct SortWithoutComparator(RuleInfo);

impl SortWithoutComparator {
    pub(crate) fn new() -> Self {
        Self(info(
            "sort-without-comparator",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`sort` or `toSorted` is called without a compare function and orders elements as strings",
        ))
    }
}

impl Default for SortWithoutComparator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SortWithoutComparator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["sort", "toSorted"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only calls of `sort` and `toSorted` are looked at.
        let text = cx.text();
        if !text.contains("sort") && !text.contains("toSorted") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method @ ("sort" | "toSorted"))) = call.first_child().and_then(member) else {
                continue;
            };
            if !arguments(call).is_empty() || call.child(tx0_ts::kind::ARG_LIST).is_none() || recovered(call)
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if of_strings(scopes, receiver, 4) {
                continue;
            }
            cx.report(
                call,
                format!("`{method}()` without a compare function orders the elements as strings"),
            )
            .emit();
        }
    }
}

/// Whether a value is known to be an array of strings, or search parameters: see
/// [`SortWithoutComparator`]. Variables are followed `depth` steps.
fn of_strings(scopes: &Scopes<'_>, receiver: SyntaxNode<'_>, depth: u8) -> bool {
    let mut receiver = unparen(receiver);
    if receiver.kind() == AWAIT_EXPR {
        let Some(inner) = receiver.children().last() else { return false };
        receiver = unparen(inner);
    }
    let kind = receiver.kind();
    if kind == CALL_EXPR {
        let Some((object, name)) = receiver.first_child().and_then(member) else { return false };
        return match name {
            "split" | "getOwnPropertyNames" | "readdirSync" | "readdir" => true,
            "keys" => object.last_token().is_some_and(|t| token_str(t) == "Object"),
            "sort" | "toSorted" | "slice" | "filter" | "reverse" | "toReversed" => {
                depth > 0 && of_strings(scopes, object, depth - 1)
            }
            _ => false,
        };
    }
    if kind == ARRAY_EXPR {
        let mut elements = receiver.children().peekable();
        return elements.peek().is_some()
            && elements.all(|e| e.kind() == LITERAL && e.first_token().is_some_and(|t| t.kind() == STRING));
    }
    if kind == NAME_REF && depth > 0 && declared_strings(scopes, receiver, depth) {
        return true;
    }
    receiver.last_token().is_some_and(|t| {
        let name = token_str(t);
        name.ends_with("searchParams") || name.ends_with("SearchParams")
    })
}

/// Whether a name is declared once as `string[]`, `Array<string>` or a readonly form of
/// them, or is a `const` whose value is known to hold strings.
fn declared_strings(scopes: &Scopes<'_>, name: SyntaxNode<'_>, depth: u8) -> bool {
    let Target::Variable(var) = scopes.resolve(name) else { return false };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
    if !matches!(
        binding.kind,
        BindingKind::Const | BindingKind::Let | BindingKind::Var | BindingKind::Parameter
    ) {
        return false;
    }
    if let Some(annotation) = binding.node.child(TYPE_ANNOTATION) {
        let text: String = String::from_utf8_lossy(annotation.text())
            .chars()
            .filter(|c| !c.is_whitespace() && *c != ':')
            .collect();
        let text = text.strip_prefix("readonly").unwrap_or(&text);
        return matches!(text, "string[]" | "Array<string>" | "ReadonlyArray<string>");
    }
    binding.kind == BindingKind::Const
        && binding.node.kind() == DECLARATOR
        && binding
            .node
            .children()
            .last()
            .is_some_and(|value| value != name && of_strings(scopes, value, depth - 1))
}
