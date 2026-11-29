use tx0_c::kind::{ASSIGN_EXPR, EQ, INIT_DECLARATOR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, function_of, name_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, unparen};

/// `f = fopen(path, "r"); ... free(f);` or `p = malloc(n); ... fclose(p);`: each kind of
/// resource has its own function to release it, `fclose` for `fopen`, `pclose` for
/// `popen`, `closedir` for `opendir` and `free` for the allocation functions, and the wrong
/// one corrupts memory or leaks the resource.
///
/// The variable must be local to the function and every value assigned to it there must
/// come from functions of the same kind.
pub(crate) struct ReleaseMismatch(RuleInfo);

impl ReleaseMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "release-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-762"],
            "a resource is released with the function for another kind of resource",
        ))
    }
}

impl Default for ReleaseMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReleaseMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let releasers: [&[u8]; 4] = [b"free", b"fclose", b"pclose", b"closedir"];
        // The source of each variable is looked up once per function, so that a function
        // with thousands of releases does not walk itself once per release.
        let mut sources = std::collections::HashMap::new();
        for call in Calls::named(cx, &releasers) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [arg] = args.as_slice() else { continue };
            let Some(decl) = scopes.decl_of(*arg) else { continue };
            if decl.kind != DeclKind::Local || !decl.certain() {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            let key = (function.text_range().start, decl.node.text_range().start);
            let source = *sources.entry(key).or_insert_with(|| only_source(&scopes, function, decl));
            let Some(source) = source else { continue };
            let Some(expected) = releaser(source) else { continue };
            if expected == call.name()
                || !library_function(&scopes, source)
                || !as_written(&scopes, call.node)
            {
                continue;
            }
            let name = name_of(decl.name);
            let used = String::from_utf8_lossy(call.name()).into_owned();
            let from = String::from_utf8_lossy(source).into_owned();
            let wanted = String::from_utf8_lossy(expected).into_owned();
            cx.report(call.callee, format!("`{name}` comes from `{from}` but is released with `{used}`"))
                .note(format!("what `{from}` returns is released with `{wanted}`"))
                .emit();
        }
    }
}

/// The function that releases what an allocating function returns.
fn releaser(source: &[u8]) -> Option<&'static [u8]> {
    match source {
        b"fopen" | b"fdopen" | b"freopen" | b"tmpfile" => Some(b"fclose"),
        b"popen" => Some(b"pclose"),
        b"opendir" | b"fdopendir" => Some(b"closedir"),
        b"malloc" | b"calloc" | b"realloc" | b"strdup" | b"strndup" => Some(b"free"),
        _ => None,
    }
}

/// The name of the one kind of function whose results are stored in the variable in the
/// function, by assignment or initializer.
fn only_source<'a>(scopes: &Scopes<'_>, function: SyntaxNode<'a>, decl: Decl<'a>) -> Option<&'a [u8]> {
    let mut found: Option<&'a [u8]> = None;
    let mut store = |value: SyntaxNode<'a>| -> bool {
        let mut value = unparen(value);
        while value.kind() == tx0_c::kind::CAST_EXPR {
            match value.children().last() {
                Some(inner) => value = unparen(inner),
                None => break,
            }
        }
        let Some(call) = Call::of(value) else { return false };
        let Some(kind) = releaser(call.name()) else { return false };
        match found {
            Some(previous) if releaser(previous) != Some(kind) => false,
            _ => {
                found = Some(call.name());
                true
            }
        }
    };
    if decl.node.kind() == INIT_DECLARATOR && decl.node.child_token(EQ).is_some() {
        let value = decl.node.children().last()?;
        if !store(value) {
            return None;
        }
    }
    for node in function.descendants() {
        if node.kind() == ASSIGN_EXPR {
            let target = node.first_child()?;
            if scopes.decl_of(target) == Some(decl)
                && (node.child_token(EQ).is_none() || !store(node.children().nth(1)?))
            {
                return None;
            }
        }
    }
    found
}
