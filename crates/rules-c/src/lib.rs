//! The C language pack: symbols, name resolution and rules.
//!
//! Files are read as written, without preprocessing, as the parser in `tx0-c` does: macros
//! are not expanded and their definitions in other files are unknown, and of the branches of
//! a conditional directive some may not be read. The rules here look at the syntax of one
//! file, at what its names refer to, as [`scope`] resolves them, and at the little of their
//! types that a declaration in the same file shows. A rule reports only what holds whatever
//! the macros and the branches not read stand for: code inside or next to a macro use, and
//! code that reads a declaration made differently in other branches, are left alone.
//!
//! Where the tree tells how its files are compiled, with `compile_commands.json` or
//! `compile_flags.txt`, the pack's [`environment`] gives each source file a second view:
//! its translation unit, preprocessed with the file's flags, as [`unit`] describes. The
//! rules that follow functions on their paths, over the shared IR that [`lower`] builds,
//! then look at the code after macro expansion and report through the expansion map at
//! the place in the file; without the view they look at the file as written.
//!
//! Headers end in `.h` in C and in C++ alike. A header that is C++, because it declares a
//! class, a namespace or a template at the start of a line, is not checked.

use tx0_c::kind::{ENUM_SPEC, FUNCTION_DEF, INIT_DECLARATOR, STRUCT_SPEC, TRANSLATION_UNIT, UNION_SPEC};
use tx0_rule::LanguagePack;
use tx0_syntax::SyntaxNode;

mod deep;
mod directives;
mod facts;
mod flow;
pub mod lower;
pub mod paths;
mod rules;
pub mod scope;
mod syntax;
pub mod types;
pub mod unit;

pub use rules::all as rules;
pub use unit::{Language, UnitView, cpp_environment, cpp_environment_on, environment, environment_on};

/// The C pack with all its rules.
#[must_use]
pub fn pack() -> LanguagePack {
    pack_with(tx0_rule::Rules::lazy(rules::all))
}

/// Whether a path holds tests: C has no convention for it, so no file counts as one.
fn tests(_path: &str) -> bool {
    false
}

/// The C pack with only the given rules, for tests.
#[must_use]
pub fn pack_with(rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack {
        language: &tx0_c::C,
        extensions: &["c", "h"],
        parse: tx0_c::parse,
        symbol,
        symbol_path: Some(SYMBOL),
        comment_body,
        skips,
        tests,
        generated: left_alone,
        imports: None,
        rules: rules.into(),
        summarize: Some(deep::summarize),
        recognizes: None,
    }
}

/// The names of the definitions around a node, outermost first, joined with dots: `main`
/// in a function, `outer.inner` in a nested function, `config.limits` in the fields of a
/// struct `limits` declared in a struct `config`, and the name of a variable declared at
/// the top level for its initializer. Anonymous structs add nothing.
pub(crate) fn symbol(node: SyntaxNode<'_>) -> String {
    SYMBOL.of(node)
}

/// The symbol of [`symbol`] as a path, for findings to share its walks.
const SYMBOL: tx0_rule::SymbolPath = tx0_rule::SymbolPath { name: declared_name, separator: "." };

fn declared_name(node: SyntaxNode<'_>) -> Option<String> {
    let kind = node.kind();
    let name = if kind == FUNCTION_DEF {
        node.children().find(|c| syntax::DECLARATORS.contains(&c.kind())).and_then(syntax::declarator_name)?
    } else if [STRUCT_SPEC, UNION_SPEC, ENUM_SPEC].contains(&kind) {
        node.child(tx0_c::kind::NAME)?.first_token()?
    } else if kind == INIT_DECLARATOR
        && node.parent().and_then(SyntaxNode::parent).is_some_and(|p| p.kind() == TRANSLATION_UNIT)
    {
        node.first_child().and_then(syntax::declarator_name)?
    } else {
        return None;
    };
    Some(String::from_utf8_lossy(name.text()).into_owned())
}

