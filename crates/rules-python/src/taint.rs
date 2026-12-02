//! Taint analysis for Python: the models, what the analysis needs to know about Python
//! code, the summary that carries the flow records of a file, and how calls find their
//! targets in other files.
//!
//! Values are named as the imports of the file name them: `flask.request`,
//! `subprocess.run`, `django.http.HttpResponse`. A module is its own type, so
//! `subprocess.run(...)` and `from subprocess import run` both call `subprocess.run`. A
//! value has a type when it is an import, a module variable assigned the result of a call
//! a model gives a type, a parameter annotated with a type, the receiver of a method (its
//! class, after a `:`), or the result of a call or attribute a model gives a type.
//!
//! Input is what Flask's `request` holds, a parameter annotated with a request type of the
//! models, the `request` parameter of a view in a file that imports Django or Django REST
//! framework, the parameters of a `FastAPI` route function other than dependencies and
//! values of closed types, and the parameters a Flask route takes from its path, unless a
//! converter makes them numbers.
//!
//! Records are keyed by the path of the file without `.py` and the path of the function
//! in it: `app/db|find_user`, `app/views|UserView.get`. A call of a function or method of
//! the same file looks in the file; an imported name looks in the files its module may
//! be: relative to the importing file for a relative import, else under each directory
//! that contains the importing file, which finds the package wherever the project keeps
//! its sources.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use tx0_ir::Span;
use tx0_project::summary::flag;
use tx0_project::{Builder, Family, ProjectContext, Summary};
use tx0_python::kind::{
    ARG_LIST, ASSIGN_STMT, ATTRIBUTE_EXPR, CALL_EXPR, CLASS_DEF, DECORATOR, DOUBLE_STAR_PARAM, EQ,
    FUNCTION_DEF, IDENT, IMPORT_ALIAS, IMPORT_FROM_STMT, IMPORT_STMT, NAME, PARAM, PARAMETERS, STAR_PARAM,
    STRING_LIT, SUBSCRIPT_EXPR, TUPLE_EXPR,
};
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, SyntaxTree};
use tx0_taint::{Lang, Models, Resolve, Target};

use crate::lower::{import_qual, lower_file};
use crate::scope::{BindingKind, Scopes, Target as Ref};

/// The models shipped for Python.
pub(crate) fn models() -> &'static Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    MODELS.get_or_init(|| {
        Models::parse(&[include_str!("../models/stdlib.txt"), include_str!("../models/frameworks.txt")])
            .unwrap_or_else(|(file, e)| panic!("Python model file {file}: {e}"))
    })
}

/// Types whose values cannot carry text of the attacker's choosing, as written in
/// annotations, by their last segment.
const CLOSED_TYPES: &[&str] = &[
    "int",
    "float",
    "bool",
    "complex",
    "Decimal",
    "UUID",
    "UUID4",
    "datetime",
    "date",
    "time",
    "timedelta",
    "PositiveInt",
    "NonNegativeInt",
    "conint",
    "Session",
    "AsyncSession",
    "BackgroundTasks",
    "Response",
    "HTTPConnection",
    "SecurityScopes",
    "HTTPAuthorizationCredentials",
    "OAuth2PasswordRequestForm",
];

/// Calls in a parameter default that make `FastAPI` fill the parameter from somewhere other
/// than the request.
const DEPENDENCIES: &[&str] = &["Depends", "Security"];

/// The decorator methods that register a route.
const ROUTE_METHODS: &[&str] =
    &["route", "get", "post", "put", "delete", "patch", "head", "options", "api_route", "websocket"];

/// What a file says that its bodies share.
struct FileFacts {
    /// Module variables assigned the result of a call a model gives a type.
    globals: HashMap<String, String>,
    /// The classes of the file, by path.
    classes: HashSet<String>,
    /// The qualified names the imports of the file bind.
    imports: HashSet<String>,
    django: bool,
    fastapi: bool,
    flask: bool,
}

