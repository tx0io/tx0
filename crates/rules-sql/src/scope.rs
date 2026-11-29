//! What the names of a file refer to: the variables, parameters, cursors and exceptions
//! that procedural code declares, the tables of each query, and the tables that the file
//! itself creates.
//!
//! Names are compared as the dialects compare unquoted names, without regard to case. A
//! variable's scope is the routine, block or T-SQL batch that declares it; a reference is
//! any name or variable token in that scope with the variable's name. That counts too much
//! rather than too little: a column of the same name counts as a reference, so a variable
//! is never reported unused while something might read it.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use tx0_rule::Context;
use tx0_sql::Dialect;
use tx0_sql::kind::*;
use tx0_syntax::{Element, NodeId, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};

use crate::syntax::{is_name_token, normalize, normalize_into, parts};

/// What kind of thing a declaration declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclKind {
    Local,
    Parameter,
    Cursor,
    Exception,
}

/// A declared variable, parameter, cursor or exception.
#[derive(Clone, Copy, Debug)]
pub struct Decl<'a> {
    pub kind: DeclKind,
    /// The declaring node: `VAR_DECL`, `PARAM`, `CURSOR_DECL` or `EXCEPTION_DECL`.
    pub node: SyntaxNode<'a>,
    /// The name token in the declaration.
    pub name: SyntaxToken<'a>,
    /// The tokens where the name can be referenced, `[start, end)`.
    pub scope: (u32, u32),
    /// The routine or block whose code is the scope.
    pub owner: SyntaxNode<'a>,
}

impl Decl<'_> {
    #[must_use]
    pub fn normalized(&self) -> String {
        normalize(self.name.text())
    }
}

/// The declarations of a file and an index of its name tokens, by ids, so that they can be
/// computed once per file and shared between rules.
#[derive(Debug, Default)]
pub struct ScopeData {
    decls: Vec<DeclData>,
    /// Name and variable tokens by normalized text, in text order.
    index: BTreeMap<String, Vec<u32>>,
    /// The declarations of each normalized name, as positions in `decls`, in their order.
    by_name: HashMap<String, Vec<u32>>,
}

#[derive(Clone, Copy, Debug)]
struct DeclData {
    kind: DeclKind,
    node: NodeId,
    name: TokenId,
    scope: (u32, u32),
    owner: NodeId,
}

impl ScopeData {
    #[must_use]
    pub fn new(tree: &SyntaxTree) -> Self {
        let mut index: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let mut name = String::new();
        for id in 0..count {
            let token = tree.token(TokenId(id));
            if is_name_token(token) || token.kind() == VARIABLE {
                normalize_into(token.text(), &mut name);
                if let Some(ids) = index.get_mut(name.as_str()) {
                    ids.push(id);
                } else {
                    index.insert(name.clone(), vec![id]);
                }
            }
        }
        let batches = batches(tree);
        let mut decls = Vec::new();
        let dialect = Dialect::of(tree);
        for node in tree.root().descendants() {
            match node.kind() {
                k if k == PARAM => {
                    if let Some(decl) = param(node) {
                        decls.push(decl);
                    }
                }
                k if k == VAR_DECL || k == CURSOR_DECL || k == EXCEPTION_DECL => {
                    declarations(node, dialect, &batches, &mut decls);
                }
                k if k == RETURNS_CLAUSE => {
                    // `RETURNS @t TABLE (...)` declares the table a T-SQL function fills.
                    let routine = node.parent();
                    let body = routine.and_then(|r| r.child(ROUTINE_BODY));
                    if let (Some(name), Some(owner), Some(body)) =
                        (node.child_tokens().find(|t| t.kind() == VARIABLE), routine, body)
                    {
                        let scope = (range(owner).0, range(body).1);
                        decls.push(Decl { kind: DeclKind::Local, node, name, scope, owner });
                    }
                }
                _ => {}
            }
        }
        let decls: Vec<DeclData> = decls
            .into_iter()
            .map(|d| DeclData {
                kind: d.kind,
                node: d.node.id(),
                name: d.name.id(),
                scope: d.scope,
                owner: d.owner.id(),
            })
            .collect();
        let mut by_name: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, d) in decls.iter().enumerate() {
            by_name
                .entry(normalize(tree.token(d.name).text()))
                .or_default()
                .push(u32::try_from(i).unwrap_or(u32::MAX));
        }
        Self { decls, index, by_name }
    }
}

