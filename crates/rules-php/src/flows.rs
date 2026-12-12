//! Taint analysis for PHP across functions and files: the models, what the analysis needs
//! to know about PHP code, the flow records of a file and how calls find their targets.
//!
//! Input is what the superglobals `$_GET`, `$_POST`, `$_REQUEST`, `$_COOKIE`, `$_FILES` and
//! `$_SERVER` hold, a parameter declared with a request type of the models, such as
//! Laravel's `Illuminate\Http\Request` or Symfony's `Request`, and what the request helpers
//! of the frameworks return. Types are named as the imports of the file qualify them, in
//! lowercase, as PHP compares names; the functions of the language and its extensions are
//! `php.name`.
//!
//! Records are keyed by the name of the function, `f|app\util\clean`, the class and name of
//! the method, `m|app\repo::find`, or the path of the file for its top level, so a call of
//! a function or of a method of `$this`, `self` or a named class finds its target in any
//! file. An unqualified call in a namespace may mean the function of the namespace or the
//! global one, and looks for both.

use std::sync::OnceLock;

use tx0_ir::Span;
use tx0_php::kind::{NAMED_TYPE, NULLABLE_TYPE, PARAM, PARAM_LIST, VARIABLE};
use tx0_project::{Builder, Family, ProjectContext, Summary};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;
use tx0_taint::{Kinds, Lang, Models, Resolve, Target};

use crate::lower::{Names, lower_file, names};

/// The models shipped for PHP.
pub(crate) fn models() -> &'static Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    MODELS.get_or_init(|| {
        Models::parse(&[include_str!("../models/php.txt"), include_str!("../models/frameworks.txt")])
            .unwrap_or_else(|(file, e)| panic!("PHP model file {file}: {e}"))
    })
}

/// One body: the types of its parameters.
struct PhpLang {
    params: Vec<(Option<String>, bool)>,
}

impl PhpLang {
    fn new(func: SyntaxNode<'_>, names: &Names, class: Option<&str>) -> Self {
        let models = models();
        let mut params = Vec::new();
        if let Some(class) = class {
            params.push((Some(class.to_owned()), false));
        }
        for p in func
            .child(PARAM_LIST)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter(|p| p.kind() == PARAM)
        {
            let ty = p
                .children()
                .find(|c| c.kind() == NAMED_TYPE || c.kind() == NULLABLE_TYPE)
                .and_then(|t| if t.kind() == NULLABLE_TYPE { t.first_child() } else { Some(t) })
                .map(|t| names.class(&String::from_utf8_lossy(t.text())));
            let input = ty.as_deref().is_some_and(|t| models.is_input_type(t));
            let _ = p.child(VARIABLE);
            params.push((ty, input));
        }
        Self { params }
    }
}

impl Lang for PhpLang {
    fn param(&self, index: usize) -> (Option<String>, bool) {
        self.params.get(index).cloned().unwrap_or((None, false))
    }

    /// `php.name` for a function the models may describe, `class.name` for a method of a
    /// named class, `class.new` for a constructor.
    fn static_key(&self, symbol: &str) -> String {
        if let Some((_, php)) = symbol.rsplit_once("|php.") {
            return format!("php.{php}");
        }
        if let Some(rest) = symbol.strip_prefix("m|") {
            return rest.replacen("::", ".", 1);
        }
        if let Some(class) = symbol.strip_prefix("n|") {
            return format!("{class}.new");
        }
        if let Some(name) = symbol.strip_prefix("f|") {
            return format!("php.{}", name.rsplit('\\').next().unwrap_or(name));
        }
        symbol.to_owned()
    }

    /// An object made with `new` has the class it names, so that a method such as `query`
    /// of a class that is no database client is not taken for one that runs SQL.
    fn returns(&self, symbol: &str) -> Option<String> {
        symbol.strip_prefix("n|").map(str::to_owned)
    }

    fn target(&self, target: Target<'_>, _arity: usize) -> Option<String> {
        match target {
            Target::Static(symbol) if symbol.starts_with("m|?::") || symbol.starts_with("n|") => None,
            Target::Static(symbol) => {
                if let Some(name) = symbol.strip_prefix("php.") {
                    return Some(format!("f|{name}"));
                }
                (symbol.starts_with("f|") || symbol.starts_with("m|")).then(|| symbol.to_owned())
            }
            Target::Virtual { .. } => None,
        }
    }

    fn concat_sink(&self, prefix: &[u8]) -> Option<(Kinds, &'static str)> {
        let lower = prefix.to_ascii_lowercase();
        let lower = lower.trim_ascii_start();
        lower.starts_with(b"location:").then_some((Kinds::REDIRECT, "header"))
    }
}

/// The project summary of a PHP file: the flow records of its functions, methods and top
/// level.
pub(crate) fn summarize(cx: &Context<'_>) -> Summary {
    let tree = cx.tree();
    let path = cx.path();
    let mut b = Builder::new(Family::Php, path, cx.text());
    if !tree.errors().is_empty() {
        b.set_flags(tx0_project::summary::flag::INCOMPLETE);
    }
    let lower = path.to_ascii_lowercase();
    if ["/tests/", "/test/", "/vendor/"].iter().any(|d| lower.contains(d) || lower.starts_with(&d[1..]))
        || lower.ends_with("test.php")
    {
        b.set_flags(tx0_project::summary::flag::TEST_FILE);
        return b.finish();
    }
    let names = names(tree);
    let bodies = lower_file(tree, path, &names);
    let models = models();
    let mut flows = Vec::with_capacity(bodies.len());
    for item in &bodies {
        let node = tree.node(item.node);
        let lang = PhpLang::new(node, &names, item.class.as_deref());
        flows.push(tx0_taint::analyze(&item.body, item.key.clone(), models, &lang));
    }
    let symbol = |span: Span| cx.symbol(tree.token_at_offset(span.start).parent());
    tx0_taint::add_flows(&mut b, flows, &symbol);
    b.finish()
}

/// How PHP calls find their targets, see the [module documentation](self).
pub(crate) struct PhpResolve;

impl Resolve for PhpResolve {
    fn candidates(&self, _: &mut ProjectContext<'_>, _: u32, _: &str, target: &str) -> Vec<String> {
        if let Some((namespaced, global)) = target.split_once("|php.") {
            return vec![namespaced.to_owned(), format!("f|{global}")];
        }
        vec![target.to_owned()]
    }
}
