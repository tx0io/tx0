use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ANONYMOUS_METHOD, CONDITIONAL_ACCESS, FOREACH_STMT, IN_KW, INVOCATION_EXPR, LAMBDA_EXPR, LOCAL_DECL,
    MEMBER_ACCESS, NAME, NAME_REF, QUERY_EXPR, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{BODIES, Call, LOOPS, enclosing_body, has_word_modifier, unparen, writes};
use crate::types::{type_child, type_text};

/// A LINQ query such as `var active = users.Where(u => u.Active);` is not a list but a
/// recipe: every `Count()`, `Any()`, `ToList()` or `foreach` over `active` runs it again,
/// from the source, with every lambda in it. For a query on a database that is one round
/// trip per use; for a sequence built by an iterator, it may even give other elements the
/// second time. Materializing the query once with `ToList()` or `ToArray()` does the work
/// once.
///
/// Reported are locals declared with `var`, `IEnumerable<T>`, `IQueryable<T>` or
/// `IOrderedEnumerable<T>` whose initializer is a query expression or a call of a deferred
/// operator such as `Where` or `Select` with a lambda, when the method enumerates the local
/// twice, or once on every pass of a loop around it. A use in a lambda counts once: in a
/// query on a database such as `ids.Contains(x.Id)` it is translated into one query. Composing a further query from the
/// local, as in `query.Skip(10).Take(10)`, does not count as an enumeration. Locals that are
/// assigned again, or whose name is declared once more in the method, are left alone.
pub(crate) struct QueryEnumeratedTwice(RuleInfo);

impl QueryEnumeratedTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "query-enumerated-twice",
            Tier::Recommended,
            Level::Warning,
            &["bug", "performance"],
            "a deferred LINQ query held in a local is enumerated more than once, so it runs again each time",
        ))
    }
}

impl Default for QueryEnumeratedTwice {
    fn default() -> Self {
        Self::new()
    }
}

/// Operators that build a new query without running the one they are called on.
const DEFERRED: &[&str] = &[
    "Where",
    "Select",
    "SelectMany",
    "OrderBy",
    "OrderByDescending",
    "ThenBy",
    "ThenByDescending",
    "GroupBy",
    "Join",
    "GroupJoin",
    "SkipWhile",
    "TakeWhile",
    "Zip",
    "DistinctBy",
    "ExceptBy",
    "IntersectBy",
    "UnionBy",
];

/// Operators without a lambda that are deferred when the query they are called on is.
const DEFERRED_ON_QUERY: &[&str] =
    &["Skip", "Take", "Distinct", "Reverse", "Append", "Prepend", "DefaultIfEmpty", "Cast", "OfType"];

/// Calls that run the query they are called on.
const ENUMERATING: &[&str] = &[
    "Count",
    "LongCount",
    "Any",
    "All",
    "First",
    "FirstOrDefault",
    "Last",
    "LastOrDefault",
    "Single",
    "SingleOrDefault",
    "ElementAt",
    "ElementAtOrDefault",
    "Contains",
    "Sum",
    "Min",
    "Max",
    "MinBy",
    "MaxBy",
    "Average",
    "Aggregate",
    "ToList",
    "ToArray",
    "ToDictionary",
    "ToHashSet",
    "ToLookup",
    "SequenceEqual",
    "GetEnumerator",
    "CountAsync",
    "LongCountAsync",
    "AnyAsync",
    "AllAsync",
    "FirstAsync",
    "FirstOrDefaultAsync",
    "LastAsync",
    "LastOrDefaultAsync",
    "SingleAsync",
    "SingleOrDefaultAsync",
    "ContainsAsync",
    "SumAsync",
    "MinAsync",
    "MaxAsync",
    "AverageAsync",
    "ToListAsync",
    "ToArrayAsync",
    "ToDictionaryAsync",
];