/// The declarations of a file, and what names refer to them.
#[derive(Debug)]
pub struct Scopes<'a> {
    tree: &'a SyntaxTree,
    data: Rc<ScopeData>,
}

impl<'a> Scopes<'a> {
    /// The scopes of the file a rule checks, computed once and shared with other rules.
    #[must_use]
    pub fn of(cx: &Context<'a>) -> Self {
        Self { tree: cx.tree(), data: cx.shared(ScopeData::new) }
    }

    #[must_use]
    pub fn new(tree: &'a SyntaxTree) -> Self {
        Self { tree, data: Rc::new(ScopeData::new(tree)) }
    }

    fn decl(&self, data: &DeclData) -> Decl<'a> {
        Decl {
            kind: data.kind,
            node: self.tree.node(data.node),
            name: self.tree.token(data.name),
            scope: data.scope,
            owner: self.tree.node(data.owner),
        }
    }

    /// Every declaration, in text order.
    #[must_use]
    pub fn decls(&self) -> Vec<Decl<'a>> {
        self.data.decls.iter().map(|d| self.decl(d)).collect()
    }

    /// The tokens in a declaration's scope with its name, other than the declaration's own.
    #[must_use]
    pub fn references(&self, decl: &Decl<'a>) -> Vec<SyntaxToken<'a>> {
        let Some(ids) = self.data.index.get(&decl.normalized()) else { return Vec::new() };
        let (start, end) = decl.scope;
        let from = ids.partition_point(|&id| id < start);
        ids[from..]
            .iter()
            .take_while(|&&id| id < end)
            .filter(|&&id| id != decl.name.id().0)
            .map(|&id| self.tree.token(TokenId(id)))
            .collect()
    }

    /// The declaration a variable token refers to: the innermost one in scope.
    #[must_use]
    pub fn resolve(&self, token: SyntaxToken<'a>) -> Option<Decl<'a>> {
        let mut name = String::new();
        normalize_into(token.text(), &mut name);
        let id = token.id().0;
        self.data
            .by_name
            .get(name.as_str())?
            .iter()
            .map(|&i| &self.data.decls[i as usize])
            .filter(|d| d.scope.0 <= id && id < d.scope.1)
            .min_by_key(|d| d.scope.1 - d.scope.0)
            .map(|d| self.decl(d))
    }
}

/// The token ranges of the batches of a file, split at `GO`.
fn batches(tree: &SyntaxTree) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut start = 0;
    let end = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
    for token in tree.root().child_tokens() {
        if token.kind() == GO_SEP {
            out.push((start, token.id().0));
            start = token.id().0 + 1;
        }
    }
    out.push((start, end));
    out
}

fn range(node: SyntaxNode<'_>) -> (u32, u32) {
    let ids = node.token_ids();
    (ids.start, ids.end)
}

/// The words that come before a parameter's name or type and are not names.
const MODES: &[&[u8]] = &[b"out", b"inout", b"variadic", b"nocopy", b"output"];