impl FileFacts {
    fn new(tree: &SyntaxTree, scopes: &Scopes<'_>) -> Self {
        let mut facts = Self {
            globals: HashMap::new(),
            classes: HashSet::new(),
            imports: HashSet::new(),
            django: false,
            fastapi: false,
            flask: false,
        };
        let root = tree.root();
        for stmt in root.descendants() {
            match stmt.kind() {
                IMPORT_STMT | IMPORT_FROM_STMT => {
                    for alias in stmt.children().filter(|a| a.kind() == IMPORT_ALIAS) {
                        if let Some(q) = import_qual(alias) {
                            facts.imports.insert(q);
                        }
                    }
                    let text = stmt.text();
                    let has = |name: &[u8]| text.windows(name.len()).any(|w| w == name);
                    facts.django |= has(b"django") || has(b"rest_framework");
                    facts.fastapi |= has(b"fastapi");
                    facts.flask |= has(b"flask");
                }
                CLASS_DEF => {
                    if let Some(path) = class_path(stmt) {
                        facts.classes.insert(path);
                    }
                }
                _ => {}
            }
        }
        for stmt in root.children().filter(|s| s.kind() == ASSIGN_STMT) {
            let parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
            let ([target, value], Some(_)) = (parts.as_slice(), stmt.child_token(EQ)) else { continue };
            if target.kind() != NAME || value.kind() != CALL_EXPR {
                continue;
            }
            let Some(callee) = value.first_child().and_then(|c| qual_of(scopes, c)) else { continue };
            let arity = value.child(ARG_LIST).map_or(0, |a| a.children().count());
            if let Some(ty) = models().returns(&callee, arity) {
                facts.globals.insert(String::from_utf8_lossy(target.text()).into_owned(), ty.to_owned());
            }
        }
        facts
    }
}

fn class_path(class: SyntaxNode<'_>) -> Option<String> {
    let mut names: Vec<String> = std::iter::once(class)
        .chain(class.ancestors())
        .filter(|n| n.kind() == CLASS_DEF || n.kind() == FUNCTION_DEF)
        .filter_map(|n| n.child_token(IDENT))
        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
        .collect();
    names.reverse();
    (!names.is_empty()).then(|| names.join("."))
}

/// The qualified name an expression of names and attributes refers to: an import by what
/// it imports, a builtin by its name, other names as written.
fn qual_of(scopes: &Scopes<'_>, e: SyntaxNode<'_>) -> Option<String> {
    match e.kind() {
        NAME => {
            let text = String::from_utf8_lossy(e.text()).into_owned();
            match scopes.resolve(e) {
                Ref::Variable(var) => {
                    let import = scopes
                        .bindings(var)
                        .find(|b| b.kind == BindingKind::Import)
                        .and_then(|b| import_qual(b.node));
                    Some(import.unwrap_or(text))
                }
                Ref::Builtin(name) => Some(name.to_owned()),
                Ref::Unknown => Some(text),
            }
        }
        ATTRIBUTE_EXPR => {
            let base = qual_of(scopes, e.first_child()?)?;
            let name = e.child_token(IDENT)?;
            Some(format!("{base}.{}", String::from_utf8_lossy(name.text())))
        }
        _ => None,
    }
}

/// The type an annotation names, through `Optional[...]`, `Annotated[...]` and the like.
fn annotation_type(scopes: &Scopes<'_>, e: SyntaxNode<'_>) -> Option<String> {
    if e.kind() == SUBSCRIPT_EXPR {
        let base = e.first_child().and_then(|b| qual_of(scopes, b)).unwrap_or_default();
        let last = base.rsplit('.').next().unwrap_or(&base);
        if matches!(last, "Optional" | "Annotated" | "Union") {
            let inner = e.children().nth(1)?;
            let inner = if inner.kind() == TUPLE_EXPR { inner.first_child()? } else { inner };
            return annotation_type(scopes, inner);
        }
        return Some(base);
    }
    qual_of(scopes, e)
}

