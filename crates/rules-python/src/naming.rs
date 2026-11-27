//! Questions about names and definitions that the convention rules ask: where a function is
//! defined, how it is decorated, and whether a name follows a case style.

use tx0_python::kind::{
    ANN_ASSIGN_STMT, ASSIGN_STMT, ATTRIBUTE_EXPR, BLOCK, CALL_EXPR, CLASS_DEF, DECORATOR, FUNCTION_DEF,
    IDENT, MODULE, NAME, PARAM,
};
use tx0_syntax::{SyntaxNode, SyntaxToken};

/// The class whose body defines a function or other statement directly.
pub(crate) fn enclosing_class(def: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    def.parent().filter(|b| b.kind() == BLOCK)?.parent().filter(|c| c.kind() == CLASS_DEF)
}

/// The last name of each decorator of a definition: `property` for `@property`, `setter` for
/// `@x.setter`, `fixture` for `@pytest.fixture(scope="module")`.
pub(crate) fn decorator_names(def: SyntaxNode<'_>) -> impl Iterator<Item = &[u8]> + '_ {
    def.children().filter(|d| d.kind() == DECORATOR).filter_map(|d| {
        let mut expr = d.first_child()?;
        if expr.kind() == CALL_EXPR {
            expr = expr.first_child()?;
        }
        match expr.kind() {
            k if k == NAME => Some(expr.text()),
            k if k == ATTRIBUTE_EXPR => expr.child_token(IDENT).map(SyntaxToken::text),
            _ => None,
        }
    })
}

/// The names a class body defines with `def`, `class` and assignments to plain names, in
/// text order, without special names such as `__init__`.
pub(crate) fn member_names(body: SyntaxNode<'_>) -> Vec<SyntaxToken<'_>> {
    let mut names = Vec::new();
    for stmt in body.children() {
        let kind = stmt.kind();
        if kind == FUNCTION_DEF || kind == CLASS_DEF {
            names.extend(stmt.child_token(IDENT));
        } else if kind == ASSIGN_STMT || kind == ANN_ASSIGN_STMT {
            let parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
            let targets = if kind == ASSIGN_STMT {
                &parts[..parts.len().saturating_sub(1)]
            } else {
                &parts[..1.min(parts.len())]
            };
            names.extend(targets.iter().filter(|t| t.kind() == NAME).filter_map(|t| t.first_token()));
        }
    }
    names.retain(|n| !(n.text().starts_with(b"__") && n.text().ends_with(b"__")));
    names
}

/// Whether a function or class is part of a module's public interface: its name and the
/// names of the classes around it do not start with an underscore, and it is not defined
/// inside a function.
pub(crate) fn is_public(def: SyntaxNode<'_>) -> bool {
    let mut node = def;
    loop {
        let private =
            node.child_token(IDENT).is_some_and(|n| n.text().starts_with(b"_") && !n.text().ends_with(b"__"));
        if private {
            return false;
        }
        let Some(parent) = node.parent() else { return true };
        if parent.kind() == MODULE {
            return true;
        }
        match enclosing_class(node) {
            Some(class) => node = class,
            None => return false,
        }
    }
}

/// Whether an expression is part of an annotation: of a parameter, after the `->` of a
/// function, or of an annotated assignment.
pub(crate) fn in_annotation(node: SyntaxNode<'_>) -> bool {
    let mut child = node;
    for parent in node.ancestors() {
        let kind = parent.kind();
        if kind == PARAM {
            // `name: annotation = default`: the annotation is the first node of the parameter.
            return parent.child_token(tx0_python::kind::COLON).is_some()
                && parent.first_child() == Some(child);
        }
        if kind == FUNCTION_DEF {
            return parent.child_token(tx0_python::kind::ARROW).is_some()
                && parent.children().find(|c| {
                    c.kind() != DECORATOR
                        && c.kind() != tx0_python::kind::PARAMETERS
                        && c.kind() != tx0_python::kind::TYPE_PARAMS
                }) == Some(child);
        }
        if kind == ANN_ASSIGN_STMT {
            return parent.children().nth(1) == Some(child);
        }
        if kind == BLOCK || kind == MODULE || kind == tx0_python::kind::LAMBDA_EXPR {
            return false;
        }
        child = parent;
    }
    false
}

/// Whether a path is that of a stub, whose names and signatures are those of the code it
/// describes.
pub(crate) fn is_stub(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, extension)| extension == "pyi")
}

