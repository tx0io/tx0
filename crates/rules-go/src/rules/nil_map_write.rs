use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    AMP, ASSIGN_STMT, BLOCK, COMPOSITE_LIT, EXPR_LIST, FIELD_DECL, FOR_STMT, IDENT, IF_STMT, INC_DEC_STMT,
    INDEX_EXPR, KEYED_ELEMENT, LITERAL_VALUE, MAP_TYPE, NAME, SELECTOR_EXPR, SHORT_VAR_DECL, STRUCT_TYPE,
    TYPE_NAME, TYPE_SPEC, UNARY_EXPR, VAR_DECL, VAR_SPEC,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{If, statements, unparen};

/// ```go
/// var counts map[string]int
/// counts["a"]++
/// ```
/// A map declared without a value is nil, and writing to a nil map panics. It is made with
/// `make` or a composite literal first.
///
/// Reported is the first statement after `var m map[K]V`, in the same block, that writes
/// an element of `m` by assignment or `++`/`--`, when no statement between them mentions
/// `m` in any other way. The write may also be the first mention of `m` in a branch of an
/// `if` or in the body of a `for` whose condition does not mention `m`.
///
/// The same holds for a map field of a struct type of the file: after `var x T`,
/// `x := T{...}` or `x := &T{...}` with a literal that does not set the field, the first
/// statement of the block that mentions `x` must not write an element of `x.field`.
pub(crate) struct NilMapWrite(RuleInfo);

impl NilMapWrite {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "nil-map-write",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an element is written to a map that was declared without a value and is nil, which panics",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for NilMapWrite {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of a map variable that a `var` statement declares without a value.
fn nil_map(stmt: SyntaxNode<'_>) -> Option<&[u8]> {
    let decl = stmt.children().find(|c| c.kind() == VAR_DECL).or((stmt.kind() == VAR_DECL).then_some(stmt))?;
    let specs: Vec<_> = decl.children().filter(|c| c.kind() == VAR_SPEC).collect();
    let [spec] = specs[..] else { return None };
    let names: Vec<_> = spec.child_tokens().filter(|t| t.kind() == IDENT).collect();
    let [name] = names[..] else { return None };
    let children: Vec<_> = spec.children().collect();
    let [ty] = children[..] else { return None };
    (ty.kind() == MAP_TYPE && spec.child_token(tx0_go::kind::EQ).is_none()).then(|| name.text())
}

/// Whether a statement writes an element of the map `name`.
fn writes(stmt: SyntaxNode<'_>, name: &[u8]) -> bool {
    let target = match stmt.kind() {
        k if k == ASSIGN_STMT => stmt.first_child().and_then(tx0_syntax::SyntaxNode::first_child),
        k if k == INC_DEC_STMT => stmt.first_child(),
        _ => None,
    };
    let Some(target) = target.map(unparen) else { return false };
    target.kind() == INDEX_EXPR
        && target.first_child().map(unparen).is_some_and(|m| m.kind() == NAME && m.text() == name)
}

impl Rule for NilMapWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("map[") {
            return;
        }
        for block in cx.nodes_of(BLOCK) {
            let stmts = statements(block);
            for (i, stmt) in stmts.iter().enumerate() {
                let Some(name) = nil_map(*stmt) else { continue };
                for later in &stmts[i + 1..] {
                    let write = if writes(*later, name) { Some(*later) } else { branch_write(*later, name) };
                    if let Some(write) = write {
                        cx.report(
                            write,
                            format!("`{}` is nil here; writing to it panics", String::from_utf8_lossy(name)),
                        )
                        .note("make the map first, as with `make`")
                        .emit();
                        break;
                    }
                    if mentions(*later, name) {
                        break;
                    }
                }
            }
        }
        let fields = map_fields(cx);
        if fields.is_empty() {
            return;
        }
        for block in cx.nodes_of(BLOCK) {
            let stmts = statements(block);
            for (i, stmt) in stmts.iter().enumerate() {
                let Some((name, unset)) = fresh_struct(*stmt, &fields) else { continue };
                for later in &stmts[i + 1..] {
                    if let Some(field) = field_write(*later, name).filter(|f| unset.contains(f)) {
                        let shown =
                            format!("{}.{}", String::from_utf8_lossy(name), String::from_utf8_lossy(field));
                        cx.report(*later, format!("`{shown}` is nil here; writing to it panics"))
                            .note("make the map first, as with `make`, or set it in the literal")
                            .emit();
                        break;
                    }
                    if mentions(*later, name) {
                        break;
                    }
                }
            }
        }
    }
}

/// Whether a node mentions the name.
fn mentions(node: SyntaxNode<'_>, name: &[u8]) -> bool {
    node.descendants().any(|n| n.kind() == NAME && n.text() == name)
}

/// The first write of an element of the map `name` in a branch of an `if` or the body of a
/// `for`, when nothing before it in that branch, and nothing in the condition, mentions it.
fn branch_write<'a>(stmt: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    let bodies: Vec<SyntaxNode<'a>> = match stmt.kind() {
        k if k == IF_STMT => {
            let parts = If::of(stmt)?;
            if parts.init.is_some_and(|i| mentions(i, name)) || mentions(parts.condition, name) {
                return None;
            }
            std::iter::once(parts.then).chain(parts.otherwise).collect()
        }
        k if k == FOR_STMT => {
            if stmt.children().filter(|c| c.kind() != BLOCK).any(|c| mentions(c, name)) {
                return None;
            }
            stmt.child(BLOCK).into_iter().collect()
        }
        _ => return None,
    };
    for body in bodies {
        if body.kind() == IF_STMT {
            if let Some(write) = branch_write(body, name) {
                return Some(write);
            }
            continue;
        }
        for inner in statements(body) {
            if writes(inner, name) {
                return Some(inner);
            }
            if let Some(write) = branch_write(inner, name) {
                return Some(write);
            }
            if mentions(inner, name) {
                break;
            }
        }
    }
    None
}