/// The parts of a parameter: its name, annotation and default.
fn param_parts(p: SyntaxNode<'_>) -> (Option<SyntaxNode<'_>>, Option<SyntaxNode<'_>>) {
    let mut annotation = None;
    let mut default = None;
    let mut after_eq = false;
    for element in p.elements() {
        if let Some(t) = element.into_token() {
            after_eq |= t.kind() == EQ;
            continue;
        }
        if let Some(n) = element.into_node() {
            if after_eq {
                default = Some(n);
            } else {
                annotation = Some(n);
            }
        }
    }
    (annotation, default)
}

/// How a route decorator registers the function: whether it is a route at all, and the
/// names in a Flask path that are not numbers.
struct Route {
    /// Names of path parameters as text, for Flask: `None` if the decorator is not Flask's.
    path_params: Option<Vec<String>>,
}

fn route(def: SyntaxNode<'_>) -> Option<Route> {
    for decorator in def.children().filter(|d| d.kind() == DECORATOR) {
        let Some(call) = decorator.first_child().filter(|c| c.kind() == CALL_EXPR) else { continue };
        let Some(callee) = call.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR) else { continue };
        let Some(method) = callee.child_token(IDENT) else { continue };
        let method = String::from_utf8_lossy(method.text());
        if !ROUTE_METHODS.contains(&method.as_ref()) {
            continue;
        }
        let path = call
            .child(ARG_LIST)
            .and_then(tx0_syntax::SyntaxNode::first_child)
            .filter(|p| p.kind() == STRING_LIT)
            .and_then(crate::syntax::string_value)
            .map(|v| String::from_utf8_lossy(&v.value).into_owned());
        let path_params = path.map(|path| {
            let mut out = Vec::new();
            for piece in path.split('<').skip(1) {
                let Some(inner) = piece.split('>').next() else { continue };
                let (converter, name) = inner.split_once(':').unwrap_or(("string", inner));
                if !matches!(converter, "int" | "float" | "uuid") {
                    out.push(name.to_owned());
                }
            }
            out
        });
        return Some(Route { path_params });
    }
    None
}

/// One body: its parameters, its class and the file.
struct PyLang<'f> {
    facts: &'f FileFacts,
    params: Vec<(Option<String>, bool)>,
}