fn comment_body(comment: &str) -> &str {
    comment
        .strip_prefix("//")
        .or_else(|| comment.strip_prefix("/*").map(|c| c.strip_suffix("*/").unwrap_or(c)))
        .unwrap_or(comment)
}

/// Directories that hold copies of other projects' code, as other packs skip them, and files
/// that tools write under names of their own: `.pb-c.c` and `.pb-c.h` from protocol buffers,
/// `.tab.c` and `.tab.h` from Bison, `.yy.c` and `lex.yy.c` from Flex, and `.lex.c` and
/// `.yacc.c`.
fn skips(path: &str) -> bool {
    if tx0_rule::vendored::path(path) {
        return true;
    }
    let mut parts = path.split('/');
    let name = parts.next_back().unwrap_or(path);
    let directory =
        parts.any(|part| matches!(part, "vendor" | "third_party" | "third-party" | "node_modules"));
    let generated_name = [".pb-c.c", ".pb-c.h", ".tab.c", ".tab.h", ".yy.c", ".lex.c", ".yacc.c"]
        .iter()
        .any(|suffix| name.ends_with(suffix));
    directory || generated_name
}

/// Whether a file is not checked: it says that a tool wrote it, or it is C++.
fn left_alone(text: &str) -> bool {
    generated(text) || cplusplus(text)
}

/// Whether a file says that a tool wrote it, in the comments before its first line of code:
/// with `@generated`, `DO NOT EDIT`, or a comment that starts with `Generated by`, `Code
/// generated`, `This file is generated`, `Automatically generated` and the like; or whether
/// it was written by Bison, Yacc or Flex, which say so in their first lines with `A Bison
/// parser, made by`, `A lexical scanner generated by flex` or a `#define YYBISON`. A mention
/// further down does not hide a file.
fn generated(text: &str) -> bool {
    if tx0_rule::vendored::text(text) {
        return true;
    }
    let tool = text.lines().take(100).map(str::trim).any(|line| {
        line.starts_with("#define YYBISON")
            || line.starts_with("#define FLEX_SCANNER")
            || line.contains("A Bison parser, made by")
            || line.contains("A lexical scanner generated by flex")
    });
    if tool {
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
        } else if line.is_empty() {
            continue;
        } else {
            return false;
        };
        if marks_generated(comment) {
            return true;
        }
    }
    false
}

/// Whether a comment line says that a tool wrote the file.
fn marks_generated(comment: &str) -> bool {
    let body = comment.trim_start_matches(['*', '/', '!', ' ', '\t']);
    let lower = body.to_ascii_lowercase();
    let starts = [
        "generated by",
        "generated from",
        "generated automatically",
        "this file is generated",
        "this file was generated",
        "this file is auto-generated",
        "this file was auto-generated",
        "this file is automatically generated",
        "this file was automatically generated",
        "code generated",
        "auto-generated",
        "autogenerated",
        "automatically generated",
    ];
    starts.iter().any(|s| lower.starts_with(s))
        || body.contains("DO NOT EDIT")
        || lower.contains("do not edit this file")
        || body.contains("@generated")
}

