//! Taint analysis for JavaScript and TypeScript: the models, what the analysis needs to
//! know about the code, the flow records of a file and how calls find their targets in
//! other files.
//!
//! Values are named as the imports of the file name them: `child_process.exec` for
//! `import { exec } from "child_process"` and `const { exec } = require("child_process")`,
//! `child_process` for the module itself, whose members are its functions. A value has a
//! type when it is an import or a global of the environment such as `console`, a member of
//! a module, a parameter annotated with a type the imports name, the receiver of a method
//! (its class, after a `:`), or the result of a call a model gives a type.
//!
//! Input is what a request holds: the request parameter of a function that takes a request
//! and a response, `(req, res)` in Express, Next.js API routes, Fastify and plain Node, the
//! context of a Koa middleware, a parameter annotated with a request type of the models,
//! such as Next.js' `NextRequest`, and a parameter with a decorator that fills it from the
//! request, such as Nest's `@Body()` or `@Query()`. The response parameter gets the type of
//! an Express response.
//!
//! Records are keyed by the path of the file without its extension and the path of the
//! function in it: `src/db|findUser`, `routes/user|<fn2>`. A relative import looks in the
//! file it names, or its `index`; an import through `@/` or `~/` looks under the
//! directories that contain the importing file and under `src`.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use tx0_ir::Span;
use tx0_project::{Builder, ProjectContext};
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, SyntaxTree};
use tx0_taint::{Lang, Models, Resolve, Target};
use tx0_ts::kind::{CLASS_DECL, DECORATOR, IMPORT_DECL, NAME, PARAM, TYPE_ANNOTATION, TYPE_REF};

use crate::lower::{Handler, handler, import_qual, lower_file, params};
use crate::scope::Scopes;

/// The models shipped for JavaScript and TypeScript.
pub(crate) fn models() -> &'static Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    MODELS.get_or_init(|| {
        Models::parse(&[include_str!("../models/node.txt"), include_str!("../models/frameworks.txt")])
            .unwrap_or_else(|(file, e)| panic!("JavaScript model file {file}: {e}"))
    })
}

/// Globals of the environment that are objects with methods of their own.
const GLOBAL_OBJECTS: &[&str] = &[
    "console",
    "process",
    "JSON",
    "Buffer",
    "Math",
    "Number",
    "String",
    "Object",
    "Array",
    "Date",
    "Promise",
    "Reflect",
    "document",
    "window",
    "globalThis",
    "URL",
    "path",
];

/// What a file says that its bodies share.
struct FileFacts {
    /// Local names of imports with what they stand for.
    imports: HashMap<String, String>,
    /// What the imports and `require`s of the file stand for.
    quals: HashSet<String>,
    /// The classes of the file, by path.
    classes: HashSet<String>,
    koa: bool,
}

impl FileFacts {
    fn new(cx: &Context<'_>, scopes: &Scopes<'_>) -> Self {
        let mut facts =
            Self { imports: HashMap::new(), quals: HashSet::new(), classes: HashSet::new(), koa: false };
        for var in scopes.variables() {
            for b in scopes.bindings(var) {
                if let Some(q) = import_qual(b.kind, b.node, b.name) {
                    facts.koa |= q == "koa"
                        || q.starts_with("koa.")
                        || q.contains("koa-router")
                        || q.starts_with("@koa/");
                    facts.imports.insert(String::from_utf8_lossy(b.name.text()).into_owned(), q.clone());
                    facts.quals.insert(q);
                }
            }
        }
        for decl in cx.nodes_of(IMPORT_DECL) {
            let text = decl.text();
            facts.koa |= text.windows(5).any(|w| w == b"'koa'" || w == b"\"koa\"")
                || text.windows(5).any(|w| w == b"@koa/");
        }
        for class in cx.nodes_of(CLASS_DECL) {
            let path = crate::symbol(class);
            if !path.is_empty() {
                facts.classes.insert(path);
            }
        }
        facts
    }
}

/// The type an annotation names, through the imports of the file: `express.Request` for
/// `Request` imported from `express`, `Request` for the global one.
fn annotation_type(facts: &FileFacts, annotation: SyntaxNode<'_>) -> Option<String> {
    let ty = annotation.children().find(|c| c.kind() == TYPE_REF)?;
    let words: Vec<String> = ty
        .child_tokens()
        .filter(|t| crate::syntax::is_name_token(*t))
        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
        .collect();
    let (first, rest) = words.split_first()?;
    let base = facts.imports.get(first).cloned().unwrap_or_else(|| first.clone());
    Some(if rest.is_empty() { base } else { format!("{base}.{}", rest.join(".")) })
}