impl<'f> PyLang<'f> {
    fn new(facts: &'f FileFacts, scopes: &Scopes<'_>, def: SyntaxNode<'_>, class: Option<&str>) -> Self {
        let models = models();
        let route = route(def);
        let mut params = Vec::new();
        let list: Vec<SyntaxNode<'_>> = def
            .child(PARAMETERS)
            .into_iter()
            .flat_map(SyntaxNode::children)
            .filter(|p| matches!(p.kind(), PARAM | STAR_PARAM | DOUBLE_STAR_PARAM))
            .collect();
        for (i, p) in list.iter().enumerate() {
            if i == 0 && class.is_some() {
                params.push((class.map(|c| format!(":{c}")), false));
                continue;
            }
            let name = p.child_token(IDENT).map(|t| String::from_utf8_lossy(t.text()).into_owned());
            let (annotation, default) = param_parts(*p);
            let ty = annotation.and_then(|a| annotation_type(scopes, a));
            let segment = ty.as_deref().map(|t| t.rsplit('.').next().unwrap_or(t));
            let closed = segment.is_some_and(|l| CLOSED_TYPES.contains(&l));
            let typed = ty.as_deref().is_some_and(|t| models.is_input_type(t));
            let first_after_receiver = i == usize::from(class.is_some());
            let django = facts.django
                && name.as_deref() == Some("request")
                && first_after_receiver
                && ty.as_deref().is_none_or(|t| !t.contains('.') || models.is_input_type(t));
            let dependency = default
                .filter(|d| d.kind() == CALL_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .and_then(|c| qual_of(scopes, c))
                .is_some_and(|q| DEPENDENCIES.contains(&q.rsplit('.').next().unwrap_or(&q)));
            let routed = match &route {
                Some(Route { path_params: Some(names) }) if facts.flask && !facts.fastapi => {
                    name.as_ref().is_some_and(|n| names.contains(n))
                }
                Some(_) if facts.fastapi => !dependency && p.kind() == PARAM,
                _ => false,
            };
            // A Pyramid view, `@view_config(...) def view(request)`, takes the request.
            let pyramid = name.as_deref() == Some("request")
                && facts.imports.iter().any(|q| q == "pyramid" || q.starts_with("pyramid."))
                && name.as_deref() == Some("request")
                && first_after_receiver
                && ty.is_none()
                && crate::defs::decorated_with(def, &["view_config"]);
            let input = typed || (!closed && (django || routed || pyramid));
            let ty = if django && ty.is_none() {
                Some("django.http.HttpRequest".to_owned())
            } else if pyramid {
                Some("pyramid.request.Request".to_owned())
            } else {
                ty
            };
            params.push((ty, input));
        }
        Self { facts, params }
    }
}

/// Whether a type names a module or package rather than a class: its last segment starts
/// with a lowercase letter.
fn module_like(ty: &str) -> bool {
    !ty.starts_with(':')
        && ty.rsplit('.').next().is_some_and(|l| l.starts_with(|c: char| c.is_ascii_lowercase()))
}

impl Lang for PyLang<'_> {
    fn param(&self, index: usize) -> (Option<String>, bool) {
        self.params.get(index).cloned().unwrap_or((None, false))
    }

    /// The type of a global: a module variable of the file assigned a typed value, the
    /// type a model gives an imported name, or the imported name itself.
    fn field_type(&self, name: &str) -> Option<String> {
        if let Some(t) = self.facts.globals.get(name) {
            return Some(t.clone());
        }
        if let Some(t) = models().returns(name, 0) {
            return Some(t.to_owned());
        }
        if self.facts.classes.contains(name) {
            return Some(format!(":{name}"));
        }
        (name.contains('.') || self.facts.imports.contains(name)).then(|| name.to_owned())
    }

    fn member_type(&self, owner: &str, name: &str) -> Option<String> {
        module_like(owner).then(|| format!("{owner}.{name}"))
    }

    fn target(&self, target: Target<'_>, _arity: usize) -> Option<String> {
        match target {
            Target::Static(symbol) => {
                if let Some(path) = symbol.strip_prefix(':') {
                    return (!self.facts.classes.contains(path)).then(|| format!("L|{path}"));
                }
                if symbol.starts_with("builtins.") || !symbol.contains('.') {
                    return None;
                }
                Some(format!("M|{symbol}"))
            }
            Target::Virtual { ty: Some(ty), selector } => match ty.strip_prefix(':') {
                Some(class) => Some(format!("L|{class}.{selector}")),
                None => Some(format!("M|{ty}.{selector}")),
            },
            Target::Virtual { ty: None, .. } => None,
        }
    }
}

/// The module of a file as records name it: its path without `.py`.
fn module_path(path: &str) -> &str {
    path.strip_suffix(".py").unwrap_or(path)
}

