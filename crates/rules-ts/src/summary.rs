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

use tx0_project::summary::{ExportKind, flag};
use tx0_project::{Builder, Family, Summary};
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    ARG_LIST, ARRAY_PATTERN, AS_KW, BINDING_ELEMENT, CALL_EXPR, CLASS_DECL, DECLARATOR, DEFAULT_KW,
    ENUM_DECL, EQ, EXPORT_ASSIGNMENT, EXPORT_DECL, EXPORT_KW, EXPORT_SPECIFIER, EXTERNAL_MODULE_REF, FROM_KW,
    FUNCTION_DECL, IMPORT_CALL, IMPORT_CLAUSE, IMPORT_DECL, IMPORT_EQUALS_DECL, IMPORT_SPECIFIER,
    INTERFACE_DECL, MEMBER_EXPR, MODULE_DECL, NAME, NAME_REF, NAMED_EXPORTS, NAMED_IMPORTS, NAMESPACE_EXPORT,
    NAMESPACE_IMPORT, OBJECT_PATTERN, STAR, STRING, TYPE_ALIAS_DECL, TYPE_KW, VAR_DECL,
};

use crate::syntax::{flow_file, string_value};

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
