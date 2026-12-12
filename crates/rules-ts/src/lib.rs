//! The JavaScript and TypeScript language pack: parsing, symbols and rules.
//!
//! The rules here look at the syntax of one file and at what its names refer to, as
//! [`scope`] resolves them. Each one is precise enough to be right without knowing types:
//! when a case can only be decided with types, or with other files, the rule stays silent.
//!
//! The same text can parse differently as JavaScript, TypeScript and TypeScript with JSX,
//! so there is one pack for each, chosen by the extension of a file, and all three share
//! their rules.

use tx0_rule::LanguagePack;
use tx0_syntax::{Language, SyntaxNode, SyntaxToken, SyntaxTree};
use tx0_ts::Dialect;
use tx0_ts::kind::{
    ARROW_FUNCTION, CLASS_BODY, CLASS_DECL, CLASS_EXPR, COMPUTED_NAME, CONST_KW, CONSTRUCTOR, DECLARATOR,
    ENUM_DECL, FUNCTION_DECL, FUNCTION_EXPR, GET_ACCESSOR, INTERFACE_DECL, METHOD, MODULE_BLOCK, MODULE_DECL,
    NAME, OBJECT_EXPR, PROPERTY, PROPERTY_DECL, SET_ACCESSOR, SOURCE_FILE, STRING, VAR_DECL,
};

mod fixed;
mod jsx;
mod lower;
mod regex;
mod rules;
pub mod scope;
mod sfc;
mod summary;
mod syntax;
mod taint;
mod version;

pub use rules::all as rules;

/// The packs for JavaScript, TypeScript, TypeScript with JSX and the script blocks of Vue
/// single-file components, with all their rules.
#[must_use]
pub fn packs() -> Vec<LanguagePack> {
    let mut packs: Vec<LanguagePack> =
        [Dialect::JAVASCRIPT, Dialect::TYPESCRIPT, Dialect::TSX].into_iter().map(pack).collect();
    packs.push(vue_pack());
    packs
}

/// The pack for Vue single-file components: their script blocks, read as the language
/// their `lang` attribute names (see [`sfc`]), with the rules that do not need to see the
/// template.
#[must_use]
pub fn vue_pack() -> LanguagePack {
    LanguagePack {
        language: &tx0_ts::VUE,
        extensions: &["vue"],
        parse: parse_vue,
        comments: tx0_rule::comments::C_LIKE,
        rules: tx0_rule::Rules::lazy(rules::for_components),
        ..pack(Dialect::TYPESCRIPT)
    }
}

