//! Taint analysis for C# across methods and files: the models, what the analysis needs to
//! know about C# code, the flow records of a file and how calls find their targets.
//!
//! Types are simple names as written, without namespaces or type arguments, with the BCL
//! names of the predefined types: `String`, `SqlCommand`, `HttpRequest`. A value has a
//! type when it is a parameter, a local or a field of the class declared with one, an
//! object made with `new`, or the result of a call that a model gives a type.
//!
//! Input is what the request of ASP.NET Core carries: the `Request` and `HttpContext` of a
//! controller or page, a parameter of a request type where the type is that of ASP.NET
//! Core (see [`FileFacts`]), and the parameters of the actions of
//! a controller and the handlers of a page, which the framework binds from the request,
//! unless their type cannot carry text, such as `int` or `Guid`, or they name a service,
//! as an interface or `[FromServices]` does. The parameters of a lambda that handles a
//! route of a minimal API, given to `MapGet`, `MapPost` and their kind, are bound the same
//! way.
//!
//! Records are keyed by the class, the method and its number of parameters,
//! `UserRepository#Find/1`, and also by each base type and interface the class names, so a
//! call through an interface reaches the implementations in the project. A call without a
//! receiver looks in the class and its bases; a call on a receiver of a known type looks in
//! that type.

use std::sync::OnceLock;

use tx0_csharp::kind::{
    CLASS_DECL, DELEGATE_DECL, ENUM_DECL, FILE_SCOPED_NAMESPACE_DECL, INTERFACE_DECL, MODIFIERS, NAME,
    NAMESPACE_DECL, PARAM, PARAM_LIST, PUBLIC_KW, QUALIFIED_NAME, RECORD_DECL, STRUCT_DECL, USING_DIRECTIVE,
};
use tx0_ir::Span;
use tx0_project::{Builder, Family, ProjectContext, Summary};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;
use tx0_taint::{Lang, Models, Resolve, Target};

use crate::flow_lower::{ClassInfo, Lowered, is_closed, lower_file, simple_type, simple_written};
use crate::syntax::attributes;
use crate::types::type_child;

/// The models shipped for C#.
pub(crate) fn models() -> &'static Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    MODELS.get_or_init(|| {
        Models::parse(&[include_str!("../models/dotnet.txt"), include_str!("../models/frameworks.txt")])
            .unwrap_or_else(|(file, e)| panic!("C# model file {file}: {e}"))
    })
}

/// Attributes that bind a parameter to the request.
const BINDING: [&str; 6] = ["FromQuery", "FromBody", "FromForm", "FromRoute", "FromHeader", "Bind"];

/// Interfaces that model binding fills from the request.
pub(crate) const BOUND_INTERFACES: [&str; 7] = [
    "IFormFile",
    "IFormCollection",
    "IFormFileCollection",
    "IEnumerable",
    "IList",
    "ICollection",
    "IReadOnlyList",
];

/// Whether a type name reads as an interface: `IUserService`.
pub(crate) fn is_interface_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next() == Some('I') && chars.next().is_some_and(|c| c.is_ascii_uppercase())
}

/// What a file shows about the request types it names. Names such as `HttpRequest` and
/// `HttpContext` are common, and other libraries have their own, as the HTTP client of a
/// project often does. A parameter of such a type is not input where the file shows the
/// type is another one: the file declares a type of that name, or it imports or declares a
/// namespace of its own about HTTP (a segment with `Http`, outside `Microsoft` and
/// `System`), such as `NzbDrone.Common.Http`, unless it also imports a `Microsoft.AspNetCore`
/// namespace or the method belongs to a controller, a page or middleware. A type written
/// with the namespace `Microsoft.AspNetCore` is always the one of ASP.NET Core. What a
/// controller passes to such a parameter is still input, through the second phase.
struct FileFacts {
    aspnet: bool,
    own_http: bool,
    declared: std::collections::HashSet<String>,
}

impl FileFacts {
    fn of(cx: &Context<'_>) -> Self {
        const TYPES: [tx0_syntax::SyntaxKind; 6] =
            [CLASS_DECL, STRUCT_DECL, RECORD_DECL, INTERFACE_DECL, ENUM_DECL, DELEGATE_DECL];
        let lossy = |n: SyntaxNode<'_>| String::from_utf8_lossy(n.text()).into_owned();
        let mut declared = std::collections::HashSet::new();
        let mut own_http = false;
        for d in cx.tree().root().descendants() {
            let k = d.kind();
            if TYPES.contains(&k) {
                declared.extend(d.child(NAME).map(lossy));
            } else if k == NAMESPACE_DECL || k == FILE_SCOPED_NAMESPACE_DECL {
                own_http |= d.child(QUALIFIED_NAME).is_some_and(|n| own_http_namespace(&lossy(n)));
            } else if k == USING_DIRECTIVE {
                own_http |= d.children().filter(|c| c.kind() != NAME).any(|c| own_http_namespace(&lossy(c)));
            }
        }
        Self { aspnet: crate::syntax::uses_namespace(cx, "Microsoft.AspNetCore"), own_http, declared }
    }