impl Rule for QueryEnumeratedTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(LOCAL_DECL) {
            if decl.child_tokens().any(|t| t.text() == b"using") || has_word_modifier(decl, "const") {
                continue;
            }
            let Some(ty) = type_child(decl).map(type_text) else { continue };
            let typed = ["IEnumerable<", "IQueryable<", "IOrderedEnumerable<", "IOrderedQueryable<"];
            if ty != "var" && !typed.iter().any(|t| ty.starts_with(t)) {
                continue;
            }
            let Some(scope) = decl.parent() else { continue };
            for declarator in decl.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let Some(name) = declarator.child(NAME) else { continue };
                let Some(value) = declarator.children().filter(|c| c.kind() != NAME).last() else { continue };
                if !lazy(unparen(value)) {
                    continue;
                }
                let name = name.text();
                if writes(scope, name) || declared_again(decl, name) {
                    continue;
                }
                let mut uses = Vec::new();
                for found in scope.descendants().filter(|n| n.kind() == NAME_REF && n.text() == name) {
                    if found.text_range().start < decl.text_range().end || found.children().next().is_some() {
                        continue;
                    }
                    if enumerates(found) {
                        uses.push((found, repeated(found, scope)));
                    }
                }
                let shown = String::from_utf8_lossy(name).into_owned();
                match uses.as_slice() {
                    [(only, true)] => {
                        cx.report(
                            *only,
                            format!("the query `{shown}` is run again on every pass of the loop"),
                        )
                        .label(value, "a deferred query, not a list")
                        .note("materialize it once before the loop with `ToList()` or `ToArray()`")
                        .emit();
                    }
                    [] | [_] => {}
                    [(first, _), (second, _), ..] => {
                        cx.report(
                            *second,
                            format!("the query `{shown}` is enumerated again here, and runs again"),
                        )
                        .label(*first, "first enumerated here")
                        .note("materialize it once with `ToList()` or `ToArray()`")
                        .emit();
                    }
                }
            }
        }
    }
}

/// Whether an expression is a deferred query: a query expression, or a deferred operator
/// called with a lambda, or one without a lambda called on such a query.
fn lazy(value: SyntaxNode<'_>) -> bool {
    if value.kind() == QUERY_EXPR {
        return true;
    }
    let Some(call) = Call::of(value) else { return false };
    let Some(receiver) = call.receiver else { return false };
    let name = std::str::from_utf8(call.name.text()).unwrap_or_default();
    if DEFERRED.contains(&name) {
        return call.arguments().any(|a| [LAMBDA_EXPR, ANONYMOUS_METHOD].contains(&unparen(a).kind()));
    }
    DEFERRED_ON_QUERY.contains(&name) && lazy(unparen(receiver))
}

/// Whether a use of the local runs the query: a call of an enumerating operator on it, or a
/// `foreach` over it.
fn enumerates(use_: SyntaxNode<'_>) -> bool {
    let Some(parent) = use_.parent() else { return false };
    let kind = parent.kind();
    if kind == FOREACH_STMT {
        return parent.child_token(IN_KW).is_some_and(|t| t.text_range().end <= use_.text_range().start)
            && parent.children().any(|c| c.id() == use_.id());
    }
    if (kind == MEMBER_ACCESS || kind == CONDITIONAL_ACCESS)
        && parent.first_child().is_some_and(|c| c.id() == use_.id())
        && parent.parent().is_some_and(|g| g.kind() == INVOCATION_EXPR)
    {
        let Some(call) = parent.parent().and_then(Call::of) else { return false };
        return ENUMERATING.iter().any(|n| call.named(n));
    }
    false
}

/// Whether a use runs on every pass of a loop that lies within the scope of the local: in
/// the body or condition of the loop, not in the collection a `foreach` evaluates once, and
/// not in a lambda within the loop.
fn repeated(use_: SyntaxNode<'_>, scope: SyntaxNode<'_>) -> bool {
    let mut child = use_;
    for ancestor in use_.ancestors() {
        if ancestor.id() == scope.id() {
            return false;
        }
        // A lambda may run once per element or, in a query on a database, not at all: a
        // query in it is translated with the lambda and enumerated once.
        if BODIES.contains(&ancestor.kind()) {
            return false;
        }
        if LOOPS.contains(&ancestor.kind()) {
            let collection = ancestor.kind() == FOREACH_STMT
                && ancestor
                    .child_token(IN_KW)
                    .is_some_and(|t| t.text_range().end <= child.text_range().start)
                && ancestor.children().last().is_some_and(|body| body.id() != child.id());
            if !collection {
                return true;
            }
        }
        child = ancestor;
    }
    false
}

/// Whether the name of the local is declared once more in the member around it, as a lambda
/// parameter or another local, so that a use of the name may mean the other one.
fn declared_again(decl: SyntaxNode<'_>, name: &[u8]) -> bool {
    let mut function = enclosing_body(decl);
    while let Some(outer) = function.and_then(enclosing_body) {
        function = Some(outer);
    }
    let Some(function) = function else { return true };
    function.descendants().filter(|n| n.kind() == NAME && n.text() == name).count() > 1
}
