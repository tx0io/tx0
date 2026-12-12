//! Taint analysis for Go: the models, what the analysis needs to know about Go code, the
//! summary that carries the flow records of a file, and how calls find their targets in
//! other files.
//!
//! Types are named by import path and type name, with a major version element such as
//! `/v4` left out, so models hold across versions: `net/http.Request`,
//! `github.com/labstack/echo.Context`. Types declared in the package are bare names. A
//! value has a type when it is a parameter, a variable declared with one, a field of a
//! struct of the file, or the result of a call or field that a model gives a type.
//!
//! Records are keyed by the directory of the file and the function, `store|Repo.Find`. A
//! call of a function of the same package looks in the same directory; a call into an
//! imported package looks in the directories whose path is a suffix of the import path,
//! longest first, which finds the package without knowing the module path.

use std::collections::HashMap;
use std::sync::OnceLock;

use tx0_go::kind::{
    ARG_LIST, CALL_EXPR, EXPR_LIST, FIELD_DECL, FUNC_DECL, FUNC_LIT, IDENT, IMPORT_DECL, IMPORT_SPEC, NAME,
    PACKAGE_CLAUSE, PARAM_DECL, PARAM_LIST, POINTER_TYPE, RECEIVER, RESULT, SELECTOR_EXPR, STRING,
    STRUCT_TYPE, TYPE_DECL, TYPE_NAME, TYPE_SPEC, VAR_DECL, VAR_SPEC,
};
use tx0_ir::{BodyFlags, Span};
use tx0_project::summary::flag;
use tx0_project::{Builder, Family, ProjectContext, Summary};
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, SyntaxTree};
use tx0_taint::{Lang, Models, Resolve, Target};

use crate::lower::Lowering;

/// The models shipped for Go.
pub(crate) fn models() -> &'static Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    MODELS.get_or_init(|| {
        Models::parse(&[include_str!("../models/stdlib.txt"), include_str!("../models/web.txt")])
            .unwrap_or_else(|(file, e)| panic!("Go model file {file}: {e}"))
    })
}

/// An import path without major version elements: `github.com/jackc/pgx/v5/pgxpool`
/// becomes `github.com/jackc/pgx/pgxpool`.
fn normalize(path: &str) -> String {
    let parts: Vec<&str> = path
        .split('/')
        .enumerate()
        .filter(|(i, p)| {
            !(*i > 0 && p.len() > 1 && p.starts_with('v') && p[1..].bytes().all(|b| b.is_ascii_digit()))
        })
        .map(|(_, p)| p)
        .collect();
    parts.join("/")
}

/// The name an import is used by in the file.
fn import_name(spec: SyntaxNode<'_>, path: &str) -> Option<String> {
    if let Some(alias) = spec.child_token(IDENT) {
        return Some(String::from_utf8_lossy(alias.text()).into_owned());
    }
    let normalized = normalize(path);
    let last = normalized.rsplit('/').next()?;
    let last = last.split('.').next().unwrap_or(last);
    let last = last.strip_prefix("go-").unwrap_or(last);
    Some(last.replace('-', "_"))
}

/// What the file says about names and types, shared by its bodies.
struct FileFacts {
    package: String,
    /// The name an import is used by, to its normalized path.
    imports: HashMap<String, String>,
    /// Fields of the structs declared in the file: `(Type, field)` to type.
    fields: HashMap<(String, String), String>,
    /// Package variables declared with a type.
    globals: HashMap<String, String>,
    /// Functions declared in the file, to the type of their first result.
    results: HashMap<String, String>,
}

