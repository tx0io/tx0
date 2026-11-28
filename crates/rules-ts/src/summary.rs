//! The summary of a JavaScript or TypeScript file for the rules of the second phase.
//!
//! Recorded are the module's imports (static, re-exports, `require` and `import()` with a
//! string, `import x = require(...)` and `declare module` augmentations) and its exports
//! (declarations with `export`, `export { ... }`, default exports, re-exports). The module
//! of a file is its path.
//!
//! A file whose exports cannot be listed from its syntax is marked: one that mentions
//! `exports` or `module.exports`, calls `define`, uses `export =`, is checked by Flow
//! (whose type syntax reads differently as JavaScript), or has syntax errors.

use tx0_project::summary::{ExportKind, ExprKind, MemberKind, NewMember, SuperKind, TypeKind, flag};
use tx0_project::{Builder, Family, NONE, Summary};
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    ARG_LIST, ARRAY_PATTERN, AS_KW, BINDING_ELEMENT, CALL_EXPR, CLASS_DECL, DECLARATOR, DEFAULT_KW,
    ENUM_DECL, EQ, EXPORT_ASSIGNMENT, EXPORT_DECL, EXPORT_KW, EXPORT_SPECIFIER, EXTERNAL_MODULE_REF, FROM_KW,
    FUNCTION_DECL, IMPORT_CALL, IMPORT_CLAUSE, IMPORT_DECL, IMPORT_EQUALS_DECL, IMPORT_SPECIFIER,
    INTERFACE_DECL, MEMBER_EXPR, MODULE_DECL, NAME, NAME_REF, NAMED_EXPORTS, NAMED_IMPORTS, NAMESPACE_EXPORT,
    NAMESPACE_IMPORT, OBJECT_PATTERN, STAR, STRING, TYPE_ALIAS_DECL, TYPE_KW, VAR_DECL,
};

use tx0_ts::kind::{
    ARROW_FUNCTION, AS_EXPR, ASYNC_KW, AWAIT_EXPR, BINARY_EXPR, CALL_SIGNATURE, CLASS_BODY, CONDITIONAL_EXPR,
    CONSTRUCT_SIGNATURE, CONSTRUCTOR, DOT3, EXTENDS_CLAUSE, FALSE_KW, FUNCTION_EXPR, GET_ACCESSOR,
    HERITAGE_TYPE, IF_STMT, IMPLEMENTS_CLAUSE, INDEX_SIGNATURE, LITERAL, METHOD, METHOD_SIGNATURE,
    NAME_TOKENS, NEW_EXPR, NUMBER, OBJECT_TYPE, PARAM, PARAM_LIST, PRIVATE_KW, PROPERTY_DECL,
    PROPERTY_SIGNATURE, PROTECTED_KW, PUBLIC_KW, QUESTION, QUESTION_DOT, READONLY_KW, SATISFIES_EXPR,
    SET_ACCESSOR, STATIC_BLOCK, STATIC_KW, TAGGED_TEMPLATE_EXPR, TEMPLATE_EXPR, TRUE_KW, TYPE_ANNOTATION,
    TYPE_ARGS, TYPE_PARAM, TYPE_PARAMS, WHILE_STMT,
};

use crate::scope::{BindingKind, ScopeKind, Scopes, Target};
use crate::syntax::{flow_file, string_value, unparen};