fn param(node: SyntaxNode<'_>) -> Option<Decl<'_>> {
    let routine = node.parent()?.parent()?;
    let body = match routine.kind() {
        k if k == SUBPROGRAM || k == CREATE_FUNCTION_STMT || k == CREATE_PROCEDURE_STMT => {
            routine.child(ROUTINE_BODY)?
        }
        // Parameters of a cursor are scoped to the cursor's query.
        k if k == CURSOR_DECL => routine,
        _ => return None,
    };
    let mut name = None;
    for element in node.elements() {
        match element {
            Element::Node(n) if n.kind() == DATA_TYPE => break,
            Element::Token(t)
                if t.kind() == IN_KW
                    || t.kind() == AS_KW
                    || MODES.iter().any(|m| t.text().eq_ignore_ascii_case(m)) => {}
            Element::Token(t) if t.kind() == VARIABLE || is_name_token(t) => {
                if name.is_some() {
                    return None;
                }
                name = Some(t);
            }
            Element::Node(_) | Element::Token(_) => return None,
        }
    }
    let name = name?;
    node.child(DATA_TYPE)?;
    // The scope covers the header too, where the parameter is declared and defaulted.
    let scope = if routine.kind() == CURSOR_DECL { range(body) } else { (range(routine).0, range(body).1) };
    Some(Decl { kind: DeclKind::Parameter, node, name, scope, owner: routine })
}

/// The declarations in a `VAR_DECL`, `CURSOR_DECL` or `EXCEPTION_DECL`.
fn declarations<'a>(node: SyntaxNode<'a>, dialect: Dialect, batches: &[(u32, u32)], out: &mut Vec<Decl<'a>>) {
    let kind = match node.kind() {
        k if k == CURSOR_DECL => DeclKind::Cursor,
        k if k == EXCEPTION_DECL => DeclKind::Exception,
        _ => DeclKind::Local,
    };
    let Some(parent) = node.parent() else { return };
    let (owner, scope) = if parent.kind() == DECLARE_SECTION {
        let Some(owner) = parent.parent() else { return };
        // A package specification declares for every user of the package.
        if owner.kind() == CREATE_PACKAGE_STMT {
            return;
        }
        (owner, range(owner))
    } else if parent.kind() == DECLARE_STMT {
        let owner = node
            .ancestors()
            .find(|a| matches!(a.kind(), k if k == BLOCK && dialect != Dialect::TSql || [CREATE_PROCEDURE_STMT, CREATE_FUNCTION_STMT, CREATE_TRIGGER_STMT].contains(&k)));
        if let Some(owner) = owner {
            (owner, range(owner))
        } else {
            let at = node.token_ids().start;
            let Some(&batch) = batches.iter().find(|(s, e)| *s <= at && at < *e) else { return };
            (node.tree().root(), batch)
        }
    } else {
        return;
    };
    let tokens: Vec<SyntaxToken<'a>> = node.child_tokens().collect();
    let names: Vec<SyntaxToken<'a>> = if kind == DeclKind::Cursor {
        // PL/SQL writes `CURSOR c`, the others `c CURSOR`.
        let at = usize::from(tokens.first().is_some_and(|t| t.kind() == CURSOR_KW));
        tokens.get(at).copied().into_iter().collect()
    } else {
        // The first name, and in MySQL's `DECLARE a, b INT` the names after commas.
        {
            let mut names: Vec<SyntaxToken<'a>> = tokens.first().copied().into_iter().collect();
            let mut at = 1;
            while tokens.get(at).is_some_and(|t| t.kind() == COMMA) {
                match tokens.get(at + 1) {
                    Some(name) if is_name_token(*name) || name.kind() == VARIABLE => names.push(*name),
                    _ => break,
                }
                at += 2;
            }
            names
        }
    };
    for name in names {
        if name.kind() == VARIABLE || is_name_token(name) {
            out.push(Decl { kind, node, name, scope, owner });
        }
    }
}

/// A table of a query's `FROM` clause.
#[derive(Clone, Debug)]
pub struct QueryTable<'a> {
    /// The `TABLE_REF` or `DERIVED_TABLE`.
    pub node: SyntaxNode<'a>,
    /// The alias, normalized.
    pub alias: Option<String>,
    /// The last part of the table's name, normalized, for named tables.
    pub name: Option<String>,
}

