use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{ARG_LIST, DECLARATION, INIT_DECLARATOR, INITIALIZER_LIST, SPECIFIERS};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{info, library_function};
use crate::cxx::{arguments, std_template};
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `std::unique_ptr<char> name(strdup(text));` or `std::shared_ptr<FILE> f(fopen(path, "r"));`:
/// without a deleter of its own, a smart pointer releases what it owns with `delete`, but
/// memory from `malloc`, `calloc`, `realloc` or `strdup` must be released with `free`, and a
/// stream from `fopen` with `fclose`. Releasing it with `delete` is undefined, and a stream
/// is never flushed or closed.
///
/// The rule looks at declarations of `std::unique_ptr` with a single template argument and
/// of `std::shared_ptr` given a single constructor argument, and at `reset` of a variable
/// so declared, when the pointer comes straight from one of the functions of the C library
/// named above that the file does not declare itself.
pub(crate) struct SmartPointerOfCAllocation(RuleInfo);

impl SmartPointerOfCAllocation {
    pub(crate) fn new() -> Self {
        Self(info(
            "smart-pointer-of-c-allocation",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-762"],
            "a smart pointer without a deleter owns memory or a stream from the C library, which it releases with `delete`",
        ))
    }
}

impl Default for SmartPointerOfCAllocation {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions of the C library that hand out what `delete` must not release, with the
/// function that releases it.
const ALLOCATORS: &[(&[u8], &str)] = &[
    (b"malloc", "free"),
    (b"calloc", "free"),
    (b"realloc", "free"),
    (b"strdup", "free"),
    (b"strndup", "free"),
    (b"aligned_alloc", "free"),
    (b"fopen", "fclose"),
    (b"fdopen", "fclose"),
    (b"tmpfile", "fclose"),
    (b"popen", "pclose"),
    (b"opendir", "closedir"),
];

/// The allocator a pointer comes from, with its release, if it is a call of one of
/// [`ALLOCATORS`], possibly through a cast.
fn allocation<'a>(
    scopes: &Scopes<'_>,
    expr: SyntaxNode<'a>,
) -> Option<(&'static [u8], &'static str, SyntaxNode<'a>)> {
    let mut expr = unparen(expr);
    while [tx0_cpp::kind::CAST_EXPR, tx0_cpp::kind::CXX_CAST_EXPR].contains(&expr.kind()) {
        expr = unparen(expr.children().last()?);
    }
    let call = Call::of(expr)?;
    let (name, release) = ALLOCATORS.iter().find(|(n, _)| *n == call.name())?;
    library_function(scopes, name).then_some((*name, *release, expr))
}

impl Rule for SmartPointerOfCAllocation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("_ptr") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found: Vec<(SyntaxNode<'_>, &str, &[u8], &str)> = Vec::new();
        for declaration in cx.nodes_of(DECLARATION) {
            let Some(specifiers) = declaration.child(SPECIFIERS) else { continue };
            let Some((kind, args)) = std_template(cx, specifiers, &["unique_ptr", "shared_ptr"]) else {
                continue;
            };
            // A second template argument of `std::unique_ptr` is a deleter.
            if kind == "unique_ptr" && args.children().count() != 1 {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(list) =
                    init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST)
                else {
                    continue;
                };
                // A second argument is a deleter.
                let Some(values) = arguments(list) else { continue };
                let [value] = values.as_slice() else { continue };
                if let Some((name, release, call)) = allocation(&scopes, *value) {
                    found.push((call, kind, name, release));
                }
            }
        }
        for call in crate::cxx::member_calls(cx, &[b"reset"]) {
            let Some(decl) = scopes.decl_of(call.object) else { continue };
            let Some(specifiers) = decl.specifiers.filter(|_| crate::cxx::by_value(&decl)) else { continue };
            let Some((kind, args)) = std_template(cx, specifiers, &["unique_ptr"]) else { continue };
            if args.children().count() != 1 {
                continue;
            }
            let Some(values) = call.arguments() else { continue };
            let [value] = values.as_slice() else { continue };
            if let Some((name, release, node)) = allocation(&scopes, *value) {
                found.push((node, kind, name, release));
            }
        }
        for (call, kind, name, release) in found {
            let name = String::from_utf8_lossy(name);
            cx.report(
                call,
                format!(
                    "`std::{kind}` releases what `{name}` returns with `delete`, but it needs `{release}`"
                ),
            )
            .note(format!("give the smart pointer a deleter that calls `{release}`"))
            .emit();
        }
    }
}
