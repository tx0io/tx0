//! What calls call and what they are given: the dotted names that imports give to
//! expressions such as `subprocess.run` or `loads`, and the arguments of a call.

use tx0_python::kind::{
    ARG_LIST, ATTRIBUTE_EXPR, CALL_EXPR, DOT, DOTTED_NAME, DOUBLE_STARRED_EXPR, ELLIPSIS, EQ, FALSE_KW,
    FUNCTION_DEF, IDENT, IMPORT_FROM_STMT, IMPORT_STMT, KEYWORD_ARG, LITERAL, NAME, NONE_KW, STARRED_EXPR,
    TRUE_KW,
};
use tx0_syntax::{Element, SyntaxNode};

use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

/// Whether the file imports the package `top`, such as `django`, or a module below it, with
/// `import` or `from ... import`. Rules for a framework check this first, so that a class
/// or a call of the same name from elsewhere is left alone.
pub(crate) fn imports_package(cx: &tx0_rule::Context<'_>, top: &str) -> bool {
    let under =
        |module: &str| module == top || module.strip_prefix(top).is_some_and(|rest| rest.starts_with('.'));
    let plain = cx.nodes_of(IMPORT_STMT).any(|stmt| {
        let text = String::from_utf8_lossy(stmt.text());
        let names = text.trim_start().strip_prefix("import").unwrap_or("").to_owned();
        names.split(',').any(|alias| alias.split_whitespace().next().is_some_and(under))
    });
    plain
        || cx.nodes_of(IMPORT_FROM_STMT).any(|stmt| {
            let text = String::from_utf8_lossy(stmt.text());
            let rest = text.trim_start().strip_prefix("from").unwrap_or("");
            rest.split_whitespace().next().is_some_and(under)
        })
}