impl FileFacts {
    fn new(tree: &SyntaxTree) -> Self {
        let root = tree.root();
        let package = root
            .child(PACKAGE_CLAUSE)
            .and_then(|p| p.child_token(IDENT))
            .map(|t| String::from_utf8_lossy(t.text()).into_owned())
            .unwrap_or_default();
        let mut facts = Self {
            package,
            imports: HashMap::new(),
            fields: HashMap::new(),
            globals: HashMap::new(),
            results: HashMap::new(),
        };
        for spec in root.children().filter(|n| n.kind() == IMPORT_DECL).flat_map(SyntaxNode::children) {
            if spec.kind() != IMPORT_SPEC {
                continue;
            }
            let Some(text) = spec.child_token(STRING).map(|t| String::from_utf8_lossy(t.text()).into_owned())
            else {
                continue;
            };
            let path = text.trim_matches(|c| c == '"' || c == '`').to_owned();
            if let Some(name) = import_name(spec, &path) {
                facts.imports.insert(name, normalize(&path));
            }
        }
        for decl in root.children() {
            if decl.kind() == TYPE_DECL {
                for spec in decl.children().filter(|s| s.kind() == TYPE_SPEC) {
                    let Some(name) = spec.child_token(IDENT) else { continue };
                    let name = String::from_utf8_lossy(name.text()).into_owned();
                    let Some(st) = spec.children().find(|c| c.kind() == STRUCT_TYPE) else { continue };
                    for field in st.children().filter(|f| f.kind() == FIELD_DECL) {
                        let Some(ty) = field.children().last().and_then(|t| facts.type_of(t)) else {
                            continue;
                        };
                        for ident in field.child_tokens().filter(|t| t.kind() == IDENT) {
                            facts.fields.insert(
                                (name.clone(), String::from_utf8_lossy(ident.text()).into_owned()),
                                ty.clone(),
                            );
                        }
                    }
                }
            } else if decl.kind() == FUNC_DECL && decl.child(RECEIVER).is_none() {
                // `func GetDB() *gorm.DB`: callers in the file get a handle of that type.
                let Some(name) = decl.child_token(IDENT) else { continue };
                let Some(result) = decl.child(RESULT) else { continue };
                let first = match result.children().find(|c| is_type(*c)) {
                    Some(ty) => Some(ty),
                    None => {
                        result.children().find(|c| c.kind() == PARAM_DECL).and_then(|d| d.children().last())
                    }
                };
                if let Some(ty) = first.and_then(|t| facts.type_of(t)) {
                    facts.results.insert(String::from_utf8_lossy(name.text()).into_owned(), ty);
                }
            } else if decl.kind() == VAR_DECL {
                for spec in decl.descendants().filter(|s| s.kind() == VAR_SPEC) {
                    let declared = spec.children().find(|c| is_type(*c)).and_then(|t| facts.type_of(t));
                    let Some(ty) = declared.or_else(|| facts.type_of_value(spec)) else { continue };
                    for ident in spec.child_tokens().filter(|t| t.kind() == IDENT) {
                        facts.globals.insert(String::from_utf8_lossy(ident.text()).into_owned(), ty.clone());
                    }
                }
            }
        }
        facts
    }

    /// The type of the value of `var x = pkg.F(...)` that a model gives the result of `F`.
    fn type_of_value(&self, spec: SyntaxNode<'_>) -> Option<String> {
        let list = spec.children().find(|c| c.kind() == EXPR_LIST)?;
        let mut values = list.children();
        let (Some(call), None) = (values.next(), values.next()) else { return None };
        if call.kind() != CALL_EXPR {
            return None;
        }
        let callee = call.first_child().filter(|c| c.kind() == SELECTOR_EXPR)?;
        let pkg = callee.first_child().filter(|c| c.kind() == NAME)?;
        let name = callee.child_token(IDENT)?;
        let path = self.imports.get(&*String::from_utf8_lossy(pkg.text()))?;
        let key = format!("{path}.{}", String::from_utf8_lossy(name.text()));
        let arity = call.child(ARG_LIST).map_or(0, |a| a.children().count());
        models().returns(&key, arity).map(str::to_owned)
    }

    /// The type of a type node as models name it, through pointers.
    fn type_of(&self, node: SyntaxNode<'_>) -> Option<String> {
        let mut node = node;
        while node.kind() == POINTER_TYPE {
            node = node.first_child()?;
        }
        if node.kind() != TYPE_NAME {
            return None;
        }
        let idents: Vec<String> = node
            .child_tokens()
            .filter(|t| t.kind() == IDENT)
            .map(|t| String::from_utf8_lossy(t.text()).into_owned())
            .collect();
        match idents.as_slice() {
            [name] => Some(name.clone()),
            [pkg, name] => Some(format!("{}.{name}", self.imports.get(pkg)?)),
            _ => None,
        }
    }

    /// A type written as text, `pkg.Name` or `Name`, possibly behind `*` or `&`.
    fn type_written(&self, written: &str) -> Option<String> {
        let written = written.trim_start_matches(['*', '&']).trim();
        let written = written.split('[').next().unwrap_or(written);
        match written.split_once('.') {
            Some((pkg, name)) => Some(format!("{}.{name}", self.imports.get(pkg)?)),
            None if written.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                && !written.is_empty() =>
            {
                Some(written.to_owned())
            }
            None => None,
        }
    }
}