/// See the [module documentation](self).
pub(crate) fn summarize(cx: &Context<'_>) -> Summary {
    let path = cx.path();
    let mut b = Builder::new(Family::Ecma, path, cx.text());
    let tree = cx.tree();
    let mut flows = true;
    if !tree.errors().is_empty() {
        b.set_flags(flag::INCOMPLETE);
    }
    if is_test(path) {
        b.set_flags(flag::TEST_FILE);
        flows = false;
    }
    if path.ends_with(".d.ts") || path.ends_with(".d.mts") || path.ends_with(".d.cts") {
        b.set_flags(flag::DECLARATION_FILE);
        flows = false;
    }
    if flow_file(cx.text()) {
        b.set_flags(flag::OPEN_EXPORTS);
    }
    let script = [".js", ".jsx", ".mjs", ".cjs"].iter().any(|e| path.ends_with(e));
    if script {
        let range = tree.root().text_range();
        for name in comment_types(cx.text()) {
            let anchor = b.anchor(range.start, range.start, "");
            b.export(name, name, "", ExportKind::Local, flag::TYPE_ONLY, anchor);
        }
    }
    let root = tree.root();
    for stmt in root.children() {
        let k = stmt.kind();
        if k == IMPORT_DECL {
            import_decl(cx, &mut b, stmt);
        } else if k == IMPORT_EQUALS_DECL {
            import_equals(cx, &mut b, stmt);
        } else if k == EXPORT_DECL {
            export_decl(cx, &mut b, stmt);
        } else if k == EXPORT_ASSIGNMENT {
            let anchor = anchor(cx, &mut b, stmt);
            if stmt.child_token(EQ).is_some() {
                b.set_flags(flag::OPEN_EXPORTS);
            } else {
                b.export("default", "", "", ExportKind::Local, 0, anchor);
            }
        } else if exported(stmt) {
            declaration(cx, &mut b, stmt);
        } else if k == MODULE_DECL
            && let Some(spec) = stmt.child_token(STRING).and_then(|s| string_value(s.text()))
        {
            let anchor = anchor(cx, &mut b, stmt);
            b.import(&spec, "*", "", flag::AUGMENT, anchor);
        }
    }
    // Most files call neither, and searching the text is cheaper than looking at every call.
    if cx.text().contains("require") || cx.text().contains("define") {
        for call in cx.nodes_of(CALL_EXPR) {
            let callee = call.first_child();
            if callee.is_some_and(|c| c.kind() == NAME_REF && c.text() == b"require")
                && let Some(spec) = first_string_argument(call)
            {
                let anchor = anchor(cx, &mut b, call);
                b.import(&spec, "*", "", flag::REQUIRE, anchor);
            }
            if callee.is_some_and(|c| c.kind() == NAME_REF && c.text() == b"define") {
                b.set_flags(flag::OPEN_EXPORTS);
            }
        }
    }
    for call in cx.nodes_of(IMPORT_CALL) {
        if let Some(spec) = first_string_argument(call) {
            let anchor = anchor(cx, &mut b, call);
            b.import(&spec, "*", "", flag::DYNAMIC, anchor);
        }
    }
    // Both need a token `exports`, which most files do not have.
    let commonjs = cx.text().contains("exports")
        && (cx.nodes_of(NAME_REF).any(|n| n.text() == b"exports")
            || cx.nodes_of(MEMBER_EXPR).any(|m| {
                m.first_child().is_some_and(|o| o.kind() == NAME_REF && o.text() == b"module")
                    && m.last_token().is_some_and(|t| t.text() == b"exports")
            }));
    if commonjs {
        b.set_flags(flag::OPEN_EXPORTS);
    }
    if flows {
        crate::taint::add_flows(cx, &mut b);
    }
    if typescript(path) {
        declared_types(cx, &mut b);
        typed_uses(cx, &mut b);
    }
    b.finish()
}

/// Test sources, stories and mocks: their exports are read by tools, not by modules.
fn is_test(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    ["/test/", "/tests/", "/__tests__/", "/__mocks__/", "/spec/", "/fixtures/", "/__fixtures__/"]
        .iter()
        .any(|d| lower.contains(d) || lower.starts_with(&d[1..]))
        || [".test.", ".spec.", ".stories.", ".story."].iter().any(|m| lower.contains(m))
}

fn anchor(cx: &Context<'_>, b: &mut Builder, node: SyntaxNode<'_>) -> u32 {
    let range = node.text_range();
    b.anchor(range.start, range.end, &cx.symbol(node))
}

fn token_anchor(cx: &Context<'_>, b: &mut Builder, token: SyntaxToken<'_>, around: SyntaxNode<'_>) -> u32 {
    let range = token.text_range();
    b.anchor(range.start, range.end, &cx.symbol(around))
}

fn exported(stmt: SyntaxNode<'_>) -> bool {
    stmt.child_tokens().next().is_some_and(|t| t.kind() == EXPORT_KW)
}

fn first_string_argument(call: SyntaxNode<'_>) -> Option<String> {
    let args = call.child(ARG_LIST)?;
    let first = args.children().next()?;
    let token = first.first_token().filter(|t| t.kind() == STRING && first.tokens().count() == 1)?;
    string_value(token.text())
}

/// The text of a name token, or of a string used as a name.
fn word(token: SyntaxToken<'_>) -> String {
    if token.kind() == STRING {
        string_value(token.text()).unwrap_or_default()
    } else {
        String::from_utf8_lossy(token.text()).into_owned()
    }
}

fn import_decl(cx: &Context<'_>, b: &mut Builder, stmt: SyntaxNode<'_>) {
    let Some(spec) = stmt.child_token(STRING).and_then(|s| string_value(s.text())) else { return };
    let type_only = stmt.child_tokens().nth(1).is_some_and(|t| t.kind() == TYPE_KW);
    let decl_flags = if type_only { flag::TYPE_ONLY } else { 0 };
    let Some(clause) = stmt.child(IMPORT_CLAUSE) else {
        let anchor = anchor(cx, b, stmt);
        b.import(&spec, "", "", decl_flags, anchor);
        return;
    };
    for part in clause.children() {
        let k = part.kind();
        if k == NAME {
            let anchor = anchor(cx, b, part);
            let local = String::from_utf8_lossy(part.text()).into_owned();
            b.import(&spec, "default", &local, decl_flags, anchor);
        } else if k == NAMESPACE_IMPORT {
            let anchor = anchor(cx, b, part);
            let local =
                part.child(NAME).map(|n| String::from_utf8_lossy(n.text()).into_owned()).unwrap_or_default();
            b.import(&spec, "*", &local, decl_flags, anchor);
        } else if k == NAMED_IMPORTS {
            for specifier in part.children().filter(|s| s.kind() == IMPORT_SPECIFIER) {
                let Some(local) = specifier.child(NAME) else { continue };
                let local_text = String::from_utf8_lossy(local.text()).into_owned();
                let before: Vec<SyntaxToken<'_>> = specifier.child_tokens().collect();
                let (imported, modifier) = match before.as_slice() {
                    [] => (local_text.clone(), false),
                    [t] if t.kind() == TYPE_KW => (local_text.clone(), true),
                    [name, a] if a.kind() == AS_KW => (word(*name), false),
                    [t, name, a] if t.kind() == TYPE_KW && a.kind() == AS_KW => (word(*name), true),
                    _ => continue,
                };
                let flags = decl_flags | if modifier { flag::TYPE_ONLY } else { 0 };
                let anchor = anchor(cx, b, specifier);
                b.import(&spec, &imported, &local_text, flags, anchor);
            }
        }
    }
}