    /// Whether a parameter of an input type `ty`, written as `written`, has the type of
    /// ASP.NET Core, in a method of `class`.
    fn aspnet_type(&self, ty: &str, written: &[u8], class: Option<&ClassInfo>) -> bool {
        let written = written.trim_ascii_start();
        let written = written.strip_prefix(b"global::").unwrap_or(written);
        if written.starts_with(b"Microsoft.AspNetCore.") {
            return true;
        }
        !self.declared.contains(ty)
            && (!self.own_http || self.aspnet || class.is_some_and(|c| c.web || c.middleware))
    }
}

/// Whether a namespace is one of a project or library about HTTP, not of the platform:
/// `NzbDrone.Common.Http`, not `System.Net.Http` or `Microsoft.AspNetCore.Http`.
fn own_http_namespace(name: &str) -> bool {
    let name = name.trim().strip_prefix("global::").unwrap_or(name.trim());
    let platform = ["Microsoft", "System"]
        .iter()
        .any(|p| name.strip_prefix(p).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')));
    !platform && name.split('.').any(|segment| segment.contains("Http"))
}

/// One body: the types of its parameters and locals and the class around it.
struct CsLang<'l> {
    params: Vec<(Option<String>, bool)>,
    class: Option<&'l ClassInfo>,
    locals: &'l std::collections::HashMap<String, String>,
}

impl<'l> CsLang<'l> {
    fn new(
        node: SyntaxNode<'_>,
        class: Option<&'l ClassInfo>,
        receiver: bool,
        locals: &'l std::collections::HashMap<String, String>,
        file: &FileFacts,
    ) -> Self {
        let models = models();
        let mut params = Vec::new();
        if receiver {
            params.push((class.map(|c| c.name.clone()), false));
        }
        let action = receiver
            && class.is_some_and(|c| c.web)
            && node.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == PUBLIC_KW))
            && !attributes(node).iter().any(|a| a == "NonAction");
        for p in node
            .child(PARAM_LIST)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter(|c| c.kind() == PARAM)
        {
            let written = type_child(p);
            let ty = written.and_then(simple_type);
            let attrs = attributes(p);
            let bound = attrs.iter().any(|a| BINDING.contains(&a.as_str()));
            let service = attrs.iter().any(|a| a == "FromServices" || a == "FromKeyedServices");
            let closed = ty.as_deref().is_some_and(is_closed);
            let typed = ty.as_deref().is_some_and(|t| {
                models.is_input_type(t) && file.aspnet_type(t, written.map_or(&[][..], |w| w.text()), class)
            });
            let interface = ty.as_deref().is_some_and(|t| {
                is_interface_name(t) && !BOUND_INTERFACES.contains(&t) && !models.is_input_type(t)
            });
            let input = !closed && !service && (typed || bound || action && !interface);
            params.push((ty, input));
        }
        Self { params, class, locals }
    }

    fn class_name(&self) -> &str {
        self.class.map_or("", |c| c.name.as_str())
    }
}

