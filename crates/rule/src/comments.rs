//! How each language writes comments.
//!
//! One description per language serves both directions: reading the suppressions in a
//! file's comments, and writing one with `tx0 suppress` or showing how to write one by hand.
//! A marker a language does not have is never read as a comment, so `// tx0: ignore[...]`
//! is not a suppression in SQL, where `//` starts no comment.

/// The comment markers of a language. The first marker of each kind is the one tx0 writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommentSyntax {
    /// Markers of comments that run to the end of the line, such as `//` or `#`.
    pub line: &'static [&'static str],
    /// The opening and closing markers of comments that end where they say, such as
    /// `/*` and `*/`.
    pub block: &'static [(&'static str, &'static str)],
    /// Whether the language has JSX, where a comment among the children of an element is a
    /// block comment in braces, `{/* ... */}`, and `//` there is text.
    pub jsx: bool,
    /// The kinds of nodes, by name, that can span lines but hold no comment, such as the
    /// start tag of an XML element: a suppression for the line a node starts on covers the
    /// findings inside it, as one above `<application` covers `android:debuggable` lines
    /// below.
    pub covers: &'static [&'static str],
    /// Comments of a template language that files of the language may be written in, such
    /// as `{{/* ... */}}` in a Helm chart: read on lines of their own, where the language
    /// itself sees no comment.
    pub templates: &'static [(&'static str, &'static str)],
    /// Whether tx0 writes a block comment even where the language has line comments, as in
    /// C, where `//` is not allowed before C99.
    pub writes_block: bool,
}

/// C#, Java, Kotlin, Go, Rust, TypeScript, SCSS and Less.
pub const C_LIKE: CommentSyntax = CommentSyntax {
    line: &["//"],
    block: &[SLASH_STAR],
    jsx: false,
    covers: &[],
    templates: &[],
    writes_block: false,
};

/// C++: a `#define` over several lines, continued with backslashes, holds no
/// comment, so a suppression before it covers it.
pub const C_PREPROCESSED: CommentSyntax = CommentSyntax { covers: &["DEFINE_DIRECTIVE"], ..C_LIKE };

/// C: as C++, but suppressions are written as `/* */`, which every C standard allows.
pub const C: CommentSyntax = CommentSyntax { writes_block: true, ..C_PREPROCESSED };

/// JavaScript and TypeScript with JSX.
pub const JSX: CommentSyntax = CommentSyntax { jsx: true, ..C_LIKE };

/// Python, YAML, Dockerfiles and other languages with `#` comments only.
pub const HASH: CommentSyntax =
    CommentSyntax { line: &["#"], block: &[], jsx: false, covers: &[], templates: &[], writes_block: false };

/// HCL, as in Terraform: `#` is written, `//` and `/* */` are read.
pub const HCL: CommentSyntax = CommentSyntax {
    line: &["#", "//"],
    block: &[SLASH_STAR],
    jsx: false,
    covers: &[],
    templates: &[],
    writes_block: false,
};

/// PHP.
pub const PHP: CommentSyntax = CommentSyntax {
    line: &["//", "#"],
    block: &[SLASH_STAR],
    jsx: false,
    covers: &[],
    templates: &[],
    writes_block: false,
};

/// SQL: `--`, `/* */`, and `#` where a dialect has it.
pub const SQL: CommentSyntax = CommentSyntax {
    line: &["--", "#"],
    block: &[SLASH_STAR],
    jsx: false,
    covers: &[],
    templates: &[],
    writes_block: false,
};

/// CSS, which has block comments only.
pub const CSS: CommentSyntax = CommentSyntax {
    line: &[],
    block: &[SLASH_STAR],
    jsx: false,
    covers: &[],
    templates: &[],
    writes_block: false,
};

/// HTML, XML and Markdown.
pub const MARKUP: CommentSyntax = CommentSyntax {
    line: &[],
    block: &[("<!--", "-->")],
    jsx: false,
    covers: &["START_TAG"],
    templates: &[],
    writes_block: false,
};

/// Files of no language tx0 parses, such as `.env` files and shell scripts: a line that
/// starts with any common marker is a comment, and `#` is written.
pub const TEXT: CommentSyntax = CommentSyntax {
    line: &["#", "//", "--", ";", "%", "*"],
    block: &[
        ("<!--", "-->"),
        SLASH_STAR,
        ("{{- /*", "*/}}"),
        ("{{/*", "*/}}"),
        ("{{- /*", "*/ -}}"),
        ("{{/*", "*/ -}}"),
        ("{#", "#}"),
    ],
    jsx: false,
    covers: &[],
    templates: &[],
    writes_block: false,
};

