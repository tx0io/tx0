//! What a class declares in its own body: methods, properties and constants, and what
//! else could give it members, such as a parent class, traits or magic methods.
//!
//! Rules that ask whether a member exists can only answer for a class whose members are
//! all in this file: one without a parent class, without traits and without the magic
//! methods that make up members at run time. [`Class::closed`] says whether a class is one.

use tx0_php::kind::*;
use tx0_syntax::{NodeId, SyntaxNode};

use crate::syntax::{has_modifier, variable_name};

/// A method of a class.
#[derive(Debug)]
pub(crate) struct Method {
    pub(crate) node: NodeId,
    /// The name in lowercase, as PHP compares method names.
    pub(crate) name: String,
    pub(crate) is_static: bool,
}

/// A property of a class, declared in the body or promoted in the constructor.
#[derive(Debug)]
pub(crate) struct Property {
    /// The name without the dollar sign, as written.
    pub(crate) name: String,
    pub(crate) is_static: bool,
}

/// A class, interface, trait, enum or anonymous class and its members.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools, reason = "each flag is one fact about the declaration")]
pub(crate) struct Class {
    pub(crate) node: NodeId,
    pub(crate) kind: tx0_syntax::SyntaxKind,
    pub(crate) name: Option<String>,
    pub(crate) extends: bool,
    pub(crate) implements: Vec<String>,
    pub(crate) uses_traits: bool,
    pub(crate) is_abstract: bool,
    /// Whether another class in the file extends this one.
    pub(crate) extended_here: bool,
    pub(crate) methods: Vec<Method>,
    pub(crate) properties: Vec<Property>,
    /// The constants and enum cases, as written.
    pub(crate) constants: Vec<String>,
}

impl Class {
    pub(crate) fn method(&self, lower: &str) -> Option<&Method> {
        self.methods.iter().find(|m| m.name == lower)
    }

    pub(crate) fn property(&self, name: &str) -> Option<&Property> {
        self.properties.iter().find(|p| p.name == name)
    }

    /// Whether every member of the class is declared in its body: it has no parent class,
    /// uses no traits, is not a trait itself, is not abstract (its subclasses may declare
    /// what it uses), and has none of the magic methods that answer for members that do
    /// not exist.
    pub(crate) fn closed(&self) -> bool {
        !self.extends
            && !self.is_abstract
            && !self.uses_traits
            && !self.extended_here
            && self.kind != TRAIT_DECL
            && !["__call", "__callstatic", "__get", "__set"].iter().any(|m| self.method(m).is_some())
    }
}

/// The classes of a file, in text order.
#[derive(Debug, Default)]
pub(crate) struct Classes {
    pub(crate) all: Vec<Class>,
}

impl Classes {
    pub(crate) fn of<'a>(nodes: impl Iterator<Item = SyntaxNode<'a>>) -> Self {
        let nodes: Vec<SyntaxNode<'a>> = nodes.collect();
        let parents: Vec<String> = nodes
            .iter()
            .filter(|n| n.kind() != INTERFACE_DECL)
            .filter_map(|n| n.child(EXTENDS_CLAUSE))
            .flat_map(tx0_syntax::SyntaxNode::children)
            .map(|t| {
                String::from_utf8_lossy(t.text()).rsplit('\\').next().unwrap_or_default().to_ascii_lowercase()
            })
            .collect();
        let mut all: Vec<Class> = nodes.into_iter().map(class).collect();
        for c in &mut all {
            c.extended_here = c.name.as_ref().is_some_and(|n| parents.contains(&n.to_ascii_lowercase()));
        }
        all.sort_by_key(|c| c.node);
        Self { all }
    }

    /// The class a node is in, the innermost one.
    pub(crate) fn around(&self, node: SyntaxNode<'_>) -> Option<&Class> {
        // Through the body: the arguments of `new class(...)` belong to the code around it.
        let class = node.ancestors().find(|a| a.kind() == CLASS_BODY)?.parent()?;
        self.all.iter().find(|c| c.node == class.id())
    }
}

fn class(node: SyntaxNode<'_>) -> Class {
    let name = node.child(NAME).map(|n| String::from_utf8_lossy(n.text()).into_owned());
    let implements = node
        .child(IMPLEMENTS_CLAUSE)
        .into_iter()
        .chain(node.child(EXTENDS_CLAUSE).filter(|_| node.kind() == INTERFACE_DECL))
        .flat_map(tx0_syntax::SyntaxNode::children)
        .map(|t| {
            let text = String::from_utf8_lossy(t.text()).into_owned();
            text.rsplit('\\').next().unwrap_or_default().to_owned()
        })
        .collect();
    let mut class = Class {
        node: node.id(),
        kind: node.kind(),
        name,
        extends: node.kind() != INTERFACE_DECL && node.child(EXTENDS_CLAUSE).is_some(),
        implements,
        uses_traits: false,
        is_abstract: has_modifier(node, ABSTRACT_KW),
        extended_here: false,
        methods: Vec::new(),
        properties: Vec::new(),
        constants: Vec::new(),
    };
    let Some(body) = node.child(CLASS_BODY) else { return class };
    for member in body.children() {
        match member.kind() {
            TRAIT_USE => class.uses_traits = true,
            METHOD_DECL => {
                let Some(name) = member.child(NAME) else { continue };
                let lower = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
                if lower == "__construct" {
                    let params =
                        member.child(PARAM_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children);
                    for param in params.filter(|p| p.child(MODIFIERS).is_some()) {
                        if let Some(var) = param.child(VARIABLE).and_then(variable_name) {
                            class.properties.push(Property { name: var.to_owned(), is_static: false });
                        }
                    }
                }
                class.methods.push(Method {
                    node: member.id(),
                    name: lower,
                    is_static: has_modifier(member, STATIC_KW),
                });
            }
            PROPERTY_DECL => {
                let is_static = has_modifier(member, STATIC_KW);
                for item in member.children().filter(|c| c.kind() == PROPERTY_ITEM) {
                    if let Some(var) = item.child(VARIABLE).and_then(variable_name) {
                        class.properties.push(Property { name: var.to_owned(), is_static });
                    }
                }
            }
            CONST_DECL => {
                for item in member.children().filter(|c| c.kind() == CONST_ITEM) {
                    if let Some(name) = item.child(NAME) {
                        class.constants.push(String::from_utf8_lossy(name.text()).into_owned());
                    }
                }
            }
            ENUM_CASE => {
                if let Some(name) = member.child(NAME) {
                    class.constants.push(String::from_utf8_lossy(name.text()).into_owned());
                }
            }
            _ => {}
        }
    }
    class
}

/// Whether `node` is in a closure or arrow function inside its class: `$this` there may be
/// bound to another object with `Closure::bind` or `->call()`.
pub(crate) fn rebindable(node: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .find(|a| matches!(a.kind(), CLOSURE | ARROW_FN) || crate::syntax::CLASSES.contains(&a.kind()))
        .is_some_and(|a| matches!(a.kind(), CLOSURE | ARROW_FN))
}

/// The classes of the file, shared by the rules that ask.
pub(crate) fn classes(cx: &tx0_rule::Context<'_>) -> std::rc::Rc<Classes> {
    let nodes: Vec<NodeId> = crate::syntax::CLASSES
        .into_iter()
        .flat_map(|k| cx.nodes_of(k))
        .map(tx0_syntax::SyntaxNode::id)
        .collect();
    cx.shared(move |tree| Classes::of(nodes.into_iter().map(|id| tree.node(id))))
}