impl Lang for CsLang<'_> {
    fn param(&self, index: usize) -> (Option<String>, bool) {
        self.params.get(index).cloned().unwrap_or((None, false))
    }

    fn local_type(&self, name: &str) -> Option<String> {
        self.locals.get(name).cloned()
    }

    fn field_type(&self, name: &str) -> Option<String> {
        if let Some(c) = self.class
            && let Some(ty) = c.fields.get(name)
        {
            return ty.clone();
        }
        // What a controller or page inherits.
        match name {
            "Request" => Some("HttpRequest".to_owned()),
            "HttpContext" => Some("HttpContext".to_owned()),
            "Response" => Some("HttpResponse".to_owned()),
            "Url" => Some("IUrlHelper".to_owned()),
            _ => None,
        }
    }

    fn type_named(&self, written: &str) -> Option<String> {
        simple_written(written)
    }

    /// A declared type that does not read as text or as something that holds a query: not
    /// `String`, `StringBuilder`, `FormattableString`, `CommandDefinition`, `object`, a type
    /// parameter, or a type whose name says SQL, query, command, statement or text.
    fn not_text(&self, ty: &str) -> bool {
        const TEXT: [&str; 9] =
            ["str", "sql", "query", "command", "statement", "text", "object", "dynamic", "var"];
        let lower = ty.to_ascii_lowercase();
        let mut chars = ty.chars();
        let parameter = chars.next() == Some('T') && chars.next().is_none_or(|c| c.is_ascii_uppercase());
        !parameter && !TEXT.iter().any(|w| lower.contains(w))
    }

    /// `Controller.Redirect` for a call without a receiver in a controller or page,
    /// `Class.Method` elsewhere; `Owner.Method` for a call on a type, with the BCL names of
    /// predefined types; globals as they are named.
    fn static_key(&self, symbol: &str) -> String {
        if let Some(name) = symbol.strip_prefix("base.") {
            let base = self.class.and_then(|c| c.bases.first()).map_or("?", String::as_str);
            return format!("{base}.{name}");
        }
        if let Some(name) = symbol.strip_prefix("this.") {
            return if self.class.is_some_and(|c| c.web) && name != "<init>" {
                format!("Controller.{name}")
            } else {
                format!("{}.{name}", self.class_name())
            };
        }
        match symbol.rsplit_once('.') {
            Some((owner, name)) => {
                let owner = owner.split('<').next().unwrap_or(owner);
                let owner = owner.rsplit(['.', ':']).next().unwrap_or(owner);
                format!("{}.{name}", crate::flow_lower::bcl_name(owner))
            }
            None => symbol.to_owned(),
        }
    }

    fn target(&self, target: Target<'_>, arity: usize) -> Option<String> {
        match target {
            Target::Static(symbol) => {
                if let Some(name) = symbol.strip_prefix("base.") {
                    let bases = self.class.map(|c| c.bases.join(","))?;
                    return Some(format!("S|{bases}|{name}/{arity}"));
                }
                if let Some(name) = symbol.strip_prefix("this.") {
                    let c = self.class?;
                    let mut owners = vec![c.name.clone()];
                    owners.extend(c.bases.iter().cloned());
                    return Some(format!("S|{}|{name}/{arity}", owners.join(",")));
                }
                let (owner, name) = symbol.rsplit_once('.')?;
                let ty = simple_written(owner)?;
                Some(format!("Q|{ty}|{name}/{arity}"))
            }
            Target::Virtual { ty: Some(ty), selector } => Some(format!("Q|{ty}|{selector}/{arity}")),
            Target::Virtual { ty: None, .. } => None,
        }
    }
}

/// Whether a path is a test, a migration or generated code, whose flows are not checked.
fn skipped(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("/test/")
        || lower.contains("/tests/")
        || lower.contains(".tests/")
        || lower.contains(".test/")
        || lower.contains("/migrations/")
        || lower.starts_with("test/")
        || lower.starts_with("tests/")
        || lower.ends_with("tests.cs")
        || lower.ends_with("test.cs")
        || lower.ends_with(".designer.cs")
        || lower.ends_with(".g.cs")
}

/// The project summary of a C# file: the flow records of its methods and top level.
pub(crate) fn summarize(cx: &Context<'_>) -> Summary {
    let tree = cx.tree();
    let path = cx.path();
    let mut b = Builder::new(Family::CSharp, path, cx.text());
    if !tree.errors().is_empty() {
        b.set_flags(tx0_project::summary::flag::INCOMPLETE);
    }
    if skipped(path) {
        b.set_flags(tx0_project::summary::flag::TEST_FILE);
        return b.finish();
    }
    let Lowered { bodies, classes } = lower_file(tree, path);
    let models = models();
    let file = FileFacts::of(cx);
    let mut flows = Vec::with_capacity(bodies.len());
    for item in &bodies {
        let node = tree.node(item.node);
        let class = item.class.map(|i| &classes[i]);
        let receiver = item.body.kind == tx0_ir::BodyKind::Method;
        let lang = CsLang::new(node, class, receiver, &item.locals, &file);
        let (flow, spans) = tx0_taint::analyze(&item.body, item.key.clone(), models, &lang);
        flows.push((flow, spans, item.aliases.clone()));
    }
    let symbol = |span: Span| cx.symbol(tree.token_at_offset(span.start).parent());
    tx0_taint::add_flows_aliased(&mut b, flows, &symbol);
    b.finish()
}

/// How C# calls find their targets, see the [module documentation](self).
pub(crate) struct CsResolve;

impl Resolve for CsResolve {
    fn candidates(&self, _: &mut ProjectContext<'_>, _: u32, _: &str, target: &str) -> Vec<String> {
        let (owners, member) = if let Some(rest) = target.strip_prefix("S|") {
            match rest.split_once('|') {
                Some((owners, member)) => (owners.split(',').collect::<Vec<_>>(), member),
                None => return Vec::new(),
            }
        } else if let Some(rest) = target.strip_prefix("Q|") {
            match rest.split_once('|') {
                Some((owner, member)) => (vec![owner], member),
                None => return Vec::new(),
            }
        } else {
            return Vec::new();
        };
        let mut out: Vec<String> = Vec::new();
        for owner in owners.into_iter().filter(|o| !o.is_empty()) {
            let key = format!("{owner}#{member}");
            if !out.contains(&key) {
                out.push(key);
            }
        }
        out
    }
}