/// The dotted name an expression stands for: a builtin such as `open`, or a module and
/// the names after it, as the file's imports give them. `import subprocess as sp` makes
/// `sp.run` stand for `subprocess.run`, and `from yaml import load` makes `load` stand for
/// `yaml.load`. Names bound in any other way, and relative imports, give `None`. A name
/// imported in several places, as in `try: import cPickle as pickle except: import
/// pickle`, takes the name of its first import.
pub(crate) fn qualified(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<String> {
    let expr = unparen(expr);
    if expr.kind() == ATTRIBUTE_EXPR {
        let base = qualified(scopes, expr.first_child()?)?;
        let attr = expr.child_token(IDENT)?;
        return Some(format!("{base}.{}", String::from_utf8_lossy(attr.text())));
    }
    match scopes.resolve(expr) {
        Target::Builtin(name) => Some(name.to_owned()),
        Target::Variable(var) => {
            let mut bindings = scopes.bindings(var);
            let first = bindings.next()?;
            if first.kind != BindingKind::Import || bindings.any(|b| b.kind != BindingKind::Import) {
                return None;
            }
            imported(first.node)
        }
        Target::Unknown => None,
    }
}

/// The dotted name an `IMPORT_ALIAS` binds.
fn imported(alias: SyntaxNode<'_>) -> Option<String> {
    let stmt = alias.parent()?;
    let renamed = alias.child_token(tx0_python::kind::AS_KW).is_some();
    if stmt.kind() == IMPORT_STMT {
        let dotted = alias.child(DOTTED_NAME)?;
        let mut parts = dotted.child_tokens().filter(|t| t.kind() == IDENT).map(|t| text(t.text()));
        return if renamed { Some(parts.collect::<Vec<_>>().join(".")) } else { parts.next() };
    }
    if stmt.kind() != IMPORT_FROM_STMT {
        return None;
    }
    // A relative import names a module of the project, which could be called anything.
    if stmt.child_tokens().any(|t| t.kind() == DOT || t.kind() == ELLIPSIS) {
        return None;
    }
    let module = stmt.child(DOTTED_NAME)?;
    let module: Vec<String> =
        module.child_tokens().filter(|t| t.kind() == IDENT).map(|t| text(t.text())).collect();
    let name = alias.child_token(IDENT)?;
    Some(format!("{}.{}", module.join("."), text(name.text())))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The names that the imports of a file bind anywhere in it, with the dotted name each
/// stands for, sorted by name. It tells cheaply what an expression may stand for, before
/// names are resolved.
#[derive(Debug, Default)]
pub(crate) struct Imports(Vec<(Vec<u8>, String)>);

impl Imports {
    fn of(tree: &tx0_syntax::SyntaxTree) -> Self {
        let mut names = Vec::new();
        // Imports are statements, so they are found without leaving the statement lists.
        let mut stack = vec![tree.root()];
        while let Some(node) = stack.pop() {
            let kind = node.kind();
            if kind == IMPORT_STMT || kind == IMPORT_FROM_STMT {
                for alias in node.children().filter(|a| a.kind() == tx0_python::kind::IMPORT_ALIAS) {
                    let own = alias.child_tokens().filter(|t| t.kind() == IDENT).last();
                    let name = own.or_else(|| alias.child(DOTTED_NAME).and_then(SyntaxNode::first_token));
                    if let (Some(name), Some(path)) = (name, imported(alias)) {
                        names.push((name.text().to_vec(), path));
                    }
                }
            } else if is_statement_container(kind) {
                stack.extend(node.children());
            }
        }
        names.sort();
        Self(names)
    }

    /// The dotted name an import binds to `name`, if one does.
    fn lookup(&self, name: &[u8]) -> Option<&str> {
        let at = self.0.partition_point(|(n, _)| n.as_slice() < name);
        self.0.get(at).filter(|(n, _)| n == name).map(|(_, path)| path.as_str())
    }

    /// The dotted name an expression may stand for: the import of its first name, if any
    /// import binds that name, else the name itself, which may be a builtin.
    fn guess(&self, expr: SyntaxNode<'_>) -> Option<String> {
        let expr = unparen(expr);
        if expr.kind() == ATTRIBUTE_EXPR {
            let base = self.guess(expr.first_child()?)?;
            let attr = expr.child_token(IDENT)?;
            return Some(format!("{base}.{}", String::from_utf8_lossy(attr.text())));
        }
        if expr.kind() != NAME {
            return None;
        }
        let name = expr.first_token()?.text();
        Some(self.lookup(name).map_or_else(|| text(name), str::to_owned))
    }
}

/// The calls of a file by the last name of their callee, so that a rule looking for a few
/// functions visits only the calls that may be theirs.
#[derive(Debug, Default)]
pub(crate) struct CallIndex(Vec<(u64, tx0_syntax::NodeId)>);

/// A hash of a name, which keeps the index free of allocations. Calls found by it are
/// checked against the name itself.
fn name_hash(name: &[u8]) -> u64 {
    name.iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

impl CallIndex {
    fn of(cx: &tx0_rule::Context<'_>) -> Self {
        let mut calls: Vec<(u64, tx0_syntax::NodeId)> = cx
            .nodes_of(CALL_EXPR)
            .filter_map(|call| Some((name_hash(callee_last(call)?), call.id())))
            .collect();
        calls.sort_unstable();
        Self(calls)
    }

    /// The calls whose callee's last name may be `last`, in text order.
    pub(crate) fn calls(&self, last: &[u8]) -> impl Iterator<Item = tx0_syntax::NodeId> + '_ {
        let hash = name_hash(last);
        let start = self.0.partition_point(|(h, _)| *h < hash);
        self.0[start..].iter().take_while(move |(h, _)| *h == hash).map(|(_, id)| *id)
    }
}

/// What an expression may stand for, from the imports alone; see [`Imports`]. A cheap test
/// before [`qualified`] confirms it.
pub(crate) fn guess(cx: &tx0_rule::Context<'_>, expr: SyntaxNode<'_>) -> Option<String> {
    cx.shared(Imports::of).guess(expr)
}

/// Whether statements can be found among the children of a node of this kind.
fn is_statement_container(kind: tx0_syntax::SyntaxKind) -> bool {
    use tx0_python::kind::{
        BLOCK, CLASS_DEF, ELIF_CLAUSE, ELSE_CLAUSE, FINALLY_CLAUSE, FOR_STMT, IF_STMT, MODULE, TRY_STMT,
        WHILE_STMT, WITH_STMT,
    };
    [
        MODULE,
        BLOCK,
        IF_STMT,
        ELIF_CLAUSE,
        ELSE_CLAUSE,
        TRY_STMT,
        tx0_python::kind::EXCEPT_CLAUSE,
        FINALLY_CLAUSE,
        WITH_STMT,
        FOR_STMT,
        WHILE_STMT,
        FUNCTION_DEF,
        CLASS_DEF,
        tx0_python::kind::MATCH_STMT,
        tx0_python::kind::MATCH_BLOCK,
        tx0_python::kind::CASE_CLAUSE,
    ]
    .contains(&kind)
}

/// The dotted name of what a call calls, as [`qualified`] gives it.
pub(crate) fn callee(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> Option<String> {
    if call.kind() != CALL_EXPR {
        return None;
    }
    qualified(scopes, call.first_child()?)
}

/// The last name of what a call calls: `run` for `subprocess.run(...)` and `f(...)`. A
/// cheap test before the full name is worked out.
pub(crate) fn callee_last(call: SyntaxNode<'_>) -> Option<&[u8]> {
    let callee = unparen(call.first_child()?);
    match callee.kind() {
        k if k == NAME => callee.first_token().map(tx0_syntax::SyntaxToken::text),
        k if k == ATTRIBUTE_EXPR => callee.child_token(IDENT).map(tx0_syntax::SyntaxToken::text),
        _ => None,
    }
}

/// The arguments of a call.
#[derive(Debug, Default)]
pub(crate) struct Args<'a> {
    pub(crate) positional: Vec<SyntaxNode<'a>>,
    pub(crate) keywords: Vec<(&'a [u8], SyntaxNode<'a>)>,
    /// Whether `*` or `**` unpacks values into the arguments, so that more may be given
    /// than are written.
    pub(crate) unpacked: bool,
}

impl<'a> Args<'a> {
    /// The arguments of a `CALL_EXPR`, or `None` if it has no argument list.
    pub(crate) fn of(call: SyntaxNode<'a>) -> Option<Self> {
        let list = call.child(ARG_LIST)?;
        let mut args = Args::default();
        for arg in list.children() {
            match arg.kind() {
                k if k == KEYWORD_ARG => {
                    let name = arg.child_token(IDENT)?;
                    let value = arg
                        .elements()
                        .skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == EQ))
                        .find_map(Element::into_node)?;
                    args.keywords.push((name.text(), value));
                }
                k if k == STARRED_EXPR || k == DOUBLE_STARRED_EXPR => args.unpacked = true,
                _ => args.positional.push(arg),
            }
        }
        Some(args)
    }

    /// The value given for a keyword.
    pub(crate) fn keyword(&self, name: &str) -> Option<SyntaxNode<'a>> {
        self.keywords.iter().find(|(n, _)| *n == name.as_bytes()).map(|(_, v)| *v)
    }

    /// The argument given for a parameter, by position or by keyword.
    pub(crate) fn get(&self, position: usize, name: &str) -> Option<SyntaxNode<'a>> {
        self.positional.get(position).copied().or_else(|| self.keyword(name))
    }
}