/// One body: its parameters and the file.
struct JsLang<'f> {
    facts: &'f FileFacts,
    params: Vec<(Option<String>, bool)>,
}

impl<'f> JsLang<'f> {
    fn new(facts: &'f FileFacts, func: SyntaxNode<'_>, class: Option<&str>) -> Self {
        let models = models();
        let mut out = Vec::new();
        if let Some(class) = class {
            out.push((Some(format!(":{class}")), false));
        }
        let role = handler(func, facts.koa);
        for (i, p) in params(func).into_iter().enumerate() {
            let annotated = if p.kind() == PARAM {
                p.child(TYPE_ANNOTATION).and_then(|a| annotation_type(facts, a))
            } else {
                None
            };
            let decorated = p.kind() == PARAM
                && p.children().filter(|d| d.kind() == DECORATOR).any(|d| {
                    let name = d.descendants().find(|n| n.kind() == tx0_ts::kind::NAME_REF);
                    name.is_some_and(|n| models.is_input_annotation(&String::from_utf8_lossy(n.text())))
                });
            let typed = annotated.as_deref().is_some_and(|t| models.is_input_type(t));
            let (ty, input) = match role {
                Some(Handler::Express { req, .. }) if i == req => {
                    let ty = annotated.filter(|t| models.is_input_type(t));
                    (Some(ty.unwrap_or_else(|| "express.Request".to_owned())), true)
                }
                Some(Handler::Express { res, .. }) if i == res => {
                    let reply = p.child(NAME).is_some_and(|n| n.text() == b"reply");
                    let ty = if reply { "fastify.FastifyReply" } else { "express.Response" };
                    (Some(annotated.unwrap_or_else(|| ty.to_owned())), false)
                }
                Some(Handler::Koa) if i == 0 => (Some("koa.Context".to_owned()), true),
                _ => (annotated, typed || decorated),
            };
            out.push((ty, input));
        }
        Self { facts, params: out }
    }
}

/// Whether a type names a module or a member of one rather than a class: the last part of
/// its name starts with a lowercase letter.
fn module_like(ty: &str) -> bool {
    !ty.starts_with(':')
        && ty
            .rsplit(['.', '/'])
            .next()
            .is_some_and(|l| l.starts_with(|c: char| c.is_ascii_lowercase() || c == '_' || c == '$'))
}

impl Lang for JsLang<'_> {
    fn param(&self, index: usize) -> (Option<String>, bool) {
        self.params.get(index).cloned().unwrap_or((None, false))
    }

    fn field_type(&self, name: &str) -> Option<String> {
        if let Some(t) = models().returns(name, 0) {
            return Some(t.to_owned());
        }
        if self.facts.classes.contains(name) {
            return Some(format!(":{name}"));
        }
        (self.facts.quals.contains(name) || GLOBAL_OBJECTS.contains(&name)).then(|| name.to_owned())
    }

    /// A function of the environment is `global.eval`, the default export of a module that
    /// is called is `axios.default`.
    fn static_key(&self, symbol: &str) -> String {
        if symbol.starts_with(':') || symbol.contains('.') {
            symbol.to_owned()
        } else if self.facts.quals.contains(symbol) {
            format!("{symbol}.default")
        } else {
            format!("global.{symbol}")
        }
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
                project_module(symbol).then(|| format!("M|{symbol}"))
            }
            Target::Virtual { ty: Some(ty), selector } => match ty.strip_prefix(':') {
                Some(class) => Some(format!("L|{class}.{selector}")),
                None => project_module(ty).then(|| format!("M|{ty}.{selector}")),
            },
            Target::Virtual { ty: None, .. } => None,
        }
    }
}

/// Whether an import names a module of the project rather than a package.
fn project_module(qual: &str) -> bool {
    qual.starts_with("./") || qual.starts_with("../") || qual.starts_with("@/") || qual.starts_with("~/")
}

/// Extensions of the files of the pack, longest first.
const EXTENSIONS: &[&str] = &[".d.ts", ".tsx", ".jsx", ".mts", ".cts", ".mjs", ".cjs", ".ts", ".js"];