fn is_type(node: SyntaxNode<'_>) -> bool {
    node.kind() == TYPE_NAME || node.kind() == POINTER_TYPE
}

/// One body: its parameters' types, the types of its local variables, and the file.
struct GoLang<'f> {
    facts: &'f FileFacts,
    params: Vec<Option<String>>,
    locals: HashMap<String, String>,
    /// The function has the shape of an HTTP handler: it takes a `http.ResponseWriter`, is a
    /// `ServeHTTP` method, or reads its request as a server does (see
    /// [`reads_like_a_server`]). Only there does a `*http.Request` come from a client; a
    /// round tripper or a client helper builds its own.
    handler: bool,
}

impl<'f> GoLang<'f> {
    fn new(facts: &'f FileFacts, func: SyntaxNode<'_>) -> Self {
        let mut params = Vec::new();
        for part in func.children() {
            if part.kind() != RECEIVER && part.kind() != PARAM_LIST {
                continue;
            }
            for decl in part.children().filter(|n| n.kind() == PARAM_DECL) {
                let ty = decl.children().last().and_then(|t| facts.type_of(t));
                let names = decl.child_tokens().filter(|t| t.kind() == IDENT).count().max(1);
                params.extend(std::iter::repeat_n(ty, names));
            }
        }
        let mut locals = HashMap::new();
        for spec in func.descendants().filter(|n| n.kind() == VAR_SPEC) {
            let Some(ty) = spec.children().find(|c| is_type(*c)).and_then(|t| facts.type_of(t)) else {
                continue;
            };
            for ident in spec.child_tokens().filter(|t| t.kind() == IDENT) {
                locals.insert(String::from_utf8_lossy(ident.text()).into_owned(), ty.clone());
            }
        }
        let named = |n: &str| func.child_token(IDENT).is_some_and(|t| t.text() == n.as_bytes());
        let handler = named("ServeHTTP")
            || params.iter().any(|p| p.as_deref() == Some("net/http.ResponseWriter"))
            || (!named("RoundTrip") && reads_like_a_server(func.text()));
        Self { facts, params, locals, handler }
    }
}

/// Whether a function that takes an `*http.Request` but no `http.ResponseWriter`, as a
/// helper `func parse(r *http.Request)` of handlers, reads it as a server does: a form or
/// query value, a value of the path, an uploaded file or a cookie. A client that builds a
/// request, or a round tripper that sends one, reads none of these, and does not count
/// when it sends the request with `Do` or `RoundTrip`.
fn reads_like_a_server(text: &[u8]) -> bool {
    const READS: [&[u8]; 10] = [
        b".FormValue(",
        b".PostFormValue(",
        b".PathValue(",
        b".FormFile(",
        b".ParseForm()",
        b".ParseMultipartForm(",
        b".MultipartReader()",
        b".URL.Query()",
        b".Cookie(",
        b"mux.Vars(",
    ];
    const SENDS: [&[u8]; 2] = [b".Do(", b"RoundTrip("];
    let has = |w: &[u8]| text.windows(w.len()).any(|x| x == w);
    READS.iter().any(|w| has(w)) && !SENDS.iter().any(|w| has(w))
}