/// Whether a file is C++ rather than C: a line starts with `class` or `namespace` and a
/// name or `{`, or with `template` and `<`, as declarations at the top level of C++ do, or
/// with `extern "C++"`. In C, a line can start so only if it continues a declaration with a
/// type named `class`, which no one writes. Three more forms are C++ only, outside the
/// conditional sections that only a C++ compiler reads (`#ifdef __cplusplus`): `extern
/// "C"` before a single declaration on its line, rather than before the `{` of a block;
/// `constexpr` at the start of a line without an `=`, as a constructor or an object
/// initialized with braces is declared, where a C23 constant always has one; and `return`
/// followed by a type name and `{`, which builds a value in C++ and is no expression in C.
fn cplusplus(text: &str) -> bool {
    // For each open conditional, whether its current section and its `#else` are read
    // only by C++.
    let mut sections: Vec<(bool, bool)> = Vec::new();
    text.lines().any(|line| {
        if let Some(directive) = line.trim_start().strip_prefix('#') {
            track_section(&mut sections, directive.trim_start());
            return false;
        }
        let mut words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        let first = words.next().unwrap_or("");
        let rest = &line[first.len()..];
        let read_by_c = !sections.iter().any(|&(only_cplusplus, _)| only_cplusplus);
        match first {
            "class" | "namespace" => {
                let after = rest.trim_start();
                let spaced = after.len() < rest.len();
                spaced && after.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '{')
            }
            "template" => rest.trim_start().starts_with('<'),
            "extern" => {
                let after = rest.trim_start();
                after.starts_with("\"C++\"")
                    || (read_by_c
                        && after.strip_prefix("\"C\"").is_some_and(|declaration| {
                            declaration
                                .trim_start()
                                .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                        }))
            }
            "constexpr" => read_by_c && !line.contains('='),
            "static" | "inline" => {
                read_by_c
                    && rest
                        .trim_start()
                        .strip_prefix("constexpr")
                        .is_some_and(|after| after.starts_with([' ', '\t']))
                    && !line.contains('=')
            }
            "" | "return" => read_by_c && returns_braced_value(line),
            _ => false,
        }
    })
}

/// Follows a preprocessor directive, without its `#`, in the stack of open conditionals,
/// each with whether its current section is read only by C++ and whether its `#else`
/// section would be. A section is read only by C++ where its condition is `__cplusplus` or
/// `defined(__cplusplus)`, alone or joined with `&&` outside parentheses, and an `#else`
/// section where the condition was that negated alone.
fn track_section(sections: &mut Vec<(bool, bool)>, directive: &str) {
    let word = directive.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("");
    let condition = &directive[word.len()..];
    let condition = condition.split("//").next().unwrap_or(condition).trim();
    // Whether the condition is about `__cplusplus`, and whether it is negated.
    let test = || {
        let at = condition.find("__cplusplus")?;
        if top_level(condition, "||") {
            return None;
        }
        let before = condition[..at].trim_end_matches([' ', '\t', '(']);
        let before = before.strip_suffix("defined").unwrap_or(before).trim_end_matches([' ', '\t', '(']);
        Some(before.ends_with('!'))
    };
    let alone = || !top_level(condition, "&&");
    let section = |negated: bool| match test() {
        Some(false) => (!negated, negated && alone()),
        Some(true) => (negated, !negated && alone()),
        None => (false, false),
    };
    match word {
        "if" | "ifdef" => sections.push(section(false)),
        "ifndef" => sections.push(section(true)),
        "elif" | "elifdef" | "elifndef" => {
            if let Some(last) = sections.last_mut() {
                *last = section(word == "elifndef");
                last.1 = false;
            }
        }
        "else" => {
            if let Some(last) = sections.last_mut() {
                *last = (last.1, false);
            }
        }
        "endif" => {
            sections.pop();
        }
        _ => {}
    }
}

/// Whether `operator` appears in `condition` outside parentheses.
fn top_level(condition: &str, operator: &str) -> bool {
    let mut depth = 0_u32;
    for (at, byte) in condition.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            _ if depth == 0 && condition.as_bytes()[at..].starts_with(operator.as_bytes()) => return true,
            _ => {}
        }
    }
    false
}

/// Whether an indented line is `return`, a name and `{`, as in `return point_t { x, y };`.
fn returns_braced_value(line: &str) -> bool {
    let Some(after) = line.trim_start().strip_prefix("return") else { return false };
    let after_space = after.trim_start();
    if after_space.len() == after.len() {
        return false;
    }
    let name = after_space.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or("");
    !name.is_empty()
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && after_space[name.len()..].trim_start().starts_with('{')
}

#[cfg(test)]
mod tests {
    use super::{cplusplus, generated, skips};