/// The pack for the files of a dialect, with all rules. Declaration files are parsed as
/// TypeScript, whose grammar they share.
#[must_use]
pub fn pack(dialect: Dialect) -> LanguagePack {
    let (language, extensions, parse): (&'static Language, &'static [&'static str], Parse) =
        match (dialect.typescript, dialect.jsx) {
            (false, _) => (&tx0_ts::JAVASCRIPT, &["js", "mjs", "cjs", "jsx"], parse_javascript),
            (true, false) => (&tx0_ts::TYPESCRIPT, &["ts", "mts", "cts"], parse_typescript),
            (true, true) => (&tx0_ts::TSX, &["tsx"], parse_tsx),
        };
    // JavaScript is always parsed with JSX.
    let comments =
        if dialect.typescript && !dialect.jsx { tx0_rule::comments::C_LIKE } else { tx0_rule::comments::JSX };
    LanguagePack {
        language,
        extensions,
        parse,
        symbol,
        symbol_path: Some(SYMBOL),
        comments,
        skips,
        tests,
        generated: not_source,
        imports: None,
        rules: tx0_rule::Rules::lazy(rules::all),
        summarize: Some(summary::summarize),
        recognizes: None,
        templated: None,
    }
}

/// Test sources, stories and mocks: their exports are read by tools, not by modules.
fn tests(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    ["/test/", "/tests/", "/__tests__/", "/__mocks__/", "/spec/", "/fixtures/", "/__fixtures__/"]
        .iter()
        .any(|d| lower.contains(d) || lower.starts_with(&d[1..]))
        || [".test.", ".spec.", ".stories.", ".story."].iter().any(|m| lower.contains(m))
}

type Parse = fn(&[u8]) -> SyntaxTree;

/// JavaScript, with Flow annotations in files with a `@flow` pragma.
fn parse_javascript(text: &[u8]) -> SyntaxTree {
    let dialect = if tx0_ts::flow_pragma(text) { Dialect::FLOW } else { Dialect::JAVASCRIPT };
    tx0_ts::parse(text, dialect)
}

fn parse_typescript(text: &[u8]) -> SyntaxTree {
    tx0_ts::parse(text, Dialect::TYPESCRIPT)
}

fn parse_tsx(text: &[u8]) -> SyntaxTree {
    tx0_ts::parse(text, Dialect::TSX)
}

fn parse_vue(text: &[u8]) -> SyntaxTree {
    let scripts = sfc::scripts(text);
    tx0_ts::parse(&sfc::masked(text, &scripts.blocks), scripts.dialect)
}

/// The pack of a dialect with only the given rules, for tests.
#[must_use]
pub fn pack_with(dialect: Dialect, rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack { rules: rules.into(), ..pack(dialect) }
}

/// The names of the declarations around a node, outermost first, joined with dots:
/// `Class.method`, `function.helper`, `namespace.function`, and an empty path at the top
/// level. Functions and classes count, also when they are the value of a variable or
/// property, and so do class members, object literal methods and constants declared at the
/// top level of a file or namespace.
pub(crate) fn symbol(node: SyntaxNode<'_>) -> String {
    SYMBOL.of(node)
}

/// The symbol of [`symbol`] as a path, for findings to share its walks.
const SYMBOL: tx0_rule::SymbolPath = tx0_rule::SymbolPath { name: declared_name, separator: "." };

/// The name a node contributes to a symbol path, if any.
fn declared_name(node: SyntaxNode<'_>) -> Option<String> {
    let kind = node.kind();
    if [FUNCTION_DECL, CLASS_DECL, INTERFACE_DECL, ENUM_DECL, FUNCTION_EXPR, CLASS_EXPR].contains(&kind) {
        let name = node.child(NAME).map(|n| lossy(n.text()));
        let anonymous = || (kind == FUNCTION_DECL || kind == CLASS_DECL).then(|| "default".to_owned());
        return name.or_else(anonymous);
    }
    if kind == MODULE_DECL {
        let parts: Vec<String> =
            node.children().filter(|n| n.kind() == NAME).map(|n| lossy(n.text())).collect();
        return (!parts.is_empty()).then(|| parts.join("."));
    }
    if [METHOD, GET_ACCESSOR, SET_ACCESSOR, CONSTRUCTOR, PROPERTY_DECL].contains(&kind) {
        let owner = node.parent()?.kind();
        if owner != CLASS_BODY && owner != OBJECT_EXPR {
            return None;
        }
        return member_name(node);
    }
    if kind == PROPERTY && node.children().last().is_some_and(is_function) {
        return member_name(node);
    }
    if kind == DECLARATOR {
        let name = node.first_child().filter(|n| n.kind() == NAME)?;
        let decl = node.parent().filter(|d| d.kind() == VAR_DECL)?;
        let top_const = decl.child_token(CONST_KW).is_some()
            && decl.parent().is_some_and(|p| p.kind() == SOURCE_FILE || p.kind() == MODULE_BLOCK);
        let function = node.children().last().is_some_and(is_function);
        return (top_const || function).then(|| lossy(name.text()));
    }
    None
}

fn is_function(node: SyntaxNode<'_>) -> bool {
    let node = syntax::unparen(node);
    [FUNCTION_EXPR, ARROW_FUNCTION, CLASS_EXPR].contains(&node.kind())
}

/// The name of a class member or object property as written, without quotes for a string.
fn member_name(member: SyntaxNode<'_>) -> Option<String> {
    if member.kind() == CONSTRUCTOR {
        return Some("constructor".to_owned());
    }
    if let Some(computed) = member.child(COMPUTED_NAME) {
        return Some(lossy(computed.text()));
    }
    let name: SyntaxToken<'_> = syntax::member_name_token(member)?;
    let text = name.text();
    if name.kind() == STRING && text.len() >= 2 {
        return Some(lossy(&text[1..text.len() - 1]));
    }
    Some(lossy(text))
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Installed packages, build output, coverage reports and vendored code (with the releases
/// and plugins of Yarn in `.yarn`), which are not the project's own source, and bundles,
/// minified and generated files by their conventional names, as `app.min.js`,
/// `swagger-ui-bundle.js` and `dom.generated.d.ts`.
fn skips(path: &str) -> bool {
    if tx0_rule::vendored::path(path) {
        return true;
    }
    let mut parts = path.split('/');
    let name = parts.next_back().unwrap_or(path);
    let directory = parts.any(|part| {
        matches!(part, "node_modules" | "dist" | "build" | "out" | "coverage" | ".next" | "vendor" | ".yarn")
    });
    let stem = name.split('.').next().unwrap_or(name);
    // The parts between the stem and the extension, as `min` in `app.min.js` and
    // `generated` in `dom.generated.d.ts`.
    let infixes = name.split('.').skip(1).take(name.matches('.').count().saturating_sub(1));
    directory
        || stem.ends_with("-bundle")
        || stem.ends_with("-min")
        || infixes
            .into_iter()
            .any(|i| ["min", "bundle", "generated"].iter().any(|k| i.eq_ignore_ascii_case(k)))
}

/// Files longer than this on a single line are taken to be minified.
const MINIFIED_LINE: usize = 2000;

/// A line this long anywhere in a file marks it as a bundle or minified output.
const BUNDLE_LINE: usize = 10_000;

/// Whether text is as dense as minified code: fewer than one byte in ten is whitespace.
fn dense(text: &str) -> bool {
    text.bytes().filter(u8::is_ascii_whitespace).count() * 10 < text.len()
}

/// How far into a file the marker of compiled `CommonJS` output is looked for.
const COMPILED_MARKER_WITHIN: usize = 1000;

/// Whether a file is left out: it is not JavaScript or TypeScript at all, or a tool wrote
/// it (see [`generated`]).
fn not_source(text: &str) -> bool {
    markup(text) || generated(text)
}

/// Whether a file is XML rather than code, as the translations of Qt Linguist are, which
/// share the extension `.ts` with TypeScript: it starts, after a byte order mark and
/// whitespace, with an XML declaration or a `TS` element. No script starts with `<?` or
/// `<!`, and `<TS ` cannot start a TypeScript file either.
fn markup(text: &str) -> bool {
    let start = text.trim_start_matches('\u{feff}').trim_start();
    start.starts_with("<?xml")
        || start.starts_with("<!DOCTYPE TS")
        || start.starts_with("<TS ")
        || start.starts_with("<TS>")
}

/// Whether a file says that a tool wrote it, with `@generated`, `DO NOT EDIT` or a comment
/// that starts with `Code generated`, in the comments before its first line of code;
/// whether it is all on one line longer than any written by hand, as minified code is, or
/// has any line of more than 10,000 characters, as bundles with a license banner do; or
/// whether it starts as Babel and the TypeScript compiler start the `CommonJS` modules they
/// write, by marking `exports` with `__esModule`; or whether it is a baseline of the test
/// harness of the TypeScript compiler, which starts with `//// [tests/cases/x.ts] ////` and
/// holds the input of a test followed by what the compiler emitted for it. A mention further
/// down does not hide a file.
fn generated(text: &str) -> bool {
    if tx0_rule::vendored::text(text) || compiler_baseline(text) {
        return true;
    }
    let code = text.trim();
    if code.len() > MINIFIED_LINE && !code.contains('\n') && dense(code) {
        return true;
    }
    // A bundle with a license banner or a few separate statements still has lines far
    // longer than anyone writes by hand, and minified ones. A long line with spaces
    // between its tokens, such as a generated `a + '0' + a + '1' + ...`, is code a tool
    // wrote into a source file, which is checked.
    if text.len() > BUNDLE_LINE && text.lines().any(|line| line.len() > BUNDLE_LINE && dense(line)) {
        return true;
    }
    let mut head = text.len().min(COMPILED_MARKER_WITHIN);
    while !text.is_char_boundary(head) {
        head -= 1;
    }
    let head = &text[..head];
    if head.lines().map(str::trim_start).any(|line| {
        line.starts_with("Object.defineProperty(exports, \"__esModule\"")
            || line.starts_with("exports.__esModule = true")
    }) {
        return true;
    }
    let mut in_block = false;
    for line in text.lines().map(str::trim) {
        let comment = if in_block {
            in_block = !line.contains("*/");
            line
        } else if let Some(rest) = line.strip_prefix("//") {
            rest
        } else if let Some(rest) = line.strip_prefix("/*") {
            in_block = !rest.contains("*/");
            rest
        } else if line.is_empty() || line.starts_with("#!") {
            continue;
        } else {
            return false;
        };
        let body = comment.trim_start_matches(['*', '/', '!', ' ', '\t']);
        if comment.contains("@generated")
            || comment.contains("DO NOT EDIT")
            || body.to_ascii_lowercase().starts_with("code generated")
        {
            return true;
        }
    }
    false
}

/// Whether the first line is the header of a baseline that the test harness of the
/// TypeScript compiler writes: `//// [` and the path of the test, then `] ////`. Such a file
/// is accepted output of the compiler, rewritten whenever the compiler changes.
fn compiler_baseline(text: &str) -> bool {
    let first = text.trim_start_matches('\u{feff}').lines().next().unwrap_or("").trim_end();
    first
        .strip_prefix("//// [")
        .and_then(|rest| rest.strip_suffix("] ////"))
        .is_some_and(|path| !path.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{generated, markup, not_source, skips};

    #[test]
    fn translations_of_qt_linguist_are_not_typescript() {
        let translation = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE TS>\n<TS version=\"2.1\" language=\"uk\">\n<context>\n<name>A</name>\n</context>\n</TS>\n";
        for text in [
            translation,
            &format!("\u{feff}{translation}"),
            "\n  <!DOCTYPE TS><TS version=\"2.0\"></TS>\n",
            "<TS version=\"2.1\" language=\"de\">\n</TS>\n",
        ] {
            assert!(markup(text) && not_source(text), "{text}");
        }
        for text in [
            "const a = 1 < 2;\n",
            "<T,>(x: T) => x;\n",
            "// <?xml in a comment\nexport {};\n",
            "let TS = 1;\n",
        ] {
            assert!(!markup(text), "{text}");
        }
    }

    #[test]
    fn skipped_paths() {
        for path in [
            "node_modules/react/index.js",
            "packages/a/dist/index.js",
            "build/gulpfile.js",
            "src/out/main.js",
            "coverage/lcov-report/prettify.js",
            ".yarn/releases/yarn-4.18.0.cjs",
            "static/swagger-ui-bundle.js",
            "lib/jquery-min.js",
            ".next/server/page.js",
            "vendor/jquery.js",
            "static/app.min.js",
            "static/app.bundle.js",
            "lib/x.min.mjs",
            "src/lib/dom.generated.d.ts",
            "api/client.GENERATED.ts",
        ] {
            assert!(skips(path), "{path}");
        }
        for path in ["src/index.ts", "src/builder.ts", "lib/minimal.js", "src/output/x.ts", "distance.js"] {
            assert!(!skips(path), "{path}");
        }
    }

    #[test]
    fn generated_markers() {
        let marked = [
            "// Code generated by protoc-gen-ts. DO NOT EDIT.\nexport const x = 1;\n",
            "/**\n * Copyright 2024\n *\n * @generated SignedSource<<abc>>\n */\nexport {};\n",
            "#!/usr/bin/env node\n// DO NOT EDIT: written by gen.js\n",
            "/* eslint-disable */\n// code generated from schema.json\nlet a;\n",
            &format!("var a={};", "1,".repeat(1500)),
            &format!("/*! license */\n!function(){{var a=[{}]}}();\n", "1,".repeat(6000)),
            "\"use strict\";\nObject.defineProperty(exports, \"__esModule\", { value: true });\nexports.a = 1;\n",
            "\"use strict\";\nvar _x = require(\"x\");\nexports.__esModule = true;\n",
            "//// [tests/cases/compiler/2dArrays.ts] ////\n\n//// [2dArrays.ts]\nclass Cell {\n}\n\n//// [2dArrays.js]\n\"use strict\";\nvar a;\n",
            "//// [tests/cases/conformance/jsx/a.tsx] ////\r\n\r\n//// [a.js]\nvar x;\n",
        ];
        for text in marked {
            assert!(generated(text), "{text}");
        }
        let unmarked = [
            "import x from 'y';\n// DO NOT EDIT below this line\n",
            "// The parser below is generated at build time.\nexport {};\n",
            "/* Copyright 2024 */\nconst a = 1;\n/* @generated */\n",
            &format!(
                "{}\nObject.defineProperty(exports, \"__esModule\", {{ value: true }});\n",
                "// x\n".repeat(300)
            ),
            &format!("var a = [\n{}\n];\n", "1,\n".repeat(1500)),
            // A long line that is not minified (devsim r25-EE: 850 terms of `a + '<i>'`).
            &format!(
                "export const s = (a: string) => {};\nexport const m = Map();\n",
                "a + 'x' + ".repeat(1200) + "a"
            ),
            &"x = 1 + 2 + 3 + 4 ".repeat(600),
            "//// [] ////\nvar a;\n",
            "// [tests/cases/a.ts]\nvar a;\n",
            "var a;\n//// [tests/cases/a.ts] ////\n",
        ];
        for text in unmarked {
            assert!(!generated(text), "{text}");
        }
    }
}