/// The struct types of the file with their fields of map type.
fn map_fields<'a>(cx: &Context<'a>) -> Vec<(&'a [u8], Vec<&'a [u8]>)> {
    let mut out = Vec::new();
    for spec in cx.nodes_of(TYPE_SPEC) {
        let (Some(name), Some(st)) =
            (spec.child_token(IDENT), spec.children().find(|c| c.kind() == STRUCT_TYPE))
        else {
            continue;
        };
        let maps: Vec<&[u8]> = st
            .children()
            .filter(|f| f.kind() == FIELD_DECL && f.children().last().is_some_and(|t| t.kind() == MAP_TYPE))
            .flat_map(|f| {
                f.child_tokens()
                    .filter(|t| t.kind() == IDENT)
                    .map(tx0_syntax::SyntaxToken::text)
                    .collect::<Vec<_>>()
            })
            .collect();
        if !maps.is_empty() {
            out.push((name.text(), maps));
        }
    }
    out
}

/// A variable made in a statement as a struct of a type with map fields, with the map
/// fields its literal leaves unset: `var x T`, `x := T{...}` or `x := &T{...}`.
fn fresh_struct<'a>(
    stmt: SyntaxNode<'a>,
    fields: &[(&[u8], Vec<&'a [u8]>)],
) -> Option<(&'a [u8], Vec<&'a [u8]>)> {
    let lookup = |ty: SyntaxNode<'_>| {
        let name = match ty.kind() {
            k if k == TYPE_NAME && ty.child_tokens().filter(|t| t.kind() == IDENT).count() == 1 => {
                ty.child_token(IDENT).map(tx0_syntax::SyntaxToken::text)
            }
            k if k == NAME => Some(ty.text()),
            _ => None,
        };
        name.and_then(|n| fields.iter().find(|(f, _)| *f == n)).map(|(_, f)| f.clone())
    };
    if let Some(name) = nil_struct(stmt) {
        let (name, ty) = name;
        return lookup(ty).map(|f| (name, f));
    }
    if stmt.kind() != SHORT_VAR_DECL {
        return None;
    }
    let lists: Vec<SyntaxNode<'a>> = stmt.children().filter(|c| c.kind() == EXPR_LIST).collect();
    let [names, values] = lists.as_slice() else { return None };
    let (Some(name), None) = (names.first_child(), names.children().nth(1)) else { return None };
    let (Some(value), None) = (values.first_child().map(unparen), values.children().nth(1)) else {
        return None;
    };
    let literal = if value.kind() == UNARY_EXPR && value.child_token(AMP).is_some() {
        value.first_child().map(unparen)?
    } else {
        value
    };
    if literal.kind() != COMPOSITE_LIT || name.kind() != NAME {
        return None;
    }
    let mut unset = lookup(literal.first_child()?)?;
    let elements: Vec<SyntaxNode<'a>> = literal.child(LITERAL_VALUE)?.children().collect();
    if elements.iter().any(|e| e.kind() != KEYED_ELEMENT) {
        return None;
    }
    for element in elements {
        if let Some(key) = element.first_child() {
            unset.retain(|f| *f != key.text());
        }
    }
    (!unset.is_empty()).then(|| (name.text(), unset))
}

/// The name and type of a struct variable that a `var` statement declares without a value.
fn nil_struct(stmt: SyntaxNode<'_>) -> Option<(&[u8], SyntaxNode<'_>)> {
    let decl = stmt.children().find(|c| c.kind() == VAR_DECL).or((stmt.kind() == VAR_DECL).then_some(stmt))?;
    let specs: Vec<_> = decl.children().filter(|c| c.kind() == VAR_SPEC).collect();
    let [spec] = specs[..] else { return None };
    let names: Vec<_> = spec.child_tokens().filter(|t| t.kind() == IDENT).collect();
    let [name] = names[..] else { return None };
    let children: Vec<_> = spec.children().collect();
    let [ty] = children[..] else { return None };
    (spec.child_token(tx0_go::kind::EQ).is_none()).then(|| (name.text(), ty))
}

/// The field whose map element a statement writes, as `f` in `x.f[k] = v`.
fn field_write<'a>(stmt: SyntaxNode<'a>, name: &[u8]) -> Option<&'a [u8]> {
    let target = match stmt.kind() {
        k if k == ASSIGN_STMT => stmt.first_child().and_then(tx0_syntax::SyntaxNode::first_child),
        k if k == INC_DEC_STMT => stmt.first_child(),
        _ => None,
    }?;
    let target = unparen(target);
    if target.kind() != INDEX_EXPR {
        return None;
    }
    let selector = target.first_child().map(unparen).filter(|s| s.kind() == SELECTOR_EXPR)?;
    let base = selector.first_child().map(unparen).filter(|b| b.kind() == NAME && b.text() == name)?;
    let _ = base;
    selector.child_token(IDENT).map(tx0_syntax::SyntaxToken::text)
}