    #[test]
    fn skipped_paths() {
        for path in [
            "deps/vendor/zlib/inflate.c",
            "src/third_party/lz4/lz4.c",
            "proto/msg.pb-c.c",
            "proto/msg.pb-c.h",
            "src/parse.tab.c",
            "src/scan.yy.c",
        ] {
            assert!(skips(path), "{path}");
        }
        for path in ["src/main.c", "include/linux/list.h", "tests/unit.c", "src/build.c", "scan.c"] {
            assert!(!skips(path), "{path}");
        }
    }

    #[test]
    fn generated_markers() {
        let marked = [
            "/* Generated by the protocol buffer compiler.  DO NOT EDIT! */\n#include <a.h>\n",
            "/* A Bison parser, made by GNU Bison 3.8.2.  */\n\n/* Bison implementation */\n",
            "/*\n * Copyright\n */\n\n#define YYBISON 30802\n",
            "#line 2 \"scan.c\"\n\n#define FLEX_SCANNER\n",
            "// Code generated by tool. DO NOT EDIT.\nint x;\n",
            "/*\n * This file is automatically generated from foo.def\n */\nint x;\n",
            "/* @generated */\nint x;\n",
        ];
        for text in marked {
            assert!(generated(text), "{text}");
        }
        let unmarked = [
            "/*\n * Copyright (c) 2020 The Authors.\n */\n#include <a.h>\n",
            "#include <a.h>\n/* Generated by hand */\nint x;\n",
            "/* The tables below are generated at build time. */\nint x;\n",
        ];
        for text in unmarked {
            assert!(!generated(text), "{text}");
        }
    }

    #[test]
    fn cplusplus_headers() {
        for text in [
            "#pragma once\nclass Widget {\npublic:\n};\n",
            "namespace io {\nint f();\n}\n",
            "template <typename T>\nT max(T a, T b);\n",
            "template<class T> struct X;\n",
            "extern \"C++\" {\n}\n",
            "class Base;\nclass Derived : public Base {};\n",
            "extern \"C\" float vec_sqr(const short* a, const short* b, int n);\n",
            "static constexpr table SELECT{};\n",
            "struct t {\n    constexpr t() : p() {}\n};\nconstexpr t make();\n",
            "static inline pair_t make(int a) {\n    return pair_t { a, a };\n}\n",
            "#ifndef __cplusplus\n#define X 1\n#else\nextern \"C++\"\n{\n}\n#endif\n",
        ] {
            assert!(cplusplus(text), "{text}");
        }
        for text in [
            "#ifdef __cplusplus\nextern \"C\" {\n#endif\nint f(void);\n",
            "struct s { int class; };\n",
            "int template;\nint f(int class);\n",
            "  class = 1;\n",
            "/* class Foo is not here */\n",
            "class;\n",
            "#ifdef __cplusplus\nextern \"C\"\n{\n#endif\n",
            "extern \"C\" { int f(void); }\n",
            "#if !defined(__cplusplus)\n#else\nextern \"C\" int f(void);\n#endif\n",
            "#ifndef __cplusplus\nint g(void);\n#else\nextern \"C\" int g(void);\n#endif\n",
            "static constexpr int limit = 64;\nconstexpr double half = 0.5;\n",
            "int f(void) {\n    return (point_t){ 1, 2 }.x;\n}\n",
            "int g(int x) {\n    return x;\n}\n/* return value { */\n",
            "#ifndef SKIP\n#ifdef __cplusplus\nextern \"C\" int yywrap(void);\n#endif\n#endif\n",
            "#if X\n#elif defined(__cplusplus)\nextern \"C\" void *alloca(size_t);\n#endif\n",
            "#if defined(__cplusplus) && !defined(_MSC_VER)\nextern \"C\" float noise(float x = 0);\n#endif\n",
            "#if defined(__cplusplus) && (!defined(_MSC_VER) || _MSC_VER > 1400) // extern \"C\"\nextern \"C\" float noise(float x = 0);\n#endif\n",
        ] {
            assert!(!cplusplus(text), "{text}");
        }
    }
}
