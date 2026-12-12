//! What the rules read from a Dockerfile: instructions with their words, the stages of the
//! build, and the simple commands of shell form `RUN` instructions.

use tx0_dockerfile::kind::*;
pub(crate) use tx0_shell::split::{Command, commands, unquote};
use tx0_syntax::{SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree};

/// The instructions of a file in order, without the ones ONBUILD wraps.
pub(crate) fn instructions(tree: &SyntaxTree) -> impl Iterator<Item = SyntaxNode<'_>> {
    tree.root().children().filter(|n| n.kind() != SyntaxKind::ERROR)
}

/// The text of a token as a string.
pub(crate) fn text(token: SyntaxToken<'_>) -> String {
    String::from_utf8_lossy(token.text()).into_owned()
}

/// The words of an instruction after its keyword and flags, as written.
pub(crate) fn words(node: SyntaxNode<'_>) -> Vec<String> {
    node.descendants()
        .filter(|n| matches!(n.kind(), SHELL_FORM | KEY_VALUE | IMAGE | ALIAS))
        .flat_map(|n| n.child_tokens().filter(|t| t.kind() == WORD).map(text).collect::<Vec<_>>())
        .chain(node.child_tokens().filter(|t| t.kind() == WORD).map(text))
        .collect()
}

/// The flags of an instruction as name and value: `--from=build` is `("from", "build")`.
pub(crate) fn flags(node: SyntaxNode<'_>) -> Vec<(String, String, SyntaxNode<'_>)> {
    node.children()
        .filter(|n| n.kind() == FLAG)
        .filter_map(|flag| {
            let word = text(flag.first_token()?);
            let body = word.strip_prefix("--")?;
            let (name, value) = body.split_once('=').unwrap_or((body, ""));
            Some((name.to_ascii_lowercase(), unquote(value), flag))
        })
        .collect()
}

/// The strings of an exec form, decoded, or `None` for an instruction in shell form.
pub(crate) fn exec_form(node: SyntaxNode<'_>) -> Option<Vec<String>> {
    let form = node.child(EXEC_FORM)?;
    Some(form.child_tokens().filter(|t| t.kind() == STRING).map(|t| json_string(&text(t))).collect())
}

fn json_string(quoted: &str) -> String {
    let inner = quoted.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(quoted);
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The command a RUN instruction runs, as shell text: the words of its shell form and the
/// bodies of its here-documents, or the strings of its exec form.
pub(crate) fn run_script(node: SyntaxNode<'_>) -> String {
    if let Some(strings) = exec_form(node) {
        return strings.join(" ");
    }
    let mut script = String::new();
    if let Some(form) = node.child(SHELL_FORM) {
        let words: Vec<String> = form.child_tokens().filter(|t| t.kind() == WORD).map(text).collect();
        script.push_str(&words.join(" "));
    }
    for body in node.child_tokens().filter(|t| t.kind() == HEREDOC_BODY) {
        let body = text(body);
        // The last line is the delimiter.
        let content = body.rsplit_once('\n').map_or("", |(content, _)| content);
        script.push('\n');
        script.push_str(content);
    }
    script
}

/// One stage of a build: its FROM instruction, base image, name and instructions.
#[derive(Debug)]
pub(crate) struct Stage {
    pub(crate) from: tx0_syntax::NodeId,
    pub(crate) image: String,
    pub(crate) alias: Option<String>,
    pub(crate) instructions: Vec<tx0_syntax::NodeId>,
}

/// The stages of a build, and the ARG instructions before the first FROM.
#[derive(Debug, Default)]
pub(crate) struct Build {
    pub(crate) stages: Vec<Stage>,
    /// Default values of the arguments declared before the first FROM.
    pub(crate) global_args: Vec<(String, String)>,
    /// Whether the file has template syntax of another tool, such as `{{ }}`, `%%` or the
    /// `<% %>` of Groovy, ERB and JSP templates.
    pub(crate) templated: bool,
}

impl Build {
    pub(crate) fn new(tree: &SyntaxTree) -> Self {
        let mut build = Self::default();
        let source = tree.text();
        build.templated =
            [&b"{{"[..], b"{%", b"%%", b"@@", b"<%"].iter().any(|marker| contains(source, marker));
        for node in instructions(tree) {
            match node.kind() {
                FROM_INSTR => {
                    let image = node
                        .child(IMAGE)
                        .and_then(tx0_syntax::SyntaxNode::first_token)
                        .map(text)
                        .unwrap_or_default();
                    let alias = node
                        .child(ALIAS)
                        .and_then(|a| a.child_tokens().filter(|t| t.kind() == WORD).nth(1))
                        .map(|t| text(t).to_ascii_lowercase());
                    build.stages.push(Stage { from: node.id(), image, alias, instructions: Vec::new() });
                }
                ARG_INSTR if build.stages.is_empty() => {
                    for word in words(node) {
                        let (name, value) = word.split_once('=').unwrap_or((&word, ""));
                        build.global_args.push((name.to_owned(), unquote(value)));
                    }
                }
                _ => {
                    if let Some(stage) = build.stages.last_mut() {
                        stage.instructions.push(node.id());
                    }
                }
            }
        }
        build
    }

    /// The image of a FROM after substituting the defaults of global arguments.
    pub(crate) fn resolved_image(&self, image: &str) -> String {
        let mut out = image.to_owned();
        for (name, value) in &self.global_args {
            out = out.replace(&format!("${{{name}}}"), value).replace(&format!("${name}"), value);
        }
        out
    }

    /// Whether a name refers to an earlier stage.
    pub(crate) fn is_stage(&self, name: &str, before: usize) -> bool {
        let lower = name.to_ascii_lowercase();
        self.stages[..before].iter().any(|s| s.alias.as_deref() == Some(lower.as_str()))
            || lower.parse::<usize>().is_ok_and(|i| i < before)
    }
}

pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::unquote;

    #[test]
    fn quotes_are_removed() {
        assert_eq!(unquote("A=\"x y\""), "A=x y");
        assert_eq!(unquote("'a\\b'"), "a\\b");
    }
}