/// The comment syntax of a file that no language pack parses, by its name, for writing a
/// suppression into it; [`NONE`] where tx0 does not know it, such as JSON, CSV, plain text
/// or MDX, so that nothing is written that would break the file or show in it. Each marker
/// here starts a comment line that the text reader takes as one (see [`TEXT`]).
#[must_use]
pub fn of_text_file(path: &str) -> CommentSyntax {
    const SLASHES: CommentSyntax = CommentSyntax {
        line: &["//"],
        block: &[],
        jsx: false,
        covers: &[],
        templates: &[],
        writes_block: false,
    };
    const SLASHES_AND_BLOCKS: CommentSyntax = C_LIKE;
    const INI: CommentSyntax = CommentSyntax {
        line: &[";", "#"],
        block: &[],
        jsx: false,
        covers: &[],
        templates: &[],
        writes_block: false,
    };
    const DASHES: CommentSyntax = CommentSyntax {
        line: &["--"],
        block: &[],
        jsx: false,
        covers: &[],
        templates: &[],
        writes_block: false,
    };
    const HTML_ONLY: CommentSyntax = CommentSyntax { covers: &[], ..MARKUP };
    let name = path.rsplit('/').next().unwrap_or(path);
    let lower = name.to_ascii_lowercase();
    // Names without an extension, or whose extension says nothing.
    if lower == ".env" || lower.starts_with(".env.") {
        return HASH;
    }
    if matches!(
        lower.as_str(),
        "makefile"
            | "gnumakefile"
            | "gemfile"
            | "rakefile"
            | "procfile"
            | "brewfile"
            | "vagrantfile"
            | ".gitignore"
            | ".gitattributes"
            | ".dockerignore"
            | ".npmrc"
            | ".editorconfig"
            | ".bashrc"
            | ".zshrc"
            | ".profile"
            | "codeowners"
    ) || (lower.starts_with('.') && lower.ends_with("ignore"))
    {
        return HASH;
    }
    if lower == "jenkinsfile" {
        return SLASHES_AND_BLOCKS;
    }
    let Some((_, extension)) = lower.rsplit_once('.') else { return NONE };
    match extension {
        "prisma" => SLASHES,
        "proto" | "groovy" | "gradle" | "swift" | "scala" | "dart" | "zig" => SLASHES_AND_BLOCKS,
        "graphql" | "gql" | "toml" | "env" | "properties" | "cfg" | "conf" | "sh" | "bash" | "zsh"
        | "fish" | "ps1" | "rb" | "pl" | "r" | "tcl" | "nix" | "mk" | "cmake" | "dockerignore"
        | "gitignore" => HASH,
        "ini" => INI,
        "lua" | "hs" | "elm" => DASHES,
        "md" | "markdown" => HTML_ONLY,
        "tpl" => GO_TEMPLATE,
        "twig" => TWIG,
        _ => NONE,
    }
}

/// Comments of Go templates, as in Helm charts. `{{- /* ... */}}` is written on a line of its
/// own: the `-` removes the line break before it and its own line break takes that place,
/// so the rendered output stays the same.
pub const GO_TEMPLATE_BLOCKS: &[(&str, &str)] =
    &[("{{- /*", "*/}}"), ("{{/*", "*/}}"), ("{{- /*", "*/ -}}"), ("{{/*", "*/ -}}")];

/// Go templates on their own, as Helm's `.tpl` files.
pub const GO_TEMPLATE: CommentSyntax = CommentSyntax {
    line: &[],
    block: GO_TEMPLATE_BLOCKS,
    jsx: false,
    covers: &[],
    templates: &[],
    writes_block: false,
};

/// YAML, whose files may also be Helm templates.
pub const YAML: CommentSyntax = CommentSyntax { templates: GO_TEMPLATE_BLOCKS, ..HASH };

/// Twig templates.
pub const TWIG: CommentSyntax = CommentSyntax {
    line: &[],
    block: &[("{#", "#}")],
    jsx: false,
    covers: &[],
    templates: &[],
    writes_block: false,
};

/// The syntax to write a suppression in where a file is a Helm template: one under a
/// `templates/` directory or with the extension `.tpl` that uses `{{`. A `#` line there
/// would be part of the rendered output.
#[must_use]
pub fn go_template(path: &str, text: &str) -> Option<CommentSyntax> {
    let helm = path.contains("templates/") || path.to_ascii_lowercase().ends_with(".tpl");
    (helm && text.contains("{{")).then_some(GO_TEMPLATE)
}

/// Formats without comments, such as JSON: no suppression can be written in them.
pub const NONE: CommentSyntax =
    CommentSyntax { line: &[], block: &[], jsx: false, covers: &[], templates: &[], writes_block: false };

const SLASH_STAR: (&str, &str) = ("/*", "*/");

