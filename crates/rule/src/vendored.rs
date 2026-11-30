//! Code a project carries but does not write: copies of other projects, bundles and
//! minified files, and files a tool generated. Language packs leave these out of a check,
//! through their `skips` and `generated` functions, since their findings could not be
//! fixed where they are.

/// Directories that hold copies of other projects, or generated code, by convention.
const VENDOR_DIRECTORIES: [&str; 12] = [
    "vendor",
    "vendored",
    "third_party",
    "third-party",
    "thirdparty",
    "3rdparty",
    "3rd_party",
    "external",
    "deps",
    "node_modules",
    "bower_components",
    // Output of code generators kept in the tree, as `src/main/generated`.
    "generated",
];

/// Whether a path, relative to the root, is a copy of another project or a minified file:
/// a directory such as `vendor`, `third_party`, `external` or `deps` on the way, or a name
/// such as `app.min.js` or `jquery-min.js`.
#[must_use]
pub fn path(path: &str) -> bool {
    let mut parts = path.split('/');
    let name = parts.next_back().unwrap_or(path);
    if parts.any(|part| VENDOR_DIRECTORIES.contains(&part)) {
        return true;
    }
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.split(['.', '-']).skip(1).any(|part| part.eq_ignore_ascii_case("min"))
}

/// The extensions of the files [`minified`] looks at: scripts and style sheets, which tools
/// minify. Other code with long lines, such as icons as path data, tables or data files, is
/// written or kept by hand often enough that it is not taken for minified.
const MINIFIABLE: [&str; 4] = ["js", "mjs", "cjs", "css"];

/// Lines longer than this are not written by hand.
const LONG_LINE: usize = 500;

/// Files shorter than this are not taken for minified, whatever their lines.
const LEAST_MINIFIED: usize = 2 << 10;

/// The start of a file that [`minified`] looks at.
const MINIFIED_SAMPLE: usize = 256 << 10;

/// Whether a script or style sheet (`.js`, `.mjs`, `.cjs`, `.css`) is minified or bundled
/// output: in its first 256 KiB, lines longer than 500 bytes hold at least half the bytes,
/// and fewer than one byte in ten is whitespace. Code written by hand has neither.
#[must_use]
pub fn minified(path: &str, text: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((_, extension)) = name.rsplit_once('.') else { return false };
    if !MINIFIABLE.iter().any(|e| extension.eq_ignore_ascii_case(e)) {
        return false;
    }
    let bytes = &text.as_bytes()[..text.len().min(MINIFIED_SAMPLE)];
    if bytes.len() < LEAST_MINIFIED {
        return false;
    }
    let long: usize = bytes.split(|b| *b == b'\n').map(<[u8]>::len).filter(|n| *n > LONG_LINE).sum();
    let blank = bytes.iter().filter(|b| b.is_ascii_whitespace()).count();
    long * 2 >= bytes.len() && blank * 10 < bytes.len()
}

/// The usual output directories of API documentation generators.
const DOC_DIRECTORIES: [&str; 4] = ["apidocs", "javadoc", "javadocs", "dokka"];

/// The scripts and data that Dokka writes next to the pages of its output, under names no
/// project picks for its own files.
const DOKKA_FILES: [&str; 7] = [
    "scripts/sourceset_dependencies.js",
    "scripts/navigation-loader.js",
    "scripts/platform-content-handler.js",
    "scripts/safe-local-storage_blocking.js",
    "scripts/symbol-parameters-wrapper_deferred.js",
    "scripts/pages.json",
    "ui-kit/ui-kit.min.js",
];

/// Whether a path, relative to the root, is in the output of an API documentation generator:
/// under a directory such as `apidocs`, `javadoc` or `dokka`, or one of the scripts that
/// Dokka writes beside its pages. Every language pack leaves these files alone, whatever
/// their language, since they are rebuilt from the sources they document.
#[must_use]
pub fn documentation_output(path: &str) -> bool {
    let mut parts = path.split('/');
    let _name = parts.next_back();
    parts.any(|part| DOC_DIRECTORIES.contains(&part))
        || DOKKA_FILES.iter().any(|f| path == *f || path.ends_with(&format!("/{f}")))
}

/// How many lines at the top of a file are searched for the markers of [`text`].
const HEADER_LINES: usize = 40;