/// The constant a `LITERAL` holds, for the keywords `True`, `False` and `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Keyword {
    True,
    False,
    None,
}

/// The keyword constant an expression is, if it is one.
pub(crate) fn keyword_constant(expr: SyntaxNode<'_>) -> Option<Keyword> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    match expr.first_token()?.kind() {
        k if k == TRUE_KW => Some(Keyword::True),
        k if k == FALSE_KW => Some(Keyword::False),
        k if k == NONE_KW => Some(Keyword::None),
        _ => None,
    }
}

/// The last name of a dotted expression: `setter` for `@x.setter`.
pub(crate) fn last_name(expr: SyntaxNode<'_>) -> Option<&[u8]> {
    match expr.kind() {
        k if k == NAME => expr.first_token().map(tx0_syntax::SyntaxToken::text),
        k if k == ATTRIBUTE_EXPR => expr.child_token(IDENT).map(tx0_syntax::SyntaxToken::text),
        _ => None,
    }
}

/// The value a name was given, if the variable it refers to is bound in one place only,
/// by an assignment of that one name, as in `x = value`, or by `with value as x`.
pub(crate) fn sole_value<'a>(scopes: &Scopes<'a>, name: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    let Target::Variable(var) = scopes.resolve(unparen(name)) else { return None };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
    let node = binding.node;
    match binding.kind {
        BindingKind::Assignment if node.kind() == tx0_python::kind::ASSIGN_STMT => {
            let parts: Vec<SyntaxNode<'a>> = node.children().collect();
            let [target, value] = parts.as_slice() else { return None };
            (target.kind() == NAME).then_some(*value)
        }
        BindingKind::With => {
            let target = node.children().nth(1)?;
            (target.kind() == NAME).then(|| node.first_child()).flatten()
        }
        _ => None,
    }
}

