//! A typed view of YAML trees for the rules: mappings, sequences and scalars with their
//! values decoded, and what each document of a file is.

use tx0_syntax::{SyntaxNode, SyntaxTree};
use tx0_yaml::kind::*;

/// A YAML node: a mapping, a sequence, a scalar or an alias.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Node<'a>(pub(crate) SyntaxNode<'a>);

/// The value node inside a KEY, VALUE, `SEQUENCE_ITEM` or DOCUMENT, past its properties.
pub(crate) fn inner(container: SyntaxNode<'_>) -> Option<Node<'_>> {
    container
        .children()
        .find(|n| {
            matches!(
                n.kind(),
                BLOCK_MAPPING | FLOW_MAPPING | BLOCK_SEQUENCE | FLOW_SEQUENCE | SCALAR | ALIAS_NODE
            )
        })
        .map(Node)
}

impl<'a> Node<'a> {
    pub(crate) fn syntax(self) -> SyntaxNode<'a> {
        self.0
    }

    pub(crate) fn is_mapping(self) -> bool {
        matches!(self.0.kind(), BLOCK_MAPPING | FLOW_MAPPING)
    }

    pub(crate) fn is_sequence(self) -> bool {
        matches!(self.0.kind(), BLOCK_SEQUENCE | FLOW_SEQUENCE)
    }

    /// The entries of a mapping: key text, the entry node, and the value.
    pub(crate) fn entries(self) -> impl Iterator<Item = Entry<'a>> {
        let mapping = self.is_mapping();
        self.0.children().filter(move |n| mapping && n.kind() == MAPPING_ENTRY).map(|entry| {
            let key = entry.child(KEY).and_then(inner).and_then(Node::scalar).unwrap_or_default();
            let value = entry.child(VALUE).and_then(inner);
            Entry { key, node: entry, value }
        })
    }

    /// The value of a key of a mapping.
    pub(crate) fn get(self, key: &str) -> Option<Node<'a>> {
        self.entries().find(|e| e.key == key).and_then(|e| e.value)
    }

    /// The entry of a key, for reporting at the key.
    pub(crate) fn entry(self, key: &str) -> Option<Entry<'a>> {
        self.entries().find(|e| e.key == key)
    }

    /// A path of keys: `get_path(&["spec", "template"])`.
    pub(crate) fn path(self, keys: &[&str]) -> Option<Node<'a>> {
        keys.iter().try_fold(self, |node, key| node.get(key))
    }

    /// The items of a sequence.
    pub(crate) fn items(self) -> impl Iterator<Item = Node<'a>> {
        let sequence = self.is_sequence();
        self.0.children().filter(move |n| sequence && n.kind() == SEQUENCE_ITEM).filter_map(inner)
    }

    /// The value of a scalar, decoded.
    pub(crate) fn scalar(self) -> Option<String> {
        if self.0.kind() != SCALAR {
            return None;
        }
        let tokens: Vec<_> = self.0.child_tokens().collect();
        let first = tokens.first()?;
        let text = |t: tx0_syntax::SyntaxToken<'_>| String::from_utf8_lossy(t.text()).into_owned();
        Some(match first.kind() {
            PLAIN => tokens.iter().map(|t| text(*t).trim().to_owned()).collect::<Vec<_>>().join(" "),
            SINGLE_QUOTED => fold(text(*first).trim_matches('\'')).replace("''", "'"),
            DOUBLE_QUOTED => unescape(&fold(
                text(*first).strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(""),
            )),
            BLOCK_SCALAR => block(&text(*first)),
            _ => text(*first),
        })
    }

    /// Whether the node is a scalar equal to `value`, comparing booleans as YAML 1.1 and
    /// 1.2 both read them.
    pub(crate) fn is(self, value: &str) -> bool {
        self.scalar().is_some_and(|s| s == value)
    }

    pub(crate) fn is_true(self) -> bool {
        self.scalar()
            .is_some_and(|s| matches!(s.as_str(), "true" | "True" | "TRUE" | "yes" | "Yes" | "on" | "On"))
    }

    pub(crate) fn is_false(self) -> bool {
        self.scalar()
            .is_some_and(|s| matches!(s.as_str(), "false" | "False" | "FALSE" | "no" | "No" | "off" | "Off"))
    }

    /// The scalars of a sequence, or the scalar itself.
    pub(crate) fn strings(self) -> Vec<String> {
        if self.is_sequence() {
            self.items().filter_map(Node::scalar).collect()
        } else {
            self.scalar().into_iter().collect()
        }
    }
}

/// An entry of a mapping.
#[derive(Clone, Debug)]
pub(crate) struct Entry<'a> {
    pub(crate) key: String,
    pub(crate) node: SyntaxNode<'a>,
    pub(crate) value: Option<Node<'a>>,
}

impl<'a> Entry<'a> {
    pub(crate) fn key_node(&self) -> SyntaxNode<'a> {
        self.node.child(KEY).unwrap_or(self.node)
    }
}