/// `import x = require("m")`, and `export import x = a.b`, which exports an alias.
fn import_equals(cx: &Context<'_>, b: &mut Builder, stmt: SyntaxNode<'_>) {
    let local = stmt.child(NAME).map(|n| String::from_utf8_lossy(n.text()).into_owned()).unwrap_or_default();
    let anchor = anchor(cx, b, stmt);
    if let Some(spec) = stmt
        .child(EXTERNAL_MODULE_REF)
        .and_then(|r| r.child_token(STRING))
        .and_then(|s| string_value(s.text()))
    {
        b.import(&spec, "*", &local, flag::REQUIRE, anchor);
    }
    if exported(stmt) {
        b.export(&local, &local, "", ExportKind::Local, 0, anchor);
    }
}

/// The types a script declares in comments with `@typedef` or `@callback`, which TypeScript
/// exports from a JavaScript module.
fn comment_types(text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    for tag in ["@typedef", "@callback"] {
        for (at, _) in text.match_indices(tag) {
            let mut rest = text[at + tag.len()..].trim_start_matches([' ', '\t']);
            if rest.starts_with('{') {
                let mut depth = 0usize;
                let mut end = rest.len();
                for (i, c) in rest.char_indices() {
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = i + 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                rest = rest[end..].trim_start_matches([' ', '\t', '\n', '\r', '*']);
            }
            let name: &str = &rest
                [..rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len())];
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names
}

fn export_decl(cx: &Context<'_>, b: &mut Builder, stmt: SyntaxNode<'_>) {
    let from = stmt.child_token(FROM_KW).is_some();
    let spec = if from { stmt.child_token(STRING).and_then(|s| string_value(s.text())) } else { None };
    if from && spec.is_none() {
        return;
    }
    let spec = spec.unwrap_or_default();
    let type_only = stmt.child_tokens().nth(1).is_some_and(|t| t.kind() == TYPE_KW);
    let decl_flags = if type_only { flag::TYPE_ONLY } else { 0 };
    if stmt.child_token(STAR).is_some() {
        let anchor = anchor(cx, b, stmt);
        b.import(&spec, "*", "", decl_flags | flag::REEXPORT, anchor);
        match stmt.child(NAMESPACE_EXPORT).and_then(SyntaxNode::last_token) {
            Some(name) => b.export(&word(name), "", &spec, ExportKind::Namespace, decl_flags, anchor),
            None => b.export("", "", &spec, ExportKind::ReexportAll, decl_flags, anchor),
        }
        return;
    }
    let Some(named) = stmt.child(NAMED_EXPORTS) else { return };
    for specifier in named.children().filter(|s| s.kind() == EXPORT_SPECIFIER) {
        let tokens: Vec<SyntaxToken<'_>> = specifier.child_tokens().collect();
        let (original, name, modifier) = match tokens.as_slice() {
            [only] => (*only, *only, false),
            [modifier, only] if modifier.kind() == TYPE_KW => (*only, *only, true),
            [original, keyword, alias] if keyword.kind() == AS_KW => (*original, *alias, false),
            [modifier, original, keyword, alias] if modifier.kind() == TYPE_KW && keyword.kind() == AS_KW => {
                (*original, *alias, true)
            }
            _ => continue,
        };
        let flags = decl_flags | if modifier { flag::TYPE_ONLY } else { 0 };
        let anchor = token_anchor(cx, b, name, specifier);
        let (original, name) = (word(original), word(name));
        if from {
            b.import(&spec, &original, &name, flags | flag::REEXPORT, anchor);
            b.export(&name, &original, &spec, ExportKind::Reexport, flags, anchor);
        } else {
            b.export(&name, &original, "", ExportKind::Local, flags, anchor);
        }
    }
}

/// A declaration with an `export` modifier.
fn declaration(cx: &Context<'_>, b: &mut Builder, stmt: SyntaxNode<'_>) {
    let k = stmt.kind();
    let is_default = stmt
        .child_tokens()
        .take_while(|t| t.kind() != tx0_ts::kind::FUNCTION_KW)
        .any(|t| t.kind() == DEFAULT_KW);
    let types = [INTERFACE_DECL, TYPE_ALIAS_DECL];
    let flags = if types.contains(&k) { flag::TYPE_ONLY } else { 0 };
    if is_default {
        let anchor = anchor(cx, b, stmt.child(NAME).unwrap_or(stmt));
        b.export("default", "", "", ExportKind::Local, flags, anchor);
        return;
    }
    if [FUNCTION_DECL, CLASS_DECL, INTERFACE_DECL, TYPE_ALIAS_DECL, ENUM_DECL, MODULE_DECL].contains(&k) {
        if let Some(name) = stmt.child(NAME) {
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let anchor = anchor(cx, b, name);
            b.export(&text, &text, "", ExportKind::Local, flags, anchor);
        }
        return;
    }
    if k == VAR_DECL {
        for declarator in stmt.children().filter(|d| d.kind() == DECLARATOR) {
            let Some(binding) = declarator.first_child() else { continue };
            let names: Vec<SyntaxNode<'_>> = std::iter::once(binding)
                .chain(binding.descendants())
                .filter(|n| n.kind() == NAME)
                .filter(|n| {
                    n.parent().is_some_and(|p| {
                        [DECLARATOR, BINDING_ELEMENT, OBJECT_PATTERN, ARRAY_PATTERN].contains(&p.kind())
                    })
                })
                .collect();
            for name in names {
                let text = String::from_utf8_lossy(name.text()).into_owned();
                let anchor = anchor(cx, b, name);
                b.export(&text, &text, "", ExportKind::Local, 0, anchor);
            }
        }
    }
}

/// The kinds of the uses a TypeScript summary records for the rules of the second phase,
/// see [`tx0_project::summary::Use`].
pub(crate) mod uses {
    /// `await x`: the expression of `x`.
    pub(crate) const AWAIT: u32 = 1;
    /// `a.m()` without `?.`, where nothing else in the function mentions `a.m`: the
    /// expression of `a`, with the name `m`.
    pub(crate) const UNCHECKED_CALL: u32 = 2;
    /// `a === b`, `a !== b`, `a == b` or `a != b`: the expressions of both sides.
    pub(crate) const COMPARE: u32 = 3;
    /// A value turned into a string by a template or by `+` with a string: its expression.
    pub(crate) const STRINGIFY: u32 = 4;
}

/// Whether the file is TypeScript, whose annotations declare types.
fn typescript(path: &str) -> bool {
    [".ts", ".tsx", ".mts", ".cts"].iter().any(|e| path.ends_with(e))
}

/// The text of the type a node annotates, if it has an annotation.
fn annotation(node: SyntaxNode<'_>) -> Option<String> {
    let ann = node.child(TYPE_ANNOTATION)?;
    let ty = ann.children().last()?;
    Some(String::from_utf8_lossy(ty.text()).into_owned())
}

fn type_params_of(node: SyntaxNode<'_>) -> String {
    node.child(TYPE_PARAMS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|p| p.kind() == TYPE_PARAM)
        .filter_map(|p| p.child(NAME))
        .map(|n| String::from_utf8_lossy(n.text()).into_owned())
        .collect::<Vec<_>>()
        .join(",")
}

fn is_async(node: SyntaxNode<'_>) -> bool {
    node.child_tokens().any(|t| t.kind() == ASYNC_KW)
}

/// The name of a property or method, if it is a plain name or a string.
fn member_name(node: SyntaxNode<'_>) -> Option<String> {
    let t = node.child_tokens().find(|t| NAME_TOKENS.contains(t.kind()) || t.kind() == STRING)?;
    // Modifiers come first as keyword tokens; the name is the last of the leading tokens
    // before `?`, `(`, `:` or the end.
    let mut name = None;
    for tok in node.child_tokens() {
        let k = tok.kind();
        if NAME_TOKENS.contains(k) || k == STRING {
            name = Some(tok);
        } else {
            break;
        }
    }
    let tok = name.unwrap_or(t);
    let text = word(tok);
    (!text.is_empty()).then_some(text)
}

/// Declarations of the module's top level with their declared types: interfaces, classes,
/// type aliases and enums with their members, and functions and variables with types.
#[allow(clippy::too_many_lines, reason = "one branch per kind of declaration")]
fn declared_types(cx: &Context<'_>, b: &mut Builder) {
    let root = cx.tree().root();
    for stmt in root.children() {
        let stmt_kind = stmt.kind();
        if stmt_kind == INTERFACE_DECL || stmt_kind == CLASS_DECL {
            let Some(name) = stmt.child(NAME) else { continue };
            let name = String::from_utf8_lossy(name.text()).into_owned();
            let kind = if stmt_kind == INTERFACE_DECL { TypeKind::Interface } else { TypeKind::Class };
            let at = anchor(cx, b, stmt.child(NAME).unwrap_or(stmt));
            let t = b.type_decl(&name, NONE, kind, 0, at);
            let tparams = type_params_of(stmt);
            if !tparams.is_empty() {
                b.type_params(t, &tparams);
            }
            for clause in
                stmt.children().filter(|c| c.kind() == EXTENDS_CLAUSE || c.kind() == IMPLEMENTS_CLAUSE)
            {
                let super_kind = if clause.kind() == EXTENDS_CLAUSE && stmt_kind == CLASS_DECL {
                    SuperKind::Extends
                } else {
                    SuperKind::Implements
                };
                for h in clause.children().filter(|h| h.kind() == HERITAGE_TYPE) {
                    let Some(e) = h.first_child() else { continue };
                    let text = String::from_utf8_lossy(e.text()).into_owned();
                    b.supertype(t, &text, super_kind);
                }
            }
            let body =
                if stmt_kind == INTERFACE_DECL { stmt.child(OBJECT_TYPE) } else { stmt.child(CLASS_BODY) };
            let Some(body) = body else { continue };
            for m in body.children() {
                let mk = m.kind();
                if mk == PROPERTY_SIGNATURE || mk == PROPERTY_DECL {
                    let Some(n) = member_name(m) else { continue };
                    let ty = annotation(m).unwrap_or_default();
                    let optional = m.child_token(QUESTION).is_some();
                    let at = anchor(cx, b, m);
                    let flags = if optional { flag::OPTIONAL } else { 0 } | modifier_flags(m);
                    b.member(
                        t,
                        &NewMember {
                            name: &n,
                            kind: MemberKind::Field,
                            flags,
                            ty: &ty,
                            params: Vec::new(),
                            anchor: at,
                            generic: "",
                        },
                    );
                } else if mk == METHOD_SIGNATURE || mk == METHOD {
                    let Some(n) = member_name(m) else { continue };
                    let ty = match annotation(m) {
                        Some(t) => t,
                        None if is_async(m) => "Promise<unknown>".to_owned(),
                        None => String::new(),
                    };
                    let optional = m.child_token(QUESTION).is_some();
                    let at = anchor(cx, b, m);
                    let flags = if optional { flag::OPTIONAL } else { 0 } | modifier_flags(m);
                    b.member(
                        t,
                        &NewMember {
                            name: &n,
                            kind: MemberKind::Method,
                            flags,
                            ty: &ty,
                            params: Vec::new(),
                            anchor: at,
                            generic: "",
                        },
                    );
                } else if mk == CONSTRUCTOR {
                    // Parameters with an accessibility or `readonly` modifier are properties.
                    for p in m
                        .child(PARAM_LIST)
                        .into_iter()
                        .flat_map(SyntaxNode::children)
                        .filter(|p| p.kind() == PARAM)
                    {
                        let property = p
                            .child_tokens()
                            .any(|t| [PUBLIC_KW, PRIVATE_KW, PROTECTED_KW, READONLY_KW].contains(&t.kind()));
                        let Some(n) = p.child(NAME) else { continue };
                        if !property {
                            continue;
                        }
                        let n = String::from_utf8_lossy(n.text()).into_owned();
                        let ty = annotation(p).unwrap_or_default();
                        let at = anchor(cx, b, p);
                        let optional = p.child_token(QUESTION).is_some();
                        let flags = if optional { flag::OPTIONAL } else { 0 } | modifier_flags(p);
                        b.member(
                            t,
                            &NewMember {
                                name: &n,
                                kind: MemberKind::Field,
                                flags,
                                ty: &ty,
                                params: Vec::new(),
                                anchor: at,
                                generic: "",
                            },
                        );
                    }
                } else if mk == INDEX_SIGNATURE
                    || mk == CALL_SIGNATURE
                    || mk == CONSTRUCT_SIGNATURE
                    || mk == GET_ACCESSOR
                    || mk == SET_ACCESSOR
                    || mk == STATIC_BLOCK
                {
                    if mk == GET_ACCESSOR || mk == SET_ACCESSOR {
                        if let Some(n) = member_name(m) {
                            let ty = annotation(m).unwrap_or_default();
                            let at = anchor(cx, b, m);
                            b.member(
                                t,
                                &NewMember {
                                    name: &n,
                                    kind: MemberKind::Field,
                                    flags: modifier_flags(m),
                                    ty: &ty,
                                    params: Vec::new(),
                                    anchor: at,
                                    generic: "",
                                },
                            );
                        }
                        continue;
                    }
                    if mk != STATIC_BLOCK {
                        b.add_type_flags(t, flag::GENERATED_MEMBERS);
                    }
                }
            }
        } else if stmt_kind == TYPE_ALIAS_DECL {
            let Some(name) = stmt.child(NAME) else { continue };
            let name = String::from_utf8_lossy(name.text()).into_owned();
            let at = anchor(cx, b, stmt.child(NAME).unwrap_or(stmt));
            let t = b.type_decl(&name, NONE, TypeKind::Alias, 0, at);
            let tparams = type_params_of(stmt);
            if !tparams.is_empty() {
                b.type_params(t, &tparams);
            }
            // The aliased type is the last child after `=`.
            let rhs = stmt.children().filter(|c| c.kind() != TYPE_PARAMS && c.kind() != NAME).last();
            let ty = rhs.map(|r| String::from_utf8_lossy(r.text()).into_owned()).unwrap_or_default();
            b.member(
                t,
                &NewMember {
                    name: "",
                    kind: MemberKind::Variable,
                    flags: 0,
                    ty: &ty,
                    params: Vec::new(),
                    anchor: at,
                    generic: "",
                },
            );
        } else if stmt_kind == ENUM_DECL {
            let Some(name) = stmt.child(NAME) else { continue };
            let name = String::from_utf8_lossy(name.text()).into_owned();
            let at = anchor(cx, b, stmt.child(NAME).unwrap_or(stmt));
            b.type_decl(&name, NONE, TypeKind::Enum, 0, at);
        } else if stmt_kind == FUNCTION_DECL {
            let Some(name) = stmt.child(NAME) else { continue };
            let name = String::from_utf8_lossy(name.text()).into_owned();
            let ty = match annotation(stmt) {
                Some(t) => t,
                None if is_async(stmt) => "Promise<unknown>".to_owned(),
                None => String::new(),
            };
            let at = anchor(cx, b, stmt.child(NAME).unwrap_or(stmt));
            b.member(
                NONE,
                &NewMember {
                    name: &name,
                    kind: MemberKind::Function,
                    flags: 0,
                    ty: &ty,
                    params: Vec::new(),
                    anchor: at,
                    generic: "",
                },
            );
        } else if stmt_kind == VAR_DECL {
            for d in stmt.children().filter(|d| d.kind() == DECLARATOR) {
                let Some(n) = d.first_child().filter(|n| n.kind() == NAME) else { continue };
                let Some(ty) = annotation(d) else { continue };
                let n = String::from_utf8_lossy(n.text()).into_owned();
                let at = anchor(cx, b, d);
                b.member(
                    NONE,
                    &NewMember {
                        name: &n,
                        kind: MemberKind::Variable,
                        flags: 0,
                        ty: &ty,
                        params: Vec::new(),
                        anchor: at,
                        generic: "",
                    },
                );
            }
        }
    }
}

fn modifier_flags(node: SyntaxNode<'_>) -> u32 {
    let mut flags = 0;
    for t in node.child_tokens() {
        flags |= match t.kind() {
            k if k == PRIVATE_KW => flag::PRIVATE,
            k if k == PROTECTED_KW => flag::PROTECTED,
            k if k == PUBLIC_KW => flag::PUBLIC,
            k if k == STATIC_KW => flag::STATIC,
            _ => 0,
        };
    }
    flags
}

/// The uses of declared types in bodies, see [`uses`].
fn typed_uses(cx: &Context<'_>, b: &mut Builder) {
    if !typescript(cx.path()) {
        return;
    }
    let scopes = Scopes::of(cx);
    for expr in cx.nodes_of(AWAIT_EXPR) {
        let Some(operand) = expr.first_child().map(unparen) else { continue };
        if ![NAME_REF, MEMBER_EXPR, CALL_EXPR, NEW_EXPR].contains(&operand.kind()) {
            continue;
        }
        let e = expr_of(cx, b, &scopes, operand, 0);
        if is_unknown(b, e) {
            continue;
        }
        let a = anchor(cx, b, expr);
        b.use_of(uses::AWAIT, NONE, "", &[e], a);
    }
    let mut callee_facts = None;
    for call in cx.nodes_of(CALL_EXPR) {
        if call.child_token(QUESTION_DOT).is_some() {
            continue;
        }
        let Some(callee) = call.first_child().filter(|c| c.kind() == MEMBER_EXPR) else { continue };
        if callee.child_token(QUESTION_DOT).is_some() {
            continue;
        }
        let (Some(object), Some(name)) = (callee.first_child(), callee.last_token()) else { continue };
        if !NAME_TOKENS.contains(name.kind()) {
            continue;
        }
        let facts = callee_facts.get_or_insert_with(|| call_facts(cx));
        if !mentioned_only_in_calls(facts, callee, object) {
            continue;
        }
        let e = expr_of(cx, b, &scopes, object, 0);
        if is_unknown(b, e) {
            continue;
        }
        let a = anchor(cx, b, callee);
        b.use_of(uses::UNCHECKED_CALL, NONE, &word(name), &[e], a);
    }
    for bin in cx.nodes_of(BINARY_EXPR) {
        let mut ops = bin.child_tokens();
        let (Some(token), None) = (ops.next(), ops.next()) else { continue };
        let Ok(op) = std::str::from_utf8(token.text()) else { continue };
        let (Some(lhs), Some(rhs)) = (bin.first_child(), bin.children().last()) else { continue };
        if matches!(op, "===" | "!==" | "==" | "!=") {
            let left = expr_of(cx, b, &scopes, lhs, 0);
            let right = expr_of(cx, b, &scopes, rhs, 0);
            if is_unknown(b, left) || is_unknown(b, right) {
                continue;
            }
            let a = anchor(cx, b, bin);
            b.use_of(uses::COMPARE, NONE, op, &[left, right], a);
        } else if op == "+" {
            let string = |n: SyntaxNode<'_>| {
                n.kind() == TEMPLATE_EXPR
                    || (n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == STRING))
            };
            let other = if string(lhs) {
                rhs
            } else if string(rhs) {
                lhs
            } else {
                continue;
            };
            let e = expr_of(cx, b, &scopes, other, 0);
            if is_unknown(b, e) {
                continue;
            }
            let a = anchor(cx, b, other);
            b.use_of(uses::STRINGIFY, NONE, "", &[e], a);
        }
    }
    for template in cx.nodes_of(TEMPLATE_EXPR) {
        if template.parent().is_some_and(|p| p.kind() == TAGGED_TEMPLATE_EXPR) {
            continue;
        }
        for sub in template.children() {
            let e = expr_of(cx, b, &scopes, sub, 0);
            if is_unknown(b, e) {
                continue;
            }
            let a = anchor(cx, b, sub);
            b.use_of(uses::STRINGIFY, NONE, "", &[e], a);
        }
    }
}