/// Whether a path is that of a test: in a directory named `test`, `tests` or `testing`, or a
/// file named `test_*.py`, `*_test.py` or `conftest.py`.
pub(crate) fn is_test_path(path: &str) -> bool {
    let mut parts = path.split('/').rev();
    let file = parts.next().unwrap_or("");
    let stem = file.strip_suffix(".pyi").or_else(|| file.strip_suffix(".py")).unwrap_or(file);
    stem.starts_with("test_")
        || stem.ends_with("_test")
        || stem == "conftest"
        || parts.any(|dir| matches!(dir, "test" | "tests" | "testing"))
}

/// The case styles a name can be checked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    /// `lower_with_underscores`, digits allowed.
    Snake,
    /// `CapitalizedWords`, digits allowed, no underscores.
    Pascal,
    /// `mixedCase`, starting lowercase, no underscores.
    Camel,
    /// `UPPER_WITH_UNDERSCORES`.
    Upper,
}

impl Style {
    /// The style named by a rule parameter, or `None` for `any`, which turns the check off.
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "snake_case" => Some(Self::Snake),
            "PascalCase" => Some(Self::Pascal),
            "camelCase" => Some(Self::Camel),
            "UPPER_CASE" => Some(Self::Upper),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Snake => "snake_case",
            Self::Pascal => "PascalCase",
            Self::Camel => "camelCase",
            Self::Upper => "UPPER_CASE",
        }
    }

    /// Whether a name follows the style. Leading and trailing underscores, which mark
    /// private names and names that avoid a keyword, are not part of the name, and names
    /// with letters outside ASCII are not judged.
    pub(crate) fn matches(self, name: &[u8]) -> bool {
        let core = trim_underscores(name);
        if core.is_empty() || !core.is_ascii() {
            return true;
        }
        let lower_start = core[0].is_ascii_lowercase();
        let has_lower = core.iter().any(u8::is_ascii_lowercase);
        let has_upper = core.iter().any(u8::is_ascii_uppercase);
        let underscores = core.contains(&b'_');
        let double = core.windows(2).any(|w| w == b"__");
        match self {
            Self::Snake => !has_upper && !double && !core[0].is_ascii_digit(),
            Self::Pascal => core[0].is_ascii_uppercase() && !underscores && (has_lower || core.len() <= 3),
            Self::Camel => lower_start && !underscores,
            Self::Upper => !has_lower && !double && !core[0].is_ascii_digit(),
        }
    }
}

fn trim_underscores(name: &[u8]) -> &[u8] {
    let start = name.iter().position(|&b| b != b'_').unwrap_or(name.len());
    let end = name.iter().rposition(|&b| b != b'_').map_or(start, |e| e + 1);
    &name[start..end]
}

/// Whether a name matches one of the patterns of an `ignore` parameter: a pattern is a
/// name, or a name with `*` standing for any run of characters.
pub(crate) fn ignored(name: &[u8], patterns: &[String]) -> bool {
    patterns.iter().any(|p| glob(p.as_bytes(), name))
}

fn glob(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.iter().position(|&b| b == b'*') {
        None => pattern == name,
        Some(star) => {
            let (head, tail) = (&pattern[..star], &pattern[star + 1..]);
            name.starts_with(head) && (head.len()..=name.len()).any(|split| glob(tail, &name[split..]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Style, glob};

    #[test]
    fn styles() {
        let cases: [(&str, Style, bool); 16] = [
            ("load_file", Style::Snake, true),
            ("_private2", Style::Snake, true),
            ("__dunder__", Style::Snake, true),
            ("loadFile", Style::Snake, false),
            ("a__b", Style::Snake, false),
            ("HttpServer", Style::Pascal, true),
            ("_Private", Style::Pascal, true),
            ("IO", Style::Pascal, true),
            ("HTTPSERVER", Style::Pascal, false),
            ("http_server", Style::Pascal, false),
            ("loadFile", Style::Camel, true),
            ("LoadFile", Style::Camel, false),
            ("MAX_SIZE", Style::Upper, true),
            ("Max_Size", Style::Upper, false),
            ("größe", Style::Snake, true),
            ("x2", Style::Snake, true),
        ];
        for (name, style, expected) in cases {
            assert_eq!(style.matches(name.as_bytes()), expected, "{name} {style:?}");
        }
    }

    #[test]
    fn globs() {
        assert!(glob(b"test*", b"testLoad"));
        assert!(glob(b"*Mixin", b"LoadMixin"));
        assert!(glob(b"a*b*c", b"aXbYc"));
        assert!(!glob(b"a*b", b"ac"));
        assert!(glob(b"setUp", b"setUp"));
        assert!(!glob(b"setUp", b"setUpClass"));
    }
}