fn fold(text: &str) -> String {
    let mut out = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(if i > 0 { line.trim_start() } else { line });
    }
    out
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn block(text: &str) -> String {
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    let body: Vec<&str> = lines.collect();
    let indent = body
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let stripped: Vec<&str> = body.iter().map(|l| l.get(indent..).unwrap_or("")).collect();
    if header.starts_with('>') { stripped.join(" ") } else { stripped.join("\n") }
}

/// Whether a file holds the syntax of a template language: `{{` (but not `${{`, the
/// expressions of workflows) or `{%`, outside comments, quoted strings and block scalars,
/// where it is text like any other, as in an example in a comment of a `values.yaml` or the
/// template of an alert in a `ConfigMap`. Such a file is YAML only after it is rendered.
pub(crate) fn template_syntax(tree: &SyntaxTree) -> bool {
    let text = tree.text();
    let opens = |i: usize, w: &[u8]| (w == b"{{" && (i == 0 || text[i - 1] != b'$')) || w == b"{%";
    if !text.windows(2).enumerate().any(|(i, w)| opens(i, w)) {
        return false;
    }
    // The pieces of the file in order, each up to the start of the next: tokens, and the
    // whitespace and comments between them; whether each is text.
    let mut pieces: Vec<(u32, bool)> = tree
        .tokens()
        .iter()
        .map(|t| (t.start, matches!(t.kind, SINGLE_QUOTED | DOUBLE_QUOTED | BLOCK_SCALAR)))
        .chain(tree.trivia().iter().map(|t| (t.start, t.kind == COMMENT)))
        .collect();
    pieces.sort_unstable_by_key(|(start, _)| *start);
    text.windows(2).enumerate().any(|(i, w)| {
        if !opens(i, w) {
            return false;
        }
        let at = u32::try_from(i).unwrap_or(u32::MAX);
        let piece = pieces.partition_point(|(start, _)| *start <= at).checked_sub(1);
        !piece.is_some_and(|p| pieces[p].1)
    })
}

/// What a document of a file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Kubernetes,
    Workflow,
    Action,
    Compose,
    Other,
}

/// The documents of a file with their kind.
#[derive(Debug, Default)]
pub(crate) struct Documents {
    pub(crate) documents: Vec<(tx0_syntax::NodeId, Kind)>,
    /// Whether the file has the template syntax of Helm or a similar tool.
    pub(crate) templated: bool,
}

impl Documents {
    pub(crate) fn new(tree: &SyntaxTree, path: &str) -> Self {
        let templated = template_syntax(tree);
        let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
        let workflow_path = path.contains(".github/workflows/");
        let compose_name = name.starts_with("docker-compose")
            || name.starts_with("compose.")
            || name.starts_with("compose-");
        let action_name = name == "action.yml" || name == "action.yaml";
        let documents = tree
            .root()
            .children()
            .filter(|n| n.kind() == DOCUMENT)
            .map(|document| {
                let kind = match inner(document) {
                    Some(top) if top.is_mapping() => {
                        if workflow_path && top.get("jobs").is_some() {
                            Kind::Workflow
                        } else if action_name && top.get("runs").is_some() {
                            Kind::Action
                        } else if top.get("apiVersion").is_some_and(|v| v.scalar().is_some())
                            && top.get("kind").is_some_and(|v| v.scalar().is_some())
                        {
                            Kind::Kubernetes
                        } else if top.get("services").is_some_and(Node::is_mapping)
                            && (compose_name || compose_like(top))
                        {
                            Kind::Compose
                        } else {
                            Kind::Other
                        }
                    }
                    _ => Kind::Other,
                };
                (document.id(), kind)
            })
            .collect();
        Self { documents, templated }
    }
}

/// Whether a mapping with `services` looks like a Compose file: its services have an
/// image or a build.
fn compose_like(top: Node<'_>) -> bool {
    top.get("services").is_some_and(|services| {
        let mut entries = services.entries().peekable();
        entries.peek().is_some()
            && entries.all(|e| e.value.is_some_and(|v| v.get("image").is_some() || v.get("build").is_some()))
    })
}

#[cfg(test)]
mod tests {
    use super::template_syntax;

    #[test]
    fn template_syntax_outside_comments_strings_and_block_scalars() {
        let templated = |text: &str| template_syntax(&tx0_yaml::parse(text.as_bytes()));
        assert!(templated("name: {{ .Release.Name }}\n"));
        assert!(templated("{{- if .Values.enabled }}\na: 1\n{{- end }}\n"));
        assert!(templated("{{/* a comment of the template */}}\na: 1\n"));
        assert!(templated("a: {% if x %}1{% endif %}\n"));
        assert!(templated("a: x-{{ .Values.y }}\n"));
        assert!(!templated("a: 1\n# example: {{ .Release.Name }}\n"));
        assert!(!templated("name: \"{{ .Release.Name }}\"\nother: '{{ x }}'\n"));
        assert!(!templated("data:\n  t: |\n    {{ .CommonLabels.alertname }}\n  u: >\n    {{ x }}\nb: 2\n"));
        assert!(!templated("run: echo ${{ github.sha }}\n"));
        assert!(!templated("a: 1\n"));
    }
}