/// Whether the comments at the top of a file say that a tool generated it or that it is a
/// known library copied in: `Code generated ... DO NOT EDIT`, `@generated`, `DO NOT EDIT`,
/// `auto-generated`, `This file was generated`, or the license banner of a bundled library,
/// as `/*! jQuery v3.7.1 | (c) OpenJS Foundation */`. Only lines that are comments count,
/// in the syntax of any of the languages: `//`, `#`, `/* ... */` and `--`, and only
/// those before the first line of code, so that a mention further down hides nothing.
#[must_use]
pub fn text(text: &str) -> bool {
    let mut in_block = false;
    for line in text.lines().take(HEADER_LINES).map(str::trim) {
        if line.is_empty() {
            continue;
        }
        let comment = if in_block {
            in_block = !line.contains("*/");
            Some(line)
        } else {
            let body = comment_body(line);
            if body.is_some() && line.starts_with("/*") {
                in_block = !line[2..].contains("*/");
            }
            body
        };
        // The header ends with the first line of code.
        let Some(comment) = comment else { return false };
        let lower = comment.to_ascii_lowercase();
        let generated = lower.contains("@generated")
            || lower.contains("do not edit")
            || (lower.contains("code generated") && lower.contains("edit"))
            || lower.contains("auto-generated")
            || lower.contains("autogenerated")
            || lower.contains("automatically generated")
            || lower.contains("this file was generated")
            || lower.contains("this file is generated");
        if generated || (line.starts_with("/*!") && library_banner(&lower)) {
            return true;
        }
    }
    false
}

/// The text of a comment line, without its marker, or `None` for a line of code.
fn comment_body(line: &str) -> Option<&str> {
    ["/*!", "/**", "/*", "//", "#", "--"]
        .iter()
        .find_map(|marker| line.strip_prefix(marker))
        // `#include`, `#define` and the like are code.
        .filter(|body| !line.starts_with('#') || body.starts_with([' ', '\t', '!']) || body.is_empty())
}

/// Whether the first comment of a file, opened with `/*!` as minifiers keep it, names a
/// library with its version or license.
fn library_banner(lower: &str) -> bool {
    let licensed = lower.contains("license") || lower.contains("(c)") || lower.contains("copyright");
    let versioned = lower.split_whitespace().any(|w| {
        w.strip_prefix('v').is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()) && v.contains('.'))
    });
    licensed || versioned
}

#[cfg(test)]
mod tests {
    use super::{path, text};

    #[test]
    fn minified_scripts_and_style_sheets() {
        use super::minified;
        let packed =
            format!("!function(e){{{}}}(window);\n", "var a=e.b||{};a.c=function(d){return d+1};".repeat(80));
        assert!(minified("static/loader.js", &packed));
        assert!(minified("a/b.CSS", &".a{color:red;margin:0}".repeat(200)));
        assert!(!minified("src/icons.tsx", &packed), "only scripts and style sheets");
        assert!(!minified("src/short.js", "var a=1;"), "too short to tell");
        let written = "function add(a, b) {\n  return a + b;\n}\n".repeat(200);
        assert!(!minified("src/add.js", &written));
        let data = format!("const icon = \"{}\";\n", "M10 10 L20 20 ".repeat(200));
        assert!(!minified("src/icon.js", &data), "a long line with spaces is not minified");
    }

    #[test]
    fn documentation_output_paths() {
        use super::documentation_output;
        assert!(documentation_output("web/static/javadoc/5.9.7/scripts/main.js"));
        assert!(documentation_output("target/apidocs/script.js"));
        assert!(documentation_output("build/dokka/html/navigation.html"));
        assert!(documentation_output("docs/api/scripts/platform-content-handler.js"));
        assert!(documentation_output("scripts/sourceset_dependencies.js"));
        assert!(!documentation_output("src/scripts/main.js"));
        assert!(!documentation_output("docs/api/index.md"));
        assert!(!documentation_output("src/javadoc.rs"));
    }

    #[test]
    fn vendored_paths() {
        for p in [
            "vendor/github.com/x/y.go",
            "src/third_party/zlib/inflate.c",
            "deps/clar/clar.c",
            "external/builder/a.js",
            "static/jquery.min.js",
            "lib/jquery-min.js",
            "dist/app.min.bundle.js",
            "x-pack/esql/src/main/generated/org/A.java",
        ] {
            assert!(path(p), "{p}");
        }
        for p in ["src/vendors.go", "lib/externals.py", "src/minimal.c", "docs/admin.md", "a/deps.py"] {
            assert!(!path(p), "{p}");
        }
    }

    #[test]
    fn generated_and_bundled_headers() {
        for t in [
            "// Code generated by protoc-gen-go. DO NOT EDIT.\npackage x\n",
            "# @generated by setup\nx = 1\n",
            "/*! jQuery v3.7.1 | (c) OpenJS Foundation and other contributors */\n!function(){}\n",
            "/**\n * This file was generated by the build.\n */\nint x;\n",
            "-- auto-generated schema\nSELECT 1;\n",
        ] {
            assert!(text(t), "{t}");
        }
        for t in [
            "#include <stdio.h>\n#define EDIT 1\nint main(void) { return 0; }\n",
            "/* Copyright 2024 The Authors. */\nint x;\n",
            "/*! A note for readers. */\nint x;\n",
            "x = 1\n# the generated code is checked elsewhere; do edit this one\n",
            "import x from 'y';\n// DO NOT EDIT below this line\n",
        ] {
            assert!(!text(t), "{t}");
        }
    }
}