/// The calls of a file whose callee has one of the given dotted names, with that name.
/// Calls are first picked by the last part of the name, so that names are resolved only
/// for calls that may match.
pub(crate) fn calls_named<'a>(
    cx: &tx0_rule::Context<'a>,
    scopes: &mut Option<Scopes<'a>>,
    names: &[&str],
) -> Vec<(SyntaxNode<'a>, String)> {
    let mut found = Vec::new();
    let mut imports = None;
    let index = cx.shared(|_| CallIndex::of(cx));
    let mut lasts: Vec<&[u8]> = names.iter().map(|n| n.rsplit('.').next().unwrap_or(n).as_bytes()).collect();
    lasts.sort_unstable();
    lasts.dedup();
    let tree = cx.tree();
    let mut calls: Vec<SyntaxNode<'a>> =
        lasts.iter().flat_map(|last| index.calls(last)).map(|id| tree.node(id)).collect();
    calls.sort_unstable_by_key(|c| c.id());
    for call in calls {
        if !callee_last(call).is_some_and(|l| lasts.contains(&l)) {
            continue;
        }
        let imports = imports.get_or_insert_with(|| cx.shared(Imports::of));
        let Some(target) = call.first_child() else { continue };
        // A name no import binds stands for itself, which needs no new string.
        let plain = unparen(target);
        let may_match = if plain.kind() == NAME && imports.lookup(plain.text()).is_none() {
            std::str::from_utf8(plain.text()).is_ok_and(|n| names.contains(&n))
        } else {
            imports.guess(target).is_some_and(|g| names.contains(&g.as_str()))
        };
        if !may_match {
            continue;
        }
        let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
        if let Some(name) = callee(scopes, call).filter(|q| names.contains(&q.as_str())) {
            found.push((call, name));
        }
    }
    found
}

/// Whether an expression is a string literal without replacement fields, whose value is
/// fixed when the code is written.
pub(crate) fn is_constant_string(expr: SyntaxNode<'_>) -> bool {
    crate::syntax::plain_string(unparen(expr)).is_some()
}

/// The builtin a call calls, such as `list` in `list(x)`, if its callee is a name that
/// refers to the builtin.
pub(crate) fn builtin_callee(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> Option<&'static str> {
    if call.kind() != CALL_EXPR || call.child(ARG_LIST).is_none() {
        return None;
    }
    scopes.builtin(call.first_child()?)
}

/// The arguments of a call, in order.
pub(crate) fn arguments(call: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default()
}

/// The only argument of a call that has exactly one, given by position and not unpacked.
pub(crate) fn only_argument(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let args = arguments(call);
    match args.as_slice() {
        [arg] if ![KEYWORD_ARG, STARRED_EXPR, DOUBLE_STARRED_EXPR].contains(&arg.kind()) => Some(*arg),
        _ => None,
    }
}

/// The value of the keyword argument `name` of a call.
pub(crate) fn keyword<'a>(call: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    arguments(call)
        .into_iter()
        .filter(|a| a.kind() == KEYWORD_ARG)
        .find(|a| a.child_token(IDENT).is_some_and(|t| t.text() == name))
        .and_then(|a| a.children().last())
}

/// Whether a call passes `**kwargs`, which may hold any keyword.
pub(crate) fn has_unpacked_keywords(call: SyntaxNode<'_>) -> bool {
    arguments(call).iter().any(|a| a.kind() == DOUBLE_STARRED_EXPR)
}