impl CommentSyntax {
    /// The text of a comment without its markers, or the comment unchanged when it starts
    /// with no marker of the language.
    #[must_use]
    pub fn body<'a>(&self, comment: &'a str) -> &'a str {
        let blocks = || self.block.iter().chain(self.templates);
        let closed = blocks().find_map(|(open, close)| comment.strip_prefix(open)?.strip_suffix(close));
        if let Some(body) = closed {
            return body;
        }
        if let Some(body) = blocks().find_map(|(open, _)| comment.strip_prefix(open)) {
            return body;
        }
        self.line.iter().find_map(|marker| comment.strip_prefix(marker)).unwrap_or(comment)
    }

    /// Whether the language has comments at all.
    #[must_use]
    pub fn has_comments(&self) -> bool {
        !self.line.is_empty() || !self.block.is_empty()
    }

    /// `text` as a comment of its own: a line comment where the language has one, a block
    /// comment otherwise.
    #[must_use]
    pub fn comment(&self, text: &str) -> String {
        match (self.line.first(), self.block.first()) {
            (_, Some((open, close))) if self.writes_block => format!("{open} {text} {close}"),
            (Some(marker), _) => format!("{marker} {text}"),
            (None, Some((open, close))) => format!("{open} {text} {close}"),
            (None, None) => text.to_owned(),
        }
    }

    /// `text` as a block comment, if the language has them.
    #[must_use]
    pub fn block_comment(&self, text: &str) -> Option<String> {
        self.block.first().map(|(open, close)| format!("{open} {text} {close}"))
    }

    /// `text` as a comment among the children of a JSX element, if the language has JSX.
    #[must_use]
    pub fn jsx_comment(&self, text: &str) -> Option<String> {
        self.jsx.then(|| self.block_comment(text)).flatten().map(|c| format!("{{{c}}}"))
    }

    /// How to write `text` as a comment on the line above code, for a person: one form, or
    /// for JSX the form in code and the form between elements.
    #[must_use]
    pub fn advice(&self, text: &str) -> String {
        match self.jsx_comment(text) {
            Some(jsx) => format!("`{}` in code, `{jsx}` between JSX elements", self.comment(text)),
            None => format!("`{}`", self.comment(text)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: &str = "tx0: ignore[tx0/x:y] reason=\"r\"";

    #[test]
    fn each_language_writes_its_own_comment() {
        assert_eq!(SQL.comment(D), format!("-- {D}"));
        assert_eq!(CSS.comment(D), format!("/* {D} */"));
        assert_eq!(MARKUP.comment(D), format!("<!-- {D} -->"));
        assert_eq!(HASH.comment(D), format!("# {D}"));
        assert_eq!(HCL.comment(D), format!("# {D}"));
        assert_eq!(C_LIKE.comment(D), format!("// {D}"));
        assert_eq!(C.comment(D), format!("/* {D} */"), "C before C99 has no `//`");
        assert_eq!(C.body("// tx0: a"), " tx0: a", "but `//` is read");
        assert_eq!(JSX.jsx_comment(D), Some(format!("{{/* {D} */}}")));
        assert_eq!(C_LIKE.jsx_comment(D), None);
        assert_eq!(HASH.block_comment(D), None);
        assert!(JSX.advice(D).contains("between JSX elements"), "{}", JSX.advice(D));
        assert_eq!(SQL.advice(D), format!("`-- {D}`"));
    }

    #[test]
    fn files_of_no_language_get_a_comment_only_where_their_syntax_is_known() {
        for (path, comment) in [
            ("prisma/schema.prisma", "// x"),
            ("api/a.proto", "// x"),
            ("s.graphql", "# x"),
            ("q.gql", "# x"),
            ("Cargo.toml", "# x"),
            ("a/.env", "# x"),
            (".env.local", "# x"),
            ("app.properties", "# x"),
            ("setup.cfg", "# x"),
            ("nginx.conf", "# x"),
            ("php.ini", "; x"),
            ("run.sh", "# x"),
            ("init.lua", "-- x"),
            ("README.md", "<!-- x -->"),
        ] {
            assert_eq!(of_text_file(path).comment("x"), comment, "{path}");
        }
        for path in ["a.json", "post.mdx", "notes.txt", "data.csv", "LICENSE", "a.bin"] {
            assert!(!of_text_file(path).has_comments(), "{path}");
        }
    }

    #[test]
    fn only_the_markers_of_a_language_are_read() {
        assert_eq!(SQL.body("-- tx0: a"), " tx0: a");
        assert_eq!(SQL.body("/* tx0: a */"), " tx0: a ");
        assert_eq!(SQL.body("// tx0: a"), "// tx0: a", "`//` starts no comment in SQL");
        assert_eq!(CSS.body("// tx0: a"), "// tx0: a");
        assert_eq!(MARKUP.body("<!-- tx0: a -->"), " tx0: a ");
        assert_eq!(MARKUP.body("// tx0: a"), "// tx0: a");
        assert_eq!(HASH.body("# tx0: a"), " tx0: a");
        assert_eq!(C_LIKE.body("/// tx0: a"), "/ tx0: a", "doc comments are not suppressions");
        assert_eq!(TEXT.body("; tx0: a"), " tx0: a");
        assert_eq!(PHP.body("# tx0: a"), " tx0: a");
    }
}
