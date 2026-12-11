use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// A web handler that takes a file name from the request path or query and joins it to
    /// a directory serves or writes whatever file the client names: `../../etc/passwd`, or an
    /// absolute path, which `join` takes in place of the directory (CWE-22). The name should
    /// be checked to have only normal components, or the joined path canonicalized and
    /// compared with the directory, before it is used.
    ///
    /// Reported in functions that take an `axum` or `actix-web` extractor (`Path`, `Query`
    /// or `Form`), where a value bound from it reaches `join`, `Path::new`, `PathBuf::from`,
    /// `File::open` or a `fs` function, and the function does not check the path in any of
    /// the usual ways (`canonicalize`, `components`, `starts_with`, `..` and the like).
    RequestPathTraversal, "request-path-in-file-access", Strict, Warning, ["security", "cwe-22"],
    "a file path is built from a request parameter without checking that it stays in its directory"
}

/// Text that shows the function checks or cleans a path.
const CHECKS: [&str; 14] = [
    "canonicalize",
    "components",
    "\"..\"",
    "'.'",
    "\"/\"",
    "'/'",
    "starts_with",
    "file_name",
    "is_absolute",
    "sanitize",
    "normalize",
    "clean",
    "is_safe",
    "valid",
];

const EXTRACTORS: [&str; 3] = ["Path", "Query", "Form"];

impl RequestPathTraversal {
    fn run(cx: &mut Context<'_>) {
        let web = cx.text_has("axum") || cx.text_has("actix_web") || cx.text_has("web::Path");
        if !web {
            return;
        }
        let scopes = Scopes::of(cx);
        for function in cx.nodes_of(FN) {
            let Some(params) = function.child(PARAM_LIST) else { continue };
            let Some(body) = function.child(BLOCK) else { continue };
            let names: Vec<SyntaxNode<'_>> = params
                .children()
                .filter(|p| p.kind() == PARAM)
                .flat_map(|p| extracted_names(cx, p))
                .collect();
            if names.is_empty() || in_test(cx, function) {
                continue;
            }
            let body_text = cx.text_of(body);
            if CHECKS.iter().any(|c| body_text.contains(c)) {
                continue;
            }
            for name in names {
                let Some(binding) = scopes.declared(name) else { continue };
                let parameter = String::from_utf8_lossy(name.text()).into_owned();
                let sink = scopes
                    .uses(binding)
                    .iter()
                    .map(|&id| cx.tree().node(id))
                    .chain(captured_in_format(body, &parameter))
                    .find_map(sink_of);
                let Some((use_site, sink)) = sink else { continue };
                cx.report(use_site, format!("`{parameter}` comes from the request and is used as a path by `{sink}`"))
                    .note("reject names with components other than normal ones, or canonicalize the path and check that it stays in the directory")
                    .emit();
            }
        }
    }
}

/// The `NAME` nodes a parameter binds from a request extractor: the names in `Path(name)`,
/// `Query(params)` or `Form(f)`, and a parameter whose type is such an extractor.
fn extracted_names<'a>(cx: &Context<'a>, param: SyntaxNode<'a>) -> Vec<SyntaxNode<'a>> {
    let Some(pattern) = param.first_child() else { return Vec::new() };
    let ty = param.children().find(|c| is_type(c.kind()));
    let typed = ty.is_some_and(|t| {
        let path = path_text(t);
        EXTRACTORS
            .iter()
            .any(|e| path == *e || ends_with(&path, &["web", e]) || ends_with(&path, &["extract", e]))
            && cx.text_of(t).contains('<')
    });
    let destructured = pattern.kind() == TUPLE_STRUCT_PAT && {
        let path = path_text(pattern);
        EXTRACTORS
            .iter()
            .any(|e| path == *e || ends_with(&path, &["web", e]) || ends_with(&path, &["extract", e]))
    };
    if !typed && !destructured || !ty.is_some_and(|t| may_hold_text(cx.text_of(t))) {
        return Vec::new();
    }
    pattern.descendants().filter(|p| p.kind() == IDENT_PAT).filter_map(|p| p.child(NAME)).collect()
}

/// The `format!` calls in `body` that name `name` in their template, as `"{name}"` or
/// `"{name:?}"`: the value is used there with no expression that refers to it.
fn captured_in_format<'a>(body: SyntaxNode<'a>, name: &str) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
    let plain = format!("{{{name}}}");
    let spec = format!("{{{name}:");
    body.descendants().filter(move |m| {
        m.kind() == MACRO_CALL
            && macro_name(*m) == Some("format")
            && macro_args(*m)
                .and_then(|args| args.first().and_then(|t| string_literal(*t)))
                .is_some_and(|t| t.contains(&plain) || t.contains(&spec))
    })
}

/// Where a use of the value reaches a path sink, and which: the use as an argument, or
/// below a borrow, a field, `as_str`, `into_inner`, `.0` or `format!`.
fn sink_of(used: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &'static str)> {
    let mut current = used;
    loop {
        let parent = current.parent()?;
        match parent.kind() {
            REF_EXPR | PAREN_EXPR | FIELD_EXPR | PREFIX_EXPR => current = parent,
            METHOD_CALL_EXPR => {
                let m = MethodCall::of(parent)?;
                if m.receiver == current {
                    let name = text(m.name);
                    let passes = matches!(
                        name,
                        "as_str"
                            | "as_ref"
                            | "into_inner"
                            | "to_string"
                            | "to_owned"
                            | "clone"
                            | "as_path"
                            | "deref"
                    );
                    if !passes {
                        return None;
                    }
                    current = parent;
                } else {
                    return m.named("join").then_some((used, "join"));
                }
            }
            MACRO_ARGS => {
                let call = parent.parent()?;
                if macro_name(call) != Some("format") {
                    return None;
                }
                current = call;
            }
            ARG_LIST => {
                let call = parent.parent()?;
                if let Some(m) = MethodCall::of(call) {
                    return m.named("join").then_some((used, "join"));
                }
                let c = Call::of(call)?;
                let sinks: [(&[&str], &'static str); 9] = [
                    (&["Path", "new"], "Path::new"),
                    (&["PathBuf", "from"], "PathBuf::from"),
                    (&["File", "open"], "File::open"),
                    (&["File", "create"], "File::create"),
                    (&["fs", "read"], "fs::read"),
                    (&["fs", "read_to_string"], "fs::read_to_string"),
                    (&["fs", "write"], "fs::write"),
                    (&["fs", "remove_file"], "fs::remove_file"),
                    (&["NamedFile", "open"], "NamedFile::open"),
                ];
                return sinks.iter().find(|(path, _)| c.path_ends_with(path)).map(|(_, name)| (used, *name));
            }
            _ => return None,
        }
    }
}

/// Whether the extractor's type argument may hold text: it names `String`, `str`, `PathBuf`
/// or a struct of the program, rather than only numbers, flags or identifiers such as `Uuid`,
/// which cannot hold `..` or `/`.
fn may_hold_text(ty: &str) -> bool {
    let Some(inner) = ty.split_once('<').map(|(_, rest)| rest) else { return false };
    let words = inner.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| !w.is_empty());
    let mut text = false;
    for word in words {
        match word {
            "String" | "str" | "PathBuf" | "OsString" | "Cow" | "Box" | "Arc" => text = true,
            "Uuid" | "Ulid" | "Option" | "Vec" | "NonZeroU64" | "NonZeroU32" => {}
            _ if word.starts_with(|c: char| c.is_ascii_uppercase()) => text = true,
            _ => {}
        }
    }
    text
}