/// The module of a file as records name it: its path without the extension.
pub(crate) fn module_path(path: &str) -> &str {
    EXTENSIONS.iter().find_map(|e| path.strip_suffix(e)).unwrap_or(path)
}

/// Adds the flow records of a file's functions to its summary.
pub(crate) fn add_flows(cx: &Context<'_>, b: &mut Builder) {
    let tree: &SyntaxTree = cx.tree();
    let scopes = Scopes::of(cx);
    let facts = FileFacts::new(cx, &scopes);
    let bodies = lower_file(tree, &scopes, facts.koa);
    if bodies.is_empty() {
        return;
    }
    let module = module_path(cx.path());
    let models = models();
    let mut flows = Vec::with_capacity(bodies.len());
    for item in &bodies {
        let node = tree.node(item.node);
        let lang = JsLang::new(&facts, node, item.class.as_deref());
        let key = format!("{module}|{}", item.path);
        flows.push(tx0_taint::analyze(&item.body, key, models, &lang));
    }
    let symbol = |span: Span| cx.symbol(tree.token_at_offset(span.start).parent());
    tx0_taint::add_flows(b, flows, &symbol);
}

/// How calls find their targets, see the [module documentation](self).
pub(crate) struct JsResolve;

impl Resolve for JsResolve {
    fn candidates(&self, _: &mut ProjectContext<'_>, _: u32, from: &str, target: &str) -> Vec<String> {
        candidates_of(from, target)
    }
}

/// `a/b/../c` as `a/c`.
fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// The keys a target of the function `from` may mean.
fn candidates_of(from: &str, target: &str) -> Vec<String> {
    let module = from.split('|').next().unwrap_or("");
    if let Some(name) = target.strip_prefix("L|") {
        return vec![format!("{module}|{name}")];
    }
    let Some(qual) = target.strip_prefix("M|") else { return Vec::new() };
    let dir = module.rsplit_once('/').map_or("", |(d, _)| d);
    // Where the module part ends: at the end, or at a dot after its last slash.
    let slash = qual.rfind('/').unwrap_or(0);
    let mut splits: Vec<(&str, String)> = vec![(qual, "default".to_owned())];
    for (i, c) in qual.char_indices().skip(slash) {
        if c == '.' && i > slash + 1 {
            splits.push((&qual[..i], qual[i + 1..].to_owned()));
        }
    }
    let mut bases: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (spec, name) in splits {
        if name.is_empty() {
            continue;
        }
        bases.clear();
        if spec.starts_with("./") || spec.starts_with("../") {
            if let Some(p) = normalize(&format!("{dir}/{spec}")) {
                bases.push(p);
            }
        } else if let Some(rest) = spec.strip_prefix("@/").or_else(|| spec.strip_prefix("~/")) {
            let mut at = Some(dir);
            while let Some(d) = at {
                bases.push(if d.is_empty() { rest.to_owned() } else { format!("{d}/{rest}") });
                bases.push(if d.is_empty() { format!("src/{rest}") } else { format!("{d}/src/{rest}") });
                at = d.rsplit_once('/').map(|(p, _)| p).or(if d.is_empty() { None } else { Some("") });
            }
        }
        for base in &bases {
            let base = module_path(base);
            out.push(format!("{base}|{name}"));
            out.push(format!("{base}/index|{name}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::candidates_of;

    #[test]
    fn imports_find_files_relative_and_through_aliases() {
        assert_eq!(candidates_of("src/routes/user|<fn1>", "L|helper"), vec!["src/routes/user|helper"]);
        let rel = candidates_of("src/routes/user|<fn1>", "M|../db.find");
        assert!(rel.contains(&"src/db|find".to_owned()), "{rel:?}");
        assert!(rel.contains(&"src/db/index|find".to_owned()), "{rel:?}");
        let ext = candidates_of("src/routes/user|<fn1>", "M|../db.js.find");
        assert!(ext.contains(&"src/db|find".to_owned()), "{ext:?}");
        let default = candidates_of("src/routes/user|<fn1>", "M|./check");
        assert!(default.contains(&"src/routes/check|default".to_owned()), "{default:?}");
        let alias = candidates_of("src/app/api/route|POST", "M|@/lib/db.query");
        assert!(alias.contains(&"src/lib/db|query".to_owned()), "{alias:?}");
    }
}