impl QueryTable<'_> {
    /// The name the query refers to the table by: its alias, or else its name.
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.alias.as_deref().or(self.name.as_deref())
    }
}

/// The table a `TABLE_REF` or `DERIVED_TABLE` stands for.
#[must_use]
pub fn table_of(node: SyntaxNode<'_>) -> Option<QueryTable<'_>> {
    if node.kind() != TABLE_REF && node.kind() != DERIVED_TABLE {
        return None;
    }
    let alias = node.child(ALIAS).and_then(alias_name);
    let name = node.child(OBJECT_NAME).and_then(|n| parts(n).pop());
    Some(QueryTable { node, alias, name })
}

/// The tables of a `FROM` clause, through joins but not into subqueries.
#[must_use]
pub fn tables(from: SyntaxNode<'_>) -> Vec<QueryTable<'_>> {
    let mut out = Vec::new();
    let mut stack: Vec<SyntaxNode<'_>> = from.children().collect();
    stack.reverse();
    while let Some(node) = stack.pop() {
        match node.kind() {
            k if k == TABLE_REF || k == DERIVED_TABLE => out.extend(table_of(node)),
            k if k == JOIN_EXPR => {
                let mut children: Vec<_> = node.children().collect();
                children.reverse();
                stack.extend(children);
            }
            _ => {}
        }
    }
    out
}

/// The name an `ALIAS` node gives.
#[must_use]
pub fn alias_name(alias: SyntaxNode<'_>) -> Option<String> {
    alias
        .child_tokens()
        .find(|t| t.kind() != AS_KW && (is_name_token(*t) || t.kind() == STRING || t.kind() == VARIABLE))
        .map(|t| normalize(t.text()).trim_matches('\'').to_owned())
}

/// A column that a `CREATE TABLE` in the file defines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    /// The first word of the type, normalized, such as `varchar` or `int`.
    pub type_name: String,
    pub not_null: bool,
    pub primary_key: bool,
}

/// A table that the file creates.
#[derive(Clone, Debug, Default)]
pub struct Table {
    pub columns: Vec<Column>,
    pub primary_key: bool,
}

impl Table {
    #[must_use]
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }
}

/// The tables the file creates, by the last part of their name. A table created twice, or
/// altered in ways the catalog does not follow, is left out, so that what is known is right.
#[derive(Debug, Default)]
pub struct Catalog {
    pub tables: BTreeMap<String, Table>,
}

impl Catalog {
    #[must_use]
    pub fn new(tree: &SyntaxTree) -> Self {
        let mut tables: BTreeMap<String, Table> = BTreeMap::new();
        let mut doubtful = Vec::new();
        for statement in tree.root().descendants().filter(|n| n.kind() == CREATE_TABLE_STMT) {
            let Some(name) = statement.child(OBJECT_NAME).and_then(|n| parts(n).pop()) else { continue };
            let Some(elements) = statement.child(TABLE_ELEMENTS) else {
                doubtful.push(name);
                continue;
            };
            let table = table(elements);
            if tables.insert(name.clone(), table).is_some() {
                doubtful.push(name);
            }
        }
        for alter in tree.root().descendants().filter(|n| n.kind() == ALTER_TABLE_STMT) {
            let Some(name) = alter.child(OBJECT_NAME).and_then(|n| parts(n).pop()) else { continue };
            let Some(table) = tables.get_mut(&name) else { continue };
            for action in alter.children().filter(|c| c.kind() == ALTER_ACTION) {
                if let Some(def) = action.child(COLUMN_DEF) {
                    if let Some(column) = column(def) {
                        table.primary_key |= column.primary_key;
                        table.columns.push(column);
                    }
                } else if let Some(constraint) = action.child(TABLE_CONSTRAINT) {
                    table.primary_key |= constraint.child_token(PRIMARY_KW).is_some();
                } else {
                    // Dropped, renamed or changed columns: the definition no longer tells.
                    doubtful.push(name.clone());
                }
            }
        }
        for name in doubtful {
            tables.remove(&name);
        }
        Self { tables }
    }