impl Lang for GoLang<'_> {
    fn param(&self, index: usize) -> (Option<String>, bool) {
        let ty = self.params.get(index).cloned().flatten();
        let input = ty
            .as_deref()
            .is_some_and(|t| models().is_input_type(t) && (self.handler || t != "net/http.Request"));
        (ty, input)
    }

    fn local_type(&self, name: &str) -> Option<String> {
        self.locals.get(name).cloned()
    }

    /// The `*http.Request` that a context type of the project holds, in a method that reads
    /// it as a server does: `func (c *reqCtx) Param(n string) string { return
    /// c.r.URL.Query().Get(n) }`.
    fn input_field(&self, ty: &str) -> bool {
        self.handler && ty == "net/http.Request"
    }

    /// A package variable's declared type. A name the lowering could not resolve that is
    /// the name of an import, as for an import path ending in a major version, is the
    /// package: its type is the import path, so that `pkg.F(...)` is named `path.F` like a
    /// call the lowering resolved.
    fn field_type(&self, name: &str) -> Option<String> {
        let name = name.strip_prefix(&format!("{}.", self.facts.package)).unwrap_or(name);
        self.facts.globals.get(name).or_else(|| self.facts.imports.get(name)).cloned()
    }

    fn member_type(&self, owner: &str, name: &str) -> Option<String> {
        self.facts.fields.get(&(owner.to_owned(), name.to_owned())).cloned()
    }

    fn type_named(&self, written: &str) -> Option<String> {
        self.facts.type_written(written)
    }

    fn returns(&self, symbol: &str) -> Option<String> {
        let name = symbol.strip_prefix(&format!("{}.", self.facts.package)).unwrap_or(symbol);
        self.facts.results.get(name).cloned()
    }

    fn static_key(&self, symbol: &str) -> String {
        match symbol.rsplit_once('.') {
            Some((path, name)) if path.contains('/') => format!("{}.{name}", normalize(path)),
            _ => symbol.to_owned(),
        }
    }

    fn formats(&self, key: &str) -> bool {
        key == "fmt.Sprintf"
    }

    fn target(&self, target: Target<'_>, _arity: usize) -> Option<String> {
        match target {
            Target::Static(symbol) => {
                let (path, name) = symbol.rsplit_once('.')?;
                if path == self.facts.package && !path.contains('/') {
                    Some(format!("L|{name}"))
                } else {
                    Some(format!("P|{}|{name}", normalize(path)))
                }
            }
            Target::Virtual { ty: Some(ty), selector } => match ty.rsplit_once('.') {
                Some((path, name)) => Some(format!("P|{path}|{name}.{selector}")),
                None => Some(format!("L|{ty}.{selector}")),
            },
            Target::Virtual { ty: None, .. } => None,
        }
    }
}

/// The directory of a file, as records name it.
fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// The project summary of a Go file: its package and the flow records of its functions.
pub(crate) fn summarize(cx: &Context<'_>) -> Summary {
    let tree = cx.tree();
    let facts = FileFacts::new(tree);
    let mut b = Builder::new(Family::Go, &facts.package, cx.text());
    if !tree.errors().is_empty() {
        b.set_flags(flag::INCOMPLETE);
    }
    crate::calls::record(tree, &mut b);
    let path = cx.path();
    if path.ends_with("_test.go") {
        b.set_flags(flag::TEST_FILE);
        return b.finish();
    }
    if !cx.wants_flows() {
        return b.finish();
    }
    let lowered = Lowering::all(cx);
    let dir = directory(path);
    let models = models();
    let mut flows = Vec::new();
    let mut drafts = Vec::new();
    for item in lowered.iter().flat_map(|f| f.iter()) {
        let node = tree.node(item.node);
        if node.kind() != FUNC_DECL && node.kind() != FUNC_LIT {
            continue;
        }
        let lang = GoLang::new(&facts, node);
        let key = format!("{dir}|{}", item.body.func.path);
        if node.kind() == FUNC_DECL && !item.body.flags.contains(BodyFlags::OPAQUE) {
            drafts.push(crate::deep::draft(node, &item.body, key.clone(), &lang));
        }
        flows.push(tx0_taint::analyze(&item.body, key, models, &lang));
    }
    let symbol = |span: Span| cx.symbol(tree.token_at_offset(span.start).parent());
    tx0_taint::add_flows(&mut b, flows, &symbol);
    let place = |span: Span| Some((span, symbol(span)));
    tx0_deep::add_records(&mut b, drafts, &place);
    b.finish()
}

/// How Go calls find their targets, see the [module documentation](self).
pub(crate) struct GoResolve;

impl Resolve for GoResolve {
    fn candidates(&self, _: &mut ProjectContext<'_>, _: u32, from: &str, target: &str) -> Vec<String> {
        let dir = from.split('|').next().unwrap_or("");
        if let Some(name) = target.strip_prefix("L|") {
            return vec![format!("{dir}|{name}")];
        }
        let Some(rest) = target.strip_prefix("P|") else { return Vec::new() };
        let Some((path, name)) = rest.split_once('|') else { return Vec::new() };
        let segments: Vec<&str> = path.split('/').collect();
        (0..segments.len()).map(|i| format!("{}|{name}", segments[i..].join("/"))).collect()
    }
}