/// The project summary of a Python file: the flow records of its functions.
pub(crate) fn summarize(cx: &Context<'_>) -> Summary {
    let tree = cx.tree();
    let path = cx.path();
    let module = module_path(path);
    let mut b = Builder::new(Family::Python, module, cx.text());
    if !tree.errors().is_empty() {
        b.set_flags(flag::INCOMPLETE);
    }
    if cx.in_test_file() || crate::naming::is_stub(path) {
        b.set_flags(flag::TEST_FILE);
        return b.finish();
    }
    if !cx.wants_flows() {
        return b.finish();
    }
    let scopes = Scopes::of(cx);
    let (bodies, _) = lower_file(tree, &scopes);
    if bodies.is_empty() {
        return b.finish();
    }
    let facts = FileFacts::new(tree, &scopes);
    let models = models();
    let mut flows = Vec::with_capacity(bodies.len());
    for item in &bodies {
        let node = tree.node(item.node);
        let lang = PyLang::new(&facts, &scopes, node, item.class.as_deref());
        let key = format!("{module}|{}", item.path);
        flows.push(tx0_taint::analyze(&item.body, key, models, &lang));
    }
    let symbol = |span: Span| cx.symbol(tree.token_at_offset(span.start).parent());
    tx0_taint::add_flows(&mut b, flows, &symbol);
    b.finish()
}

/// How Python calls find their targets, see the [module documentation](self).
pub(crate) struct PyResolve;

impl Resolve for PyResolve {
    fn candidates(&self, _: &mut ProjectContext<'_>, _: u32, from: &str, target: &str) -> Vec<String> {
        candidates_of(from, target)
    }
}

/// The keys a target of the function `from` may mean.
fn candidates_of(from: &str, target: &str) -> Vec<String> {
    let module = from.split('|').next().unwrap_or("");
    if let Some(name) = target.strip_prefix("L|") {
        return vec![format!("{module}|{name}")];
    }
    let Some(dotted) = target.strip_prefix("M|") else { return Vec::new() };
    let dots = dotted.bytes().take_while(|&b| b == b'.').count();
    let segments: Vec<&str> = dotted[dots..].split('.').filter(|s| !s.is_empty()).collect();
    let dir = module.rsplit_once('/').map_or("", |(d, _)| d);
    let mut bases: Vec<&str> = Vec::new();
    if dots > 0 {
        let mut base = dir;
        for _ in 1..dots {
            base = base.rsplit_once('/').map_or("", |(d, _)| d);
        }
        bases.push(base);
    } else {
        let mut at = Some(dir);
        while let Some(d) = at {
            bases.push(d);
            at = match d.rsplit_once('/') {
                Some((parent, _)) => Some(parent),
                None if !d.is_empty() => Some(""),
                None => None,
            };
        }
    }
    let first = usize::from(dots == 0);
    let mut out = Vec::new();
    for split in (first..segments.len()).rev() {
        let modpath = segments[..split].join("/");
        let name = segments[split..].join(".");
        for base in &bases {
            let joined = match (base.is_empty(), modpath.is_empty()) {
                (true, _) => modpath.clone(),
                (false, true) => (*base).to_owned(),
                (false, false) => format!("{base}/{modpath}"),
            };
            if !modpath.is_empty() {
                out.push(format!("{joined}|{name}"));
            }
            let package =
                if joined.is_empty() { "__init__".to_owned() } else { format!("{joined}/__init__") };
            out.push(format!("{package}|{name}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::candidates_of;

    #[test]
    fn imports_find_modules_relative_and_under_parents() {
        assert_eq!(candidates_of("src/app/views|index", "L|helper"), vec!["src/app/views|helper"]);
        let rel = candidates_of("src/app/views|index", "M|.db.find");
        assert!(rel.contains(&"src/app/db|find".to_owned()), "{rel:?}");
        let abs = candidates_of("src/app/views|index", "M|app.db.find");
        assert!(abs.contains(&"src/app/db|find".to_owned()), "{abs:?}");
        assert!(abs.contains(&"app/db|find".to_owned()), "{abs:?}");
        let pkg = candidates_of("src/app/views|index", "M|..util.clean");
        assert!(pkg.contains(&"src/util|clean".to_owned()), "{pkg:?}");
        let init = candidates_of("app/views|index", "M|.find");
        assert!(init.contains(&"app/__init__|find".to_owned()), "{init:?}");
    }
}