/// The receiver and the method name of a call such as `items.append(x)`.
pub(crate) fn method_call(call: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &[u8])> {
    if call.kind() != CALL_EXPR || call.child(ARG_LIST).is_none() {
        return None;
    }
    let callee = call.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR)?;
    Some((callee.first_child()?, callee.child_token(IDENT)?.text()))
}

/// Whether an import of the file binds a name to the module `root` or to something in it,
/// as `import pandas as pd` and `from pandas import merge` do for `pandas`. A cheap test
/// that a rule about a library applies to a file at all.
pub(crate) fn imports_from(cx: &tx0_rule::Context<'_>, root: &str) -> bool {
    if !cx.text().contains(root) {
        return false;
    }
    cx.shared(Imports::of)
        .0
        .iter()
        .any(|(_, path)| path.strip_prefix(root).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')))
}

/// The dotted names of the bases of a class, as the file's imports give them; bases that
/// are not imported names are left out.
pub(crate) fn base_names(scopes: &Scopes<'_>, class: SyntaxNode<'_>) -> Vec<String> {
    class
        .child(ARG_LIST)
        .into_iter()
        .flat_map(tx0_syntax::SyntaxNode::children)
        .filter(|b| b.kind() != KEYWORD_ARG)
        .filter_map(|b| qualified(scopes, b))
        .collect()
}

/// Whether a definition has a decorator whose dotted name, as the imports give it, is one
/// of `names`; arguments of the decorator do not matter.
pub(crate) fn decorated_with_qualified(scopes: &Scopes<'_>, def: SyntaxNode<'_>, names: &[&str]) -> bool {
    crate::defs::decorators(def).any(|d| qualified(scopes, d).is_some_and(|q| names.contains(&q.as_str())))
}

/// The functions decorated with one of the decorators `names`, given by dotted names.
pub(crate) fn functions_decorated<'a>(
    cx: &tx0_rule::Context<'a>,
    scopes: &mut Option<Scopes<'a>>,
    names: &[&str],
) -> Vec<SyntaxNode<'a>> {
    let lasts: Vec<&[u8]> = names.iter().map(|n| n.rsplit('.').next().unwrap_or(n).as_bytes()).collect();
    let mut found = Vec::new();
    for def in cx.nodes_of(FUNCTION_DEF) {
        if !crate::defs::decorator_names(def).any(|n| lasts.contains(&n)) {
            continue;
        }
        let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
        if decorated_with_qualified(scopes, def, names) {
            found.push(def);
        }
    }
    found
}

/// The classes that have one of the bases `names`, given by dotted names.
pub(crate) fn classes_based_on<'a>(
    cx: &tx0_rule::Context<'a>,
    scopes: &mut Option<Scopes<'a>>,
    names: &[&str],
) -> Vec<SyntaxNode<'a>> {
    let lasts: Vec<&[u8]> = names.iter().map(|n| n.rsplit('.').next().unwrap_or(n).as_bytes()).collect();
    let mut found = Vec::new();
    for class in cx.nodes_of(tx0_python::kind::CLASS_DEF) {
        let Some(list) = class.child(ARG_LIST) else { continue };
        if !list.children().filter_map(last_name).any(|n| lasts.contains(&n)) {
            continue;
        }
        let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
        if base_names(scopes, class).iter().any(|b| names.contains(&b.as_str())) {
            found.push(class);
        }
    }
    found
}

/// The function definition or lambda that a node is part of, nearest first.
pub(crate) fn enclosing_function(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| a.kind() == FUNCTION_DEF)
}

/// Whether a literal or keyword argument is the constant `True`.
pub(crate) fn is_true(expr: SyntaxNode<'_>) -> bool {
    keyword_constant(expr) == Some(Keyword::True)
}

/// Whether an expression looks like a logger: the `logging` module, or a name or attribute
/// whose last part contains `log`, such as `logger`, `log` or `self._logger`.
pub(crate) fn is_logger(scopes: &Scopes<'_>, receiver: SyntaxNode<'_>) -> bool {
    if qualified(scopes, receiver).as_deref() == Some("logging") {
        return true;
    }
    let text = receiver.text();
    let last = text.rsplit(|&b| b == b'.').next().unwrap_or(text);
    last.to_ascii_lowercase().windows(3).any(|w| w == b"log") && !last.eq_ignore_ascii_case(b"warnings")
}
