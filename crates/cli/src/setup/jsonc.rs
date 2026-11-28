//! Adding entries to JSON files that people edit: configuration of editors and agents.
//!
//! These files often carry comments and trailing commas (VS Code and Zed accept both), and
//! their layout is the author's. So they are not parsed into values and written back:
//! the parser here only finds where each object and array starts and ends, and a new entry
//! is inserted as one piece of text at the start of the object or array that receives it.
//! Everything else stays byte for byte as it was, and removing that piece undoes the change.

/// A value in the text, with where it is.
#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) kind: Kind,
}

#[derive(Debug)]
pub(crate) enum Kind {
    /// The members in order: key, where the key starts, value.
    Object(Vec<(String, usize, Node)>),
    Array(Vec<Node>),
    String,
    Other,
}

impl Node {
    pub(crate) fn get(&self, key: &str) -> Option<&Node> {
        match &self.kind {
            Kind::Object(members) => members.iter().find(|(k, _, _)| k == key).map(|(_, _, v)| v),
            _ => None,
        }
    }

    #[cfg(test)]
    fn text<'t>(&self, text: &'t str) -> &'t str {
        &text[self.start..self.end]
    }
}

/// A value to insert, written in the style of the file around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Json {
    Str(String),
    Bool(bool),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub(crate) fn str(text: &str) -> Self {
        Self::Str(text.to_owned())
    }

    pub(crate) fn object(members: &[(&str, Json)]) -> Self {
        Self::Object(members.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect())
    }

    /// The value on several lines, each nested level indented by `unit` more than `indent`,
    /// or on one line when `inline`.
    pub(crate) fn render(&self, indent: &str, unit: &str, inline: bool) -> String {
        let mut out = String::new();
        self.write(&mut out, indent, unit, inline);
        out
    }

    fn write(&self, out: &mut String, indent: &str, unit: &str, inline: bool) {
        match self {
            Self::Str(text) => quote_into(out, text),
            Self::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Self::Array(items) => {
                // Short arrays of strings stay on one line, as people write `["mcp"]`.
                let flat = inline || items.iter().all(|item| matches!(item, Self::Str(_)));
                write_container(out, '[', ']', items.len(), flat, indent, unit, |out, i, inner| {
                    items[i].write(out, inner, unit, flat);
                });
            }
            Self::Object(members) => {
                write_container(out, '{', '}', members.len(), inline, indent, unit, |out, i, inner| {
                    quote_into(out, &members[i].0);
                    out.push_str(": ");
                    members[i].1.write(out, inner, unit, inline);
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn write_container(
    out: &mut String,
    open: char,
    close: char,
    len: usize,
    inline: bool,
    indent: &str,
    unit: &str,
    mut item: impl FnMut(&mut String, usize, &str),
) {
    out.push(open);
    if len == 0 {
        out.push(close);
        return;
    }
    let inner = format!("{indent}{unit}");
    for i in 0..len {
        if inline {
            if i > 0 {
                out.push_str(", ");
            } else if open == '{' {
                out.push(' ');
            }
        } else {
            if i > 0 {
                out.push(',');
            }
            out.push('\n');
            out.push_str(&inner);
        }
        item(out, i, &inner);
    }
    if inline {
        if open == '{' {
            out.push(' ');
        }
    } else {
        out.push('\n');
        out.push_str(indent);
    }
    out.push(close);
}

fn quote_into(out: &mut String, text: &str) {
    tx0_json::escape_into(out, text);
}

/// Parses the text as JSON with comments and trailing commas.
pub(crate) fn parse(text: &str) -> Result<Node, String> {
    let mut parser = Parser { text: text.as_bytes(), at: 0, depth: 0 };
    // A byte order mark is not part of the document.
    if text.starts_with('\u{feff}') {
        parser.at = 3;
    }
    parser.skip();
    let node = parser.value()?;
    parser.skip();
    if parser.at < parser.text.len() {
        return Err(parser.error("unexpected text after the value"));
    }
    Ok(node)
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn error(&self, what: &str) -> String {
        let line = self.text[..self.at.min(self.text.len())].split(|&b| b == b'\n').count();
        format!("{what} on line {line}")
    }

    /// Skips whitespace and comments.
    fn skip(&mut self) {
        loop {
            while self.at < self.text.len() && self.text[self.at].is_ascii_whitespace() {
                self.at += 1;
            }
            if self.text[self.at..].starts_with(b"//") {
                while self.at < self.text.len() && self.text[self.at] != b'\n' {
                    self.at += 1;
                }
            } else if self.text[self.at..].starts_with(b"/*") {
                let rest = &self.text[self.at + 2..];
                let end = rest.windows(2).position(|w| w == b"*/").map_or(rest.len(), |p| p + 2);
                self.at += 2 + end;
            } else {
                return;
            }
        }
    }

    fn value(&mut self) -> Result<Node, String> {
        let start = self.at;
        let kind = match self.text.get(self.at) {
            Some(b'{') => self.container(b'}', true)?,
            Some(b'[') => self.container(b']', false)?,
            Some(b'"') => {
                self.string()?;
                Kind::String
            }
            Some(b) if b.is_ascii_alphanumeric() || *b == b'-' => {
                while self.at < self.text.len()
                    && (self.text[self.at].is_ascii_alphanumeric() || b"+-.".contains(&self.text[self.at]))
                {
                    self.at += 1;
                }
                Kind::Other
            }
            _ => return Err(self.error("expected a value")),
        };
        Ok(Node { start, end: self.at, kind })
    }

    fn container(&mut self, close: u8, object: bool) -> Result<Kind, String> {
        self.depth += 1;
        if self.depth > 256 {
            return Err(self.error("nested too deeply"));
        }
        self.at += 1;
        let mut members = Vec::new();
        let mut items = Vec::new();
        loop {
            self.skip();
            match self.text.get(self.at) {
                Some(&b) if b == close => {
                    self.at += 1;
                    break;
                }
                None => return Err(self.error("unclosed object or array")),
                _ => {}
            }
            if object {
                if self.text.get(self.at) != Some(&b'"') {
                    return Err(self.error("expected a key"));
                }
                let key_at = self.at;
                let key = self.string()?;
                self.skip();
                if self.text.get(self.at) != Some(&b':') {
                    return Err(self.error("expected `:`"));
                }
                self.at += 1;
                self.skip();
                members.push((key, key_at, self.value()?));
            } else {
                items.push(self.value()?);
            }
            self.skip();
            match self.text.get(self.at) {
                Some(b',') => self.at += 1,
                Some(&b) if b == close => {}
                _ => return Err(self.error("expected `,`")),
            }
        }
        self.depth -= 1;
        Ok(if object { Kind::Object(members) } else { Kind::Array(items) })
    }

    fn string(&mut self) -> Result<String, String> {
        let start = self.at;
        self.at += 1;
        while self.at < self.text.len() {
            match self.text[self.at] {
                b'\\' => self.at += 2,
                b'"' => {
                    self.at += 1;
                    let raw = std::str::from_utf8(&self.text[start..self.at])
                        .map_err(|_| self.error("invalid UTF-8"))?;
                    return match tx0_json::parse(raw) {
                        Ok(tx0_json::Value::String(s)) => Ok(s),
                        _ => Err(self.error("invalid string")),
                    };
                }
                _ => self.at += 1,
            }
        }
        Err(self.error("unclosed string"))
    }
}

/// An insertion: the new text, and the piece that was inserted.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Inserted {
    pub(crate) text: String,
    pub(crate) fragment: String,
}

/// What [`ensure`] found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The key is there already, with whatever value; it is left alone.
    Present,
    Inserted(Inserted),
    /// The path runs into something that is not an object.
    Blocked(String),
}

/// Makes sure the object at `path` has `key`: if it has not, inserts it with `value`,
/// creating the objects on the way. An existing key is never touched.
pub(crate) fn ensure(text: &str, path: &[&str], key: &str, value: &Json) -> Result<Outcome, String> {
    if text.trim().is_empty() {
        let mut nested = value.clone();
        for name in std::iter::once(key).chain(path.iter().rev().copied()) {
            nested = Json::Object(vec![(name.to_owned(), nested)]);
        }
        let rendered = format!("{}\n", nested.render("", "  ", false));
        return Ok(Outcome::Inserted(Inserted { text: rendered.clone(), fragment: rendered }));
    }
    let root = parse(text)?;
    let mut node = &root;
    for (depth, name) in path.iter().enumerate() {
        if !matches!(node.kind, Kind::Object(_)) {
            return Ok(Outcome::Blocked(format!("`{}` is not an object", path[..depth].join("."))));
        }
        let Some(next) = node.get(name) else {
            let mut nested = Json::Object(vec![(key.to_owned(), value.clone())]);
            for inner in path[depth + 1..].iter().rev() {
                nested = Json::Object(vec![((*inner).to_owned(), nested)]);
            }
            return Ok(Outcome::Inserted(insert(text, node, Some(name), &nested)));
        };
        node = next;
    }
    match &node.kind {
        Kind::Object(_) if node.get(key).is_some() => Ok(Outcome::Present),
        Kind::Object(_) => Ok(Outcome::Inserted(insert(text, node, Some(key), value))),
        _ => Ok(Outcome::Blocked(format!("`{}` is not an object", path.join(".")))),
    }
}

/// Makes sure the array at `path` has an element whose text contains `marker`: if not,
/// inserts `element` at its start, creating the array and the objects on the way.
pub(crate) fn ensure_element(
    text: &str,
    path: &[&str],
    marker: &str,
    element: &Json,
) -> Result<Outcome, String> {
    let (last, objects) = path.split_last().expect("a path to an array");
    if !text.trim().is_empty() {
        let root = parse(text)?;
        let mut node = &root;
        for name in path {
            match node.get(name) {
                Some(next) => node = next,
                None => return ensure(text, objects, last, &Json::Array(vec![element.clone()])),
            }
        }
        return match &node.kind {
            Kind::Array(items) => {
                if items.iter().any(|item| text[item.start..item.end].contains(marker)) {
                    Ok(Outcome::Present)
                } else {
                    Ok(Outcome::Inserted(insert(text, node, None, element)))
                }
            }
            _ => Ok(Outcome::Blocked(format!("`{}` is not an array", path.join(".")))),
        };
    }
    ensure(text, objects, last, &Json::Array(vec![element.clone()]))
}

/// Inserts a member (with `key`) or an element at the start of the object or array `node`.
fn insert(text: &str, node: &Node, key: Option<&str>, value: &Json) -> Inserted {
    let open = node.start;
    let body = &text[open + 1..node.end - 1];
    let first = match &node.kind {
        Kind::Object(members) => members.first().map(|(_, at, _)| *at),
        Kind::Array(items) => items.first().map(|item| item.start),
        _ => None,
    };
    let own = line_indent(text, open);
    let unit = indent_unit(text);
    let head = |indent: &str, inline: bool| match key {
        Some(key) => {
            let mut out = String::new();
            quote_into(&mut out, key);
            out.push_str(": ");
            out.push_str(&value.render(indent, &unit, inline));
            out
        }
        None => value.render(indent, &unit, inline),
    };
    let (at, fragment) = if let Some(first) = first {
        let between = &text[open + 1..first];
        if let Some(newline) = between.find('\n') {
            // On a line of its own, after the line of the opening brace.
            let indent = line_indent(text, first);
            (open + 1 + newline + 1, format!("{indent}{},\n", head(&indent, false)))
        } else {
            (open + 1, format!("{}, ", head("", true)))
        }
    } else {
        let inner = format!("{own}{unit}");
        let close = if body.contains('\n') { String::new() } else { format!("\n{own}") };
        (open + 1, format!("\n{inner}{}{close}", head(&inner, false)))
    };
    let mut out = String::with_capacity(text.len() + fragment.len());
    out.push_str(&text[..at]);
    out.push_str(&fragment);
    out.push_str(&text[at..]);
    Inserted { text: out, fragment }
}

/// The whitespace at the start of the line that holds `at`.
fn line_indent(text: &str, at: usize) -> String {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    text[start..].chars().take_while(|c| *c == ' ' || *c == '\t').collect()
}

/// The indentation the file uses per level: the smallest indentation of a line, tabs if
/// the lines start with tabs, two spaces if nothing is indented.
fn indent_unit(text: &str) -> String {
    let mut smallest: Option<usize> = None;
    for line in text.lines() {
        if line.starts_with('\t') {
            return "\t".to_owned();
        }
        let spaces = line.len() - line.trim_start_matches(' ').len();
        if spaces > 0 && spaces < line.len() {
            smallest = Some(smallest.map_or(spaces, |s| s.min(spaces)));
        }
    }
    " ".repeat(smallest.unwrap_or(2))
}

#[cfg(test)]
mod tests {
    use super::{Json, Outcome, ensure, ensure_element, parse};

    fn server() -> Json {
        Json::object(&[("command", Json::str("tx0")), ("args", Json::Array(vec![Json::str("mcp")]))])
    }

    fn inserted(outcome: Outcome) -> (String, String) {
        match outcome {
            Outcome::Inserted(i) => (i.text, i.fragment),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn comments_and_trailing_commas_are_read() {
        let text = "// head\n{ /* a */ \"a\": [1, 2,], \"b\": {\"c\": \"d\",}, }\n";
        let node = parse(text).unwrap();
        assert_eq!(node.get("b").and_then(|b| b.get("c")).map(|c| c.text(text)), Some("\"d\""));
        assert!(parse("{\"a\": }").is_err());
        assert!(parse("{\"a\": 1} x").is_err());
        assert!(parse("[").is_err());
    }

    #[test]
    fn a_member_goes_first_and_keeps_the_layout() {
        let text = "{\n    // servers\n    \"mcpServers\": {\n        \"other\": { \"command\": \"x\" } // keep\n    }\n}\n";
        let (out, fragment) = inserted(ensure(text, &["mcpServers"], "tx0", &server()).unwrap());
        assert_eq!(
            out,
            "{\n    // servers\n    \"mcpServers\": {\n        \"tx0\": {\n            \"command\": \"tx0\",\n            \"args\": [\"mcp\"]\n        },\n        \"other\": { \"command\": \"x\" } // keep\n    }\n}\n"
        );
        assert_eq!(out.replacen(&fragment, "", 1), text, "removing the fragment undoes it");
        assert!(parse(&out).is_ok());
        assert_eq!(ensure(&out, &["mcpServers"], "tx0", &server()).unwrap(), Outcome::Present);
    }

    #[test]
    fn missing_objects_are_created_on_the_way() {
        let text = "{\n\t\"theme\": \"dark\"\n}";
        let (out, fragment) = inserted(ensure(text, &["mcpServers"], "tx0", &server()).unwrap());
        assert!(out.starts_with("{\n\t\"mcpServers\": {\n\t\t\"tx0\": {\n\t\t\t\"command\""), "{out}");
        assert_eq!(out.replacen(&fragment, "", 1), text);
        for text in ["{}", "{\n}\n", "{ /* nothing */ }"] {
            let (out, fragment) = inserted(ensure(text, &["a"], "tx0", &server()).unwrap());
            assert!(parse(&out).unwrap().get("a").and_then(|a| a.get("tx0")).is_some(), "{out}");
            assert_eq!(out.replacen(&fragment, "", 1), text);
        }
        let (out, _) = inserted(ensure("{\"x\": 1}", &[], "tx0", &server()).unwrap());
        assert_eq!(out, "{\"tx0\": { \"command\": \"tx0\", \"args\": [\"mcp\"] }, \"x\": 1}");
        let (out, _) = inserted(ensure("", &["s"], "tx0", &server()).unwrap());
        assert!(parse(&out).unwrap().get("s").is_some());
        assert!(matches!(ensure("{\"s\": 3}", &["s"], "tx0", &server()).unwrap(), Outcome::Blocked(_)));
        assert!(matches!(ensure("[]", &["s"], "tx0", &server()).unwrap(), Outcome::Blocked(_)));
    }

    #[test]
    fn an_element_is_added_once() {
        let hook = Json::object(&[("command", Json::str("tx0 hook"))]);
        let text = "{\"hooks\": {\"PostToolUse\": [{\"command\": \"other\"}]}}";
        let (out, fragment) =
            inserted(ensure_element(text, &["hooks", "PostToolUse"], "tx0 hook", &hook).unwrap());
        assert_eq!(out.replacen(&fragment, "", 1), text);
        assert_eq!(
            ensure_element(&out, &["hooks", "PostToolUse"], "tx0 hook", &hook).unwrap(),
            Outcome::Present
        );
        let (out, _) = inserted(ensure_element("{}", &["hooks", "PostToolUse"], "tx0 hook", &hook).unwrap());
        let node = parse(&out).unwrap();
        assert!(node.get("hooks").and_then(|h| h.get("PostToolUse")).is_some(), "{out}");
    }
}
