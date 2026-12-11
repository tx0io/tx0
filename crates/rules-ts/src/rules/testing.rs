//! Calls of test frameworks as the test rules find them: suites, tests and hooks of Jest,
//! Vitest, Mocha, Jasmine and the Node test runner, assertions, and the queries of Testing
//! Library.

use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};
use tx0_ts::kind::{CALL_EXPR, MEMBER_EXPR, NAME_REF};

use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{arguments, callee, is_name_token, token_str, unparen};

/// What a call of a test framework registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Suite,
    Test,
    Hook,
}

/// A call that registers a suite, test or hook.
#[derive(Clone, Debug)]
pub(super) struct TestCall<'a> {
    pub(super) call: SyntaxNode<'a>,
    pub(super) role: Role,
    /// The function as written first, as `it`, `describe` or `beforeEach`.
    pub(super) base: &'a str,
    /// The names after it, as `only` in `it.only` or `each` in `test.each`.
    pub(super) modifiers: Vec<&'a str>,
    /// Whether the call is that of a table, as `test.each([...])(title, fn)`.
    pub(super) table: Option<SyntaxNode<'a>>,
}

impl<'a> TestCall<'a> {
    /// The title, the first argument of a suite or test.
    pub(super) fn title(&self) -> Option<SyntaxNode<'a>> {
        if self.role == Role::Hook {
            return None;
        }
        arguments(self.call).first().map(|a| unparen(*a))
    }

    /// The function that holds the body of the suite, test or hook.
    pub(super) fn callback(&self) -> Option<SyntaxNode<'a>> {
        arguments(self.call).into_iter().map(unparen).find(|a| super::react::is_plain_function(*a))
    }

    pub(super) fn has(&self, modifier: &str) -> bool {
        self.modifiers.contains(&modifier)
    }
}

/// The role of a framework function by its name.
fn role(base: &str) -> Option<Role> {
    Some(match base {
        "describe" | "fdescribe" | "xdescribe" | "context" | "xcontext" | "suite" => Role::Suite,
        "it" | "fit" | "xit" | "test" | "xtest" | "specify" | "xspecify" => Role::Test,
        "beforeEach" | "afterEach" | "beforeAll" | "afterAll" | "before" | "after" | "setup" | "teardown"
        | "suiteSetup" | "suiteTeardown" => Role::Hook,
        _ => return None,
    })
}

/// The names of a callee as written, as `["it", "only"]` for `it.only`.
fn names(expr: SyntaxNode<'_>) -> Option<Vec<&str>> {
    let expr = unparen(expr);
    if expr.kind() == NAME_REF {
        return Some(vec![token_str(expr.first_token()?)]);
    }
    if expr.kind() == MEMBER_EXPR {
        let mut out = names(expr.first_child()?)?;
        out.push(token_str(expr.last_token().filter(|t| is_name_token(*t))?));
        return Some(out);
    }
    None
}

/// The test framework call that a call is, if it is one.
pub(super) fn test_call(call: SyntaxNode<'_>) -> Option<TestCall<'_>> {
    if call.kind() != CALL_EXPR {
        return None;
    }
    let target = callee(call)?;
    let (path, table) = if target.kind() == CALL_EXPR {
        // `test.each(table)(title, fn)`
        let path = names(callee(target)?)?;
        if path.last() != Some(&"each") {
            return None;
        }
        (path, Some(target))
    } else {
        (names(target)?, None)
    };
    let (mut base, mut modifiers) = path.split_first()?;
    // Playwright's `test.describe(...)`, `test.describe.serial(...)` and `test.beforeEach(...)`:
    // the name after `test` says the role.
    if *base == "test"
        && let Some((inner, rest)) = modifiers.split_first()
        && matches!(role(inner), Some(Role::Suite | Role::Hook))
    {
        (base, modifiers) = (inner, rest);
    }
    let role = role(base)?;
    let known = modifiers.iter().all(|m| {
        matches!(
            *m,
            "only"
                | "skip"
                | "each"
                | "concurrent"
                | "todo"
                | "failing"
                | "sequential"
                | "shuffle"
                | "fails"
                | "runIf"
                | "skipIf"
                | "serial"
                | "parallel"
        )
    });
    if !known {
        return None;
    }
    Some(TestCall { call, role, base, modifiers: modifiers.to_vec(), table })
}

/// Every test framework call of a file, in text order. Files that do not mention any of
/// the framework names give none.
pub(super) fn test_calls<'a>(cx: &Context<'a>) -> Vec<TestCall<'a>> {
    let text = cx.text();
    if !(text.contains("it(") || text.contains("test") || text.contains("describe") || text.contains("it.")) {
        return Vec::new();
    }
    let ids = cx.shared(|_| {
        let mut scopes = None;
        let mut ids: Vec<NodeId> = cx
            .nodes_of(CALL_EXPR)
            .filter(|c| first_name(*c).is_some_and(|n| role(n).is_some()) && test_call(*c).is_some())
            .filter(|c| {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                !declared_here(scopes, *c)
            })
            .map(tx0_syntax::SyntaxNode::id)
            .collect();
        ids.sort_by_key(|id| id.0);
        TestCallIds(ids)
    });
    let tree = cx.tree();
    ids.0.iter().filter_map(|id| test_call(tree.node(*id))).collect()
}