fn is_unknown(b: &Builder, e: u32) -> bool {
    b.expr_kind(e).is_none_or(|k| k == ExprKind::Unknown)
}

/// What the uses of optional members need to know about a file, gathered in one pass: for
/// each function (and the module outside functions, as `u32::MAX`) and each property access
/// text in it, whether every mention is the callee of a call; and the names and property
/// accesses that conditions in the function test, as a type guard such as `if (isX(p))` or
/// `isX(p) && p.run()` does before it narrows `p`.
#[derive(Default)]
struct CallFacts<'t> {
    callee_only: std::collections::HashMap<(u32, &'t [u8]), bool>,
    tested: std::collections::HashSet<(u32, &'t [u8])>,
}

const FUNCTIONS: [tx0_syntax::SyntaxKind; 5] =
    [FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION, METHOD, CONSTRUCTOR];

/// The functions around a node, innermost first, by start offset, then the module.
fn scopes_around(node: SyntaxNode<'_>) -> impl Iterator<Item = u32> + '_ {
    node.ancestors()
        .filter(|a| FUNCTIONS.contains(&a.kind()))
        .map(|a| a.text_range().start)
        .chain(std::iter::once(u32::MAX))
}

fn call_facts<'t>(cx: &Context<'t>) -> CallFacts<'t> {
    let mut out = CallFacts::default();
    for m in cx.nodes_of(MEMBER_EXPR) {
        let called = m.parent().is_some_and(|p| p.kind() == CALL_EXPR && p.first_child() == Some(m));
        let text = m.text();
        for scope in scopes_around(m) {
            *out.callee_only.entry((scope, text)).or_insert(true) &= called;
        }
    }
    let mut conditions = Vec::new();
    for kind in [IF_STMT, WHILE_STMT, CONDITIONAL_EXPR] {
        conditions.extend(cx.nodes_of(kind).filter_map(SyntaxNode::first_child));
    }
    for bin in cx.nodes_of(BINARY_EXPR) {
        let logical = bin.child_tokens().any(|t| matches!(t.text(), b"&&" | b"||"));
        if logical && let Some(left) = bin.first_child() {
            conditions.push(left);
        }
    }
    for condition in conditions {
        let scope = scopes_around(condition).next().unwrap_or(u32::MAX);
        for d in condition.descendants().filter(|d| d.kind() == NAME_REF || d.kind() == MEMBER_EXPR) {
            out.tested.insert((scope, d.text()));
        }
    }
    out
}

