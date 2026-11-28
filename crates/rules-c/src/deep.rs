//! Records of C functions for the checks across calls of `tx0-deep`, and how C calls find
//! their targets.
//!
//! Every function of a file gets a record, even one with nothing to say, so that a call
//! of a function the file defines never resolves to a function of the same name in
//! another file. Records are keyed by `s|path|name` for `static` functions and `g|name`
//! for the others. A call by name means the file's own function of that name if it has
//! one, and otherwise every function of that name with external linkage in the project
//! (the file's own first, see [`DeepRule::same_file_first`](tx0_deep::DeepRule::same_file_first));
//! several of them, as in a tree that builds several programs, must all agree for a
//! check to rely on them.
//!
//! A record holds the facts of [`tx0_deep::values`] and those of the path analysis of
//! [`crate::paths`] run with [`Facts::hypothetical`](crate::paths::Paths::solve_hypothetical):
//! which parameters the function frees on every path that returns, whether it returns a
//! new allocation, and the uses, frees and returns that become findings if the functions
//! it calls free their arguments or return new allocations.

use tx0_c::kind::{
    ATTRIBUTE_SPEC, DECLARATION, FUNCTION_DEF, INIT_DECLARATOR, INITIALIZER_LIST, MACRO_SPECIFIER, NAME_REF,
    PARAM, SPECIFIERS, STATIC_KW,
};
use tx0_deep::record::{Fact, KEY_PREFIX, Need};
use tx0_deep::values::{self, ValueLang};
use tx0_deep::{Draft, EventKind, add_records};
use tx0_ir::{Body, BodyFlags, Callee, ParamKind, Span, ValueId};
use tx0_project::{Builder, Family, ProjectContext, Summary};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;
use tx0_taint::Resolve;

use crate::flow::Flow;
use crate::paths::{Across, Needed, Paths};
use crate::scope::Scopes;
use crate::syntax::{DECLARATORS, declarator_name};
use crate::types::{Base, Type, declared_type, definition_params};

/// The parts of a C function's definition that the value analysis needs.
struct CLang {
    int_params: Vec<bool>,
    int_return: bool,
}

fn is_integer(ty: Option<&Type<'_>>) -> bool {
    ty.is_some_and(|t| {
        t.derived.is_empty() && matches!(t.base, Base::Unsigned | Base::Signed | Base::Char | Base::Enum)
    })
}

