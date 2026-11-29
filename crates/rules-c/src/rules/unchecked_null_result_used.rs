use tx0_c::kind::{ARG_LIST, ARROW, FIELD_EXPR, INDEX_EXPR, PREFIX_EXPR, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::Call;

/// `*strchr(line, '\n') = '\0';` or `strlen(getenv("HOME"))`: `strchr`, `getenv`,
/// `localtime`, `fopen` and the like return a null pointer when there is nothing to
/// return, and using the result directly dereferences it.
///
/// The result must be dereferenced right where it is returned, with `*`, `->` or `[]`, or
/// given as a string to `strlen`, `strcmp`, `strcpy`, `strcat`, `strdup` or `atoi`; a
/// statement that makes the same call twice, once to test it, or that is guarded by an
/// `if` that makes it, is left alone, and so is `strchr(s, '\0')`, which finds the
/// terminator of every string.
pub(crate) struct UncheckedNullResultUsed(RuleInfo);

impl UncheckedNullResultUsed {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-null-result-used",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-476"],
            "the result of a library function that returns a null pointer on failure is dereferenced or passed on without a check",
        ))
    }
}

impl Default for UncheckedNullResultUsed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncheckedNullResultUsed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, NULLABLE) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let mut node = call.node;
            while let Some(parent) = node.parent().filter(|p| p.kind() == tx0_c::kind::PAREN_EXPR) {
                node = parent;
            }
            let Some(parent) = node.parent() else { continue };
            let used = match parent.kind() {
                k if k == PREFIX_EXPR => parent.first_token().is_some_and(|t| t.kind() == STAR),
                k if k == FIELD_EXPR => {
                    parent.child_token(ARROW).is_some() && parent.first_child() == Some(node)
                }
                k if k == INDEX_EXPR => parent.first_child() == Some(node),
                k if k == ARG_LIST => parent.parent().and_then(Call::of).is_some_and(|outer| {
                    CONSUMERS.contains(&outer.name()) && library_function(&scopes, outer.name())
                }),
                _ => false,
            };
            // The same call made elsewhere in the statement is likely its check, as in
            // `getenv("X") ? atoi(getenv("X")) : 0`.
            let statement = call.node.ancestors().find(|a| crate::syntax::is_statement(a.kind()));
            let same_call = |scope: tx0_syntax::SyntaxNode<'_>| {
                scope.descendants().any(|n| {
                    n.kind() == tx0_c::kind::CALL_EXPR
                        && n != call.node
                        && crate::syntax::same_tokens(n, call.node)
                })
            };
            // The same call in the statement, or in the condition of an enclosing `if`.
            let checked = statement.is_some_and(same_call)
                || call
                    .node
                    .ancestors()
                    .filter(|a| a.kind() == tx0_c::kind::IF_STMT)
                    .any(|i| i.first_child().is_some_and(same_call));
            if !used || checked || finds_terminator(&call) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                call.node,
                format!("`{name}` may return a null pointer, which is used here without a check"),
            )
            .emit();
        }
    }
}

/// Whether a call searches a string for its terminator, `strchr(s, 0)` or
/// `strrchr(s, '\0')`, which never fails.
fn finds_terminator(call: &Call<'_>) -> bool {
    (call.name() == b"strchr" || call.name() == b"strrchr")
        && call.arguments().and_then(|a| a.get(1).copied()).and_then(crate::facts::constant) == Some(0)
}

/// Library functions that return a null pointer when they find or make nothing.
const NULLABLE: &[&[u8]] = &[
    b"strchr",
    b"strrchr",
    b"strstr",
    b"memchr",
    b"strpbrk",
    b"getenv",
    b"localtime",
    b"gmtime",
    b"fopen",
    b"fdopen",
    b"tmpfile",
    b"getpwnam",
    b"getpwuid",
    b"getgrnam",
    b"getgrgid",
    b"strdup",
    b"malloc",
    b"calloc",
    b"realloc",
    b"opendir",
    b"readdir",
];

/// Library functions that read through a string argument without checking it.
const CONSUMERS: &[&[u8]] = &[
    b"strlen",
    b"strcmp",
    b"strncmp",
    b"strcpy",
    b"strncpy",
    b"strcat",
    b"strncat",
    b"strdup",
    b"atoi",
    b"atol",
    b"strtol",
    b"strtoul",
    b"strcasecmp",
    b"fputs",
    b"puts",
];