/// Whether the call of the property access `callee` stands on its own in its innermost
/// function: every mention of the access is a call, as a test such as `if (handler.onClose)`
/// mentions it once more, and no condition in it or a function around it tests the object, as
/// a type guard does.
fn mentioned_only_in_calls(facts: &CallFacts<'_>, callee: SyntaxNode<'_>, object: SyntaxNode<'_>) -> bool {
    let scope = scopes_around(callee).next().unwrap_or(u32::MAX);
    facts.callee_only.get(&(scope, callee.text())).copied().unwrap_or(true)
        && !scopes_around(callee).any(|s| facts.tested.contains(&(s, object.text())))
}

/// An expression in the form the second phase types it, see [`ExprKind`]: names that
/// resolve to a declared variable, parameter, import or top-level declaration, property
/// accesses, calls and instance creations, and literals.
fn expr_of(cx: &Context<'_>, b: &mut Builder, scopes: &Scopes<'_>, node: SyntaxNode<'_>, depth: u32) -> u32 {
    let node = unparen(node);
    let unknown = |b: &mut Builder| b.expr(ExprKind::Unknown, NONE, NONE, "", &[]);
    if depth > 12 || !typescript(cx.path()) {
        return unknown(b);
    }
    let k = node.kind();
    if k == NAME_REF {
        return name_expr(cx, b, scopes, node, depth);
    }
    if k == MEMBER_EXPR {
        let (Some(object), Some(name)) = (node.first_child(), node.last_token()) else { return unknown(b) };
        if !NAME_TOKENS.contains(name.kind()) {
            return unknown(b);
        }
        let a = expr_of(cx, b, scopes, object, depth + 1);
        if is_unknown(b, a) {
            return a;
        }
        return b.expr(ExprKind::Field, NONE, a, &word(name), &[]);
    }
    if k == CALL_EXPR {
        let Some(callee) = node.first_child() else { return unknown(b) };
        if callee.kind() == MEMBER_EXPR {
            let (Some(object), Some(name)) = (callee.first_child(), callee.last_token()) else {
                return unknown(b);
            };
            let a = expr_of(cx, b, scopes, object, depth + 1);
            if is_unknown(b, a) {
                return a;
            }
            return b.expr(ExprKind::Call, NONE, a, &word(name), &[]);
        }
        if callee.kind() == NAME_REF && top_level_or_import(scopes, callee) {
            let name = String::from_utf8_lossy(callee.text()).into_owned();
            return b.expr(ExprKind::Call, NONE, NONE, &name, &[]);
        }
        return unknown(b);
    }
    if k == NEW_EXPR {
        let callee = node.first_child();
        if let Some(c) = callee.filter(|c| c.kind() == NAME_REF && top_level_or_import(scopes, *c))
            && node.child(TYPE_ARGS).is_none()
        {
            let name = String::from_utf8_lossy(c.text()).into_owned();
            return b.expr(ExprKind::New, NONE, NONE, &name, &[]);
        }
        return unknown(b);
    }
    if k == AS_EXPR || k == SATISFIES_EXPR {
        if k == AS_EXPR
            && let Some(ty) = node.children().last()
        {
            let text = String::from_utf8_lossy(ty.text()).into_owned();
            return b.expr(ExprKind::Typed, NONE, NONE, &text, &[]);
        }
        return unknown(b);
    }
    if k == TEMPLATE_EXPR {
        return b.expr(ExprKind::Typed, NONE, NONE, "string", &[]);
    }
    if k == LITERAL {
        let ty = match node.first_token().map(tx0_syntax::SyntaxToken::kind) {
            Some(t) if t == STRING => "string",
            Some(t) if t == NUMBER => "number",
            Some(t) if t == TRUE_KW || t == FALSE_KW => "boolean",
            _ => return unknown(b),
        };
        return b.expr(ExprKind::Typed, NONE, NONE, ty, &[]);
    }
    unknown(b)
}