impl CLang {
    fn of(scopes: &Scopes<'_>, def: SyntaxNode<'_>) -> Self {
        let specifiers = def.child(SPECIFIERS);
        let declarator = def.children().find(|c| DECLARATORS.contains(&c.kind()));
        let (Some(specifiers), Some(declarator)) = (specifiers, declarator) else {
            return Self { int_params: Vec::new(), int_return: false };
        };
        let int_return = declared_type(scopes, specifiers, declarator).is_some_and(|mut t| {
            if t.derived.first() == Some(&crate::types::Derived::Function) {
                t.derived.remove(0);
                is_integer(Some(&t))
            } else {
                false
            }
        });
        let int_params = definition_params(declarator)
            .map(|list| {
                list.children()
                    .filter(|p| p.kind() == PARAM)
                    .map(|p| {
                        let spec = p.child(SPECIFIERS);
                        let decl = p.children().find(|c| DECLARATORS.contains(&c.kind()));
                        match (spec, decl) {
                            (Some(s), Some(d)) => is_integer(declared_type(scopes, s, d).as_ref()),
                            _ => false,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self { int_params, int_return }
    }
}

impl ValueLang for CLang {
    fn int_param(&self, index: usize) -> bool {
        self.int_params.get(index).copied().unwrap_or(false)
    }

    fn int_return(&self) -> bool {
        self.int_return
    }

    fn indexes_sequence(&self, _: &Body, _: ValueId) -> bool {
        true
    }

    fn target(&self, body: &Body, callee: &Callee, _: usize) -> Option<String> {
        match callee {
            Callee::Static(sym) => Some(body.symbol(*sym).to_owned()),
            _ => None,
        }
    }
}

/// Whether a function definition is `static`.
fn is_static(def: SyntaxNode<'_>) -> bool {
    def.child(SPECIFIERS).is_some_and(|s| s.child_token(STATIC_KW).is_some())
}

/// The name a function definition declares.
fn def_name(def: SyntaxNode<'_>) -> Option<String> {
    let declarator = def.children().find(|c| DECLARATORS.contains(&c.kind()))?;
    Some(String::from_utf8_lossy(declarator_name(declarator)?.text()).into_owned())
}

/// The key of a function's record.
fn key(path: &str, name: &str, is_static: bool) -> String {
    if is_static { format!("s|{path}|{name}") } else { format!("g|{name}") }
}

fn need(draft: &Draft, n: Needed) -> Option<Need> {
    Some(match n {
        Needed::Released { site, arg } => Need::Released { site: draft.site(site)?, arg },
        Needed::Fresh { site } => Need::Fresh { site: draft.site(site)? },
    })
}

fn needs(draft: &Draft, ns: &[Needed]) -> Option<Vec<Need>> {
    ns.iter().map(|&n| need(draft, n)).collect()
}

/// The local variables of a function that may be released or kept in ways its body does
/// not show: those whose declarations carry an attribute or a macro among their specifiers
/// or after their declarator, and those named in an initializer list.
fn cleaned_up(def: SyntaxNode<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for decl in def.descendants().filter(|n| n.kind() == DECLARATION) {
        let in_specifiers = decl
            .child(SPECIFIERS)
            .is_some_and(|s| s.children().any(|c| c.kind() == MACRO_SPECIFIER || c.kind() == ATTRIBUTE_SPEC));
        for init in decl.children().filter(|c| c.kind() == INIT_DECLARATOR) {
            let after = init.children().any(|c| c.kind() == MACRO_SPECIFIER || c.kind() == ATTRIBUTE_SPEC);
            if !(in_specifiers || after) {
                continue;
            }
            if let Some(name) = init.first_child().and_then(declarator_name) {
                out.push(String::from_utf8_lossy(name.text()).into_owned());
            }
        }
    }
    // The lowering evaluates the items of an initializer list but does not store them, so
    // a pointer put into a compound literal or an array initializer would look lost.
    for list in def.descendants().filter(|n| n.kind() == INITIALIZER_LIST) {
        for name in list.descendants().filter(|n| n.kind() == NAME_REF) {
            if let Some(t) = name.first_token() {
                out.push(String::from_utf8_lossy(t.text()).into_owned());
            }
        }
    }
    out
}

/// The memory facts and events of a body, added to its draft.
fn memory(body: &Body, draft: &mut Draft, in_main: bool, cleaned: &[String]) {
    let Some(paths) = Paths::solve_hypothetical(body) else { return };
    let mut params: Vec<(ValueId, u16)> = Vec::new();
    if let Some(entry) = body.block_ids().next() {
        for (n, (p, &v)) in (0u16..).zip(body.params.iter().zip(body.params_of(entry))) {
            if p.kind != ParamKind::Positional {
                break;
            }
            params.push((v, n));
        }
    }
    let found = paths.hypothetical(body, &params);
    for (param, ns) in &found.releases {
        if let Some(ns) = needs(draft, ns) {
            draft.fact(Fact::Releases { param: *param, needs: ns });
        }
    }
    if let Some(ns) = found.fresh.as_deref().and_then(|ns| needs(draft, ns)) {
        draft.fact(Fact::Fresh { needs: ns });
    }
    for (kind, ns, span, name) in &found.events {
        // A variable with an attribute or a macro in its declaration, as systemd's
        // `_cleanup_free_` or glib's `g_autofree`, may be freed when it goes out of scope.
        if *kind == Across::Leak && cleaned.contains(name) {
            continue;
        }
        let kind = match kind {
            Across::UseAfterFree => EventKind::UseAfterFree,
            Across::DoubleFree => EventKind::DoubleFree,
            // The end of the program releases what `main` holds.
            Across::Leak if in_main => continue,
            Across::Leak => EventKind::Leak,
        };
        if let Some(ns) = needs(draft, ns) {
            draft.event(kind, ns, name, *span);
        }
    }
}

/// The summary of a C file for the second phase: the records of its functions.
pub(crate) fn summarize(cx: &Context<'_>) -> Summary {
    let path = cx.path();
    let mut b = Builder::new(Family::C, path, cx.text());
    let flow = Flow::of(cx);
    let tree = flow.tree(cx);
    let scopes = Scopes::new(tree);
    let mut drafts = Vec::new();
    for (node, body) in flow.all_lowered_bodies() {
        let def = tree.node(node);
        if def.kind() != FUNCTION_DEF || flow.file_span(cx, body.span).is_none() {
            continue;
        }
        let Some(name) = def_name(def) else { continue };
        let lang = CLang::of(&scopes, def);
        let mut draft = Draft::new(key(path, &name, is_static(def)), values::arity(body));
        draft.keep_empty();
        // A function the lowering did not understand says nothing, but still takes the
        // calls of its name, so that other functions of the name are not relied on alone.
        if !body.flags.contains(BodyFlags::OPAQUE) {
            values::analyze(body, &lang, &mut draft);
            memory(body, &mut draft, name == "main", &cleaned_up(def));
        }
        drafts.push(draft);
    }
    let place = |span: Span| flow.file_span(cx, span);
    add_records(&mut b, drafts, &place);
    b.finish()
}

/// How C calls find their targets, see the [module documentation](self).
pub(crate) struct CResolve;

impl Resolve for CResolve {
    fn candidates(&self, cx: &mut ProjectContext<'_>, from_file: u32, _: &str, target: &str) -> Vec<String> {
        let own = format!("s|{}|{target}", cx.path_of(from_file));
        if !cx.flows(&format!("{KEY_PREFIX}{own}")).is_empty() {
            return vec![own];
        }
        vec![format!("g|{target}")]
    }
}