    #[must_use]
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.get(name)
    }
}

fn table(elements: SyntaxNode<'_>) -> Table {
    let mut table = Table::default();
    for element in elements.children() {
        if element.kind() == COLUMN_DEF {
            if let Some(column) = column(element) {
                table.primary_key |= column.primary_key;
                table.columns.push(column);
            }
        } else if element.kind() == TABLE_CONSTRAINT && element.child_token(PRIMARY_KW).is_some() {
            table.primary_key = true;
            // `PRIMARY KEY (a, b)` makes its columns not null.
            let names: Vec<String> = element
                .children()
                .filter(|c| c.kind() == COLUMN_LIST)
                .flat_map(|list| list.children().filter_map(|n| parts(n).pop()).collect::<Vec<_>>())
                .collect();
            for column in &mut table.columns {
                if names.contains(&column.name) {
                    column.not_null = true;
                    column.primary_key = true;
                }
            }
        }
    }
    table
}

fn column(def: SyntaxNode<'_>) -> Option<Column> {
    let name = def.first_token().filter(|t| is_name_token(*t)).map(|t| normalize(t.text()))?;
    let type_name = def
        .child(DATA_TYPE)
        .and_then(tx0_syntax::SyntaxNode::first_token)
        .map(|t| normalize(t.text()))
        .unwrap_or_default();
    let mut not_null = false;
    let mut primary_key = false;
    for constraint in def.children().filter(|c| c.kind() == COLUMN_CONSTRAINT) {
        let first = constraint.child_tokens().find(|t| {
            t.kind() != CONSTRAINT_KW && !is_name_token(*t) || t.kind() == NOT_KW || t.kind() == PRIMARY_KW
        });
        match first.map(tx0_syntax::SyntaxToken::kind) {
            Some(k) if k == NOT_KW => not_null = true,
            Some(k) if k == PRIMARY_KW => {
                primary_key = true;
                not_null = true;
            }
            _ => {}
        }
    }
    // SQL Server's and MySQL's identity columns are never null either.
    let text = def.text();
    if contains_word(text, b"identity")
        || contains_word(text, b"auto_increment")
        || contains_word(text, b"serial")
    {
        not_null = true;
    }
    Some(Column { name, type_name, not_null, primary_key })
}

/// Whether a text holds a word, in any case, outside of other words.
pub(crate) fn contains_word(text: &[u8], word: &[u8]) -> bool {
    let n = word.len();
    text.windows(n).enumerate().any(|(i, w)| {
        w.eq_ignore_ascii_case(word)
            && (i == 0 || !is_word_byte(text[i - 1]))
            && text.get(i + n).is_none_or(|&b| !is_word_byte(b))
    })
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Whether a kind is one of the statements of procedural code that change a variable.
#[must_use]
pub fn is_assignment_target(token: SyntaxToken<'_>) -> bool {
    let parent = token.parent();
    let holder = match parent.kind() {
        k if k == NAME_REF || k == VARIABLE_REF => parent.parent(),
        _ => Some(parent),
    };
    let Some(holder) = holder else { return false };
    let first_child =
        |n: SyntaxNode<'_>| n.first_child().is_some_and(|c| c.text_range().start == token.text_range().start);
    match holder.kind() {
        k if k == ASSIGN_STMT || k == ASSIGNMENT => first_child(holder),
        k if k == INTO_CLAUSE => true,
        k if k == ALIAS => {
            holder.parent().is_some_and(|p| p.kind() == SELECT_ITEM) && token.kind() == VARIABLE
        }
        _ => false,
    }
}

/// Every token kind a reference can have.
pub const REFERENCE_KINDS: [SyntaxKind; 3] = [IDENT, QUOTED_IDENT, VARIABLE];