fn top_level_or_import(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    match scopes.resolve(name) {
        Target::Variable(v) => {
            v.scope.kind == ScopeKind::File
                && scopes.bindings(v).all(|bd| {
                    matches!(
                        bd.kind,
                        BindingKind::Import
                            | BindingKind::Function
                            | BindingKind::Class
                            | BindingKind::Const
                            | BindingKind::Let
                            | BindingKind::Var
                    )
                })
        }
        _ => false,
    }
}

fn name_expr(
    cx: &Context<'_>,
    b: &mut Builder,
    scopes: &Scopes<'_>,
    node: SyntaxNode<'_>,
    depth: u32,
) -> u32 {
    let unknown = |b: &mut Builder| b.expr(ExprKind::Unknown, NONE, NONE, "", &[]);
    let Target::Variable(v) = scopes.resolve(node) else { return unknown(b) };
    let bindings: Vec<_> = scopes.bindings(v).collect();
    let [binding] = bindings.as_slice() else { return unknown(b) };
    let name = String::from_utf8_lossy(node.text()).into_owned();
    match binding.kind {
        BindingKind::Import => b.expr(ExprKind::Name, NONE, NONE, &name, &[]),
        BindingKind::Parameter => {
            let decl = binding.node;
            if decl.kind() != PARAM || decl.first_child().is_some_and(|c| c.kind() != NAME) {
                return unknown(b);
            }
            if decl.child_tokens().any(|t| t.kind() == DOT3) {
                return unknown(b);
            }
            match annotation(decl) {
                Some(ty) if decl.child_token(QUESTION).is_some() => {
                    b.expr(ExprKind::Typed, NONE, NONE, &format!("{ty} | undefined"), &[])
                }
                Some(ty) => b.expr(ExprKind::Typed, NONE, NONE, &ty, &[]),
                None => unknown(b),
            }
        }
        BindingKind::Let | BindingKind::Const | BindingKind::Var => {
            let decl = binding.node;
            if decl.kind() != DECLARATOR || decl.first_child().is_some_and(|c| c.kind() != NAME) {
                return unknown(b);
            }
            if let Some(ty) = annotation(decl) {
                return b.expr(ExprKind::Typed, NONE, NONE, &ty, &[]);
            }
            // A `const` without annotation has the type of its initializer.
            if binding.kind != BindingKind::Const {
                return unknown(b);
            }
            let Some(init) =
                decl.children().filter(|c| c.kind() != NAME && c.kind() != TYPE_ANNOTATION).last()
            else {
                return unknown(b);
            };
            let init = unparen(init);
            if init.kind() == AWAIT_EXPR {
                return unknown(b);
            }
            expr_of(cx, b, scopes, init, depth + 1)
        }
        BindingKind::Function if v.scope.kind == ScopeKind::File => {
            b.expr(ExprKind::Name, NONE, NONE, &name, &[])
        }
        _ => unknown(b),
    }
}