/// The first name of a call's callee, as `it` for `it.only(...)` and `test` for
/// `test.each(...)(...)`, found without allocating.
fn first_name(call: SyntaxNode<'_>) -> Option<&str> {
    let mut node = call.first_child()?;
    loop {
        match node.kind() {
            k if k == NAME_REF => return node.first_token().map(token_str),
            k if k == MEMBER_EXPR || k == CALL_EXPR => node = node.first_child()?,
            k if k == tx0_ts::kind::PAREN_EXPR => node = node.first_child()?,
            _ => return None,
        }
    }
}

/// Whether the first name of a call's callee is declared in the file other than by an
/// import, as a local helper named `test` or `fit` is.
fn declared_here(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
    let mut target = callee(call);
    while let Some(inner) = target.and_then(|t| {
        if t.kind() == CALL_EXPR { callee(t) } else { t.first_child().filter(|_| t.kind() == MEMBER_EXPR) }
    }) {
        target = Some(unparen(inner));
    }
    let Some(base) = target.filter(|t| t.kind() == NAME_REF) else { return false };
    match scopes.resolve(base) {
        Target::Variable(var) => {
            scopes.bindings(var).any(|b| !matches!(b.kind, BindingKind::Import | BindingKind::TypeImport))
        }
        _ => false,
    }
}

/// The test framework calls of a file, found once for all rules.
struct TestCallIds(Vec<NodeId>);

/// An `expect(subject)` chain: the subject and the names and calls that follow it.
#[derive(Clone, Debug)]
pub(super) struct Expect<'a> {
    /// The call `expect(...)`.
    pub(super) start: SyntaxNode<'a>,
    pub(super) subject: Option<SyntaxNode<'a>>,
    /// The names after `expect(...)`, as `["not", "toBe"]`.
    pub(super) chain: Vec<&'a str>,
    /// The outermost node of the chain.
    pub(super) end: SyntaxNode<'a>,
    /// The call of the last name, if the chain ends with a call.
    pub(super) matcher_call: Option<SyntaxNode<'a>>,
}

impl<'a> Expect<'a> {
    /// The arguments of the matcher call.
    pub(super) fn matcher_args(&self) -> Vec<SyntaxNode<'a>> {
        self.matcher_call.map(arguments).unwrap_or_default()
    }

    /// The last name of the chain, the matcher of Jest or the last word of Chai.
    pub(super) fn matcher(&self) -> Option<&'a str> {
        self.chain.last().copied()
    }

    pub(super) fn negated(&self) -> bool {
        self.chain.contains(&"not")
    }
}

/// The calls of `expect` in a file, kept apart from the calls of test functions.
struct ExpectCalls(Vec<NodeId>);

/// The `expect(...)` chains of a file.
pub(super) fn expects<'a>(cx: &Context<'a>) -> Vec<Expect<'a>> {
    if !cx.text_has("expect") {
        return Vec::new();
    }
    let ids = cx.shared(|_| {
        ExpectCalls(
            cx.nodes_of(CALL_EXPR)
                .filter(|c| callee(*c).is_some_and(|t| t.kind() == NAME_REF && t.text() == b"expect"))
                .map(tx0_syntax::SyntaxNode::id)
                .collect(),
        )
    });
    let tree = cx.tree();
    let mut out = Vec::new();
    for call in ids.0.iter().map(|id| tree.node(*id)) {
        let subject = arguments(call).first().map(|a| unparen(*a));
        let mut chain = Vec::new();
        let mut end = call;
        let mut matcher_call = None;
        while let Some(parent) = end.parent() {
            if parent.kind() == MEMBER_EXPR && parent.first_child() == Some(end) {
                let Some(name) = parent.last_token().filter(|t| is_name_token(*t)) else { break };
                chain.push(token_str(name));
                matcher_call = None;
                end = parent;
            } else if parent.kind() == CALL_EXPR && parent.first_child() == Some(end) && end != call {
                matcher_call = Some(parent);
                end = parent;
            } else {
                break;
            }
        }
        out.push(Expect { start: call, subject, chain, end, matcher_call });
    }
    out
}

/// The query of Testing Library that a call makes, as `getByText`, if its name is one:
/// `getBy`, `getAllBy`, `queryBy`, `queryAllBy`, `findBy` or `findAllBy` followed by a
/// capital letter.
pub(super) fn query(call: SyntaxNode<'_>) -> Option<&str> {
    let name = crate::syntax::callee_name(call)?;
    let rest = ["getBy", "getAllBy", "queryBy", "queryAllBy", "findBy", "findAllBy"]
        .iter()
        .find_map(|p| name.strip_prefix(p))?;
    rest.starts_with(|c: char| c.is_ascii_uppercase()).then_some(name)
}

/// The innermost test framework call whose callback contains a node, with the callback.
pub(super) fn owner(node: SyntaxNode<'_>) -> Option<(TestCall<'_>, SyntaxNode<'_>)> {
    let mut child = node;
    for ancestor in node.ancestors() {
        if super::react::is_plain_function(child)
            && ancestor.kind() == tx0_ts::kind::ARG_LIST
            && let Some(found) = ancestor.parent().and_then(test_call)
        {
            return Some((found, child));
        }
        child = ancestor;
    }
    None
}
