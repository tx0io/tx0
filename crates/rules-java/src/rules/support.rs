//! Questions that the rules on smells, metrics, conventions and security patterns share.

use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{
    ANNOTATION, BINARY_EXPR, BLOCK, CLASS_BODY, COMPACT_CONSTRUCTOR_DECL, CONSTRUCTOR_DECL, INITIALIZER,
    LAMBDA_EXPR, LITERAL, METHOD_DECL, MODIFIERS, NAME, NAME_REF, STRING_LITERAL, TEXT_BLOCK,
};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::info;
use crate::syntax::{Call, operation, unparen};

/// Metadata of a rule with parameters.
pub(crate) fn info_with(
    name: &str,
    tier: Tier,
    level: Level,
    tags: &[&str],
    summary: &str,
    params: &[(&str, ParamValue, &str)],
) -> RuleInfo {
    let mut info = info(name, tier, level, tags, summary);
    info.params = params
        .iter()
        .map(|(name, default, description)| Param {
            name: (*name).to_owned(),
            default: default.clone(),
            description: (*description).to_owned(),
        })
        .collect();
    info
}

/// An integer parameter as a count, with negative values read as 0.
pub(crate) fn limit(cx: &tx0_rule::Context<'_>, name: &str) -> usize {
    usize::try_from(cx.integer(name)).unwrap_or(0)
}

/// Declarations whose body is code: methods, constructors and initializers.
pub(crate) const CODE_OWNERS: [SyntaxKind; 4] =
    [METHOD_DECL, CONSTRUCTOR_DECL, COMPACT_CONSTRUCTOR_DECL, INITIALIZER];

/// The method, constructor, initializer or lambda whose code contains a node.
pub(crate) fn enclosing_code(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| CODE_OWNERS.contains(&a.kind()) || a.kind() == LAMBDA_EXPR)
}

/// The declared name of a declaration, as text.
pub(crate) fn name_of(decl: SyntaxNode<'_>) -> Option<&str> {
    decl.child(NAME)
        .and_then(tx0_syntax::SyntaxNode::first_token)
        .and_then(|t| std::str::from_utf8(t.text()).ok())
}

/// The value of a string literal without escapes beyond the simple ones; `None` for
/// anything but a plain string literal, or one with a Unicode or octal escape.
pub(crate) fn string_value(expr: SyntaxNode<'_>) -> Option<String> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    let token = expr.first_token().filter(|t| t.kind() == STRING_LITERAL)?;
    let text = std::str::from_utf8(token.text()).ok()?;
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            's' => ' ',
            '"' => '"',
            '\'' => '\'',
            '\\' => '\\',
            _ => return None,
        });
    }
    Some(out)
}

/// Whether an expression is a string literal or text block.
pub(crate) fn is_string_literal(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL
        && expr.first_token().is_some_and(|t| t.kind() == STRING_LITERAL || t.kind() == TEXT_BLOCK)
}

/// The operands of a chain of `+`, left to right, without parentheses.
pub(crate) fn concat_operands(expr: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let mut out = Vec::new();
    collect_concat(unparen(expr), &mut out);
    out
}

fn collect_concat<'a>(expr: SyntaxNode<'a>, out: &mut Vec<SyntaxNode<'a>>) {
    // Concatenations nest to the left, as deep as they are long, so this keeps its own stack.
    let mut stack = vec![expr];
    while let Some(node) = stack.pop() {
        if node.kind() == BINARY_EXPR
            && let Some(op) = operation(node)
            && op.operator == "+"
        {
            stack.push(unparen(op.right));
            stack.push(unparen(op.left));
            continue;
        }
        out.push(node);
    }
}

/// Whether an expression builds a string at run time from a literal and something that is
/// not a constant: a `+` chain with a string literal and an operand that is neither a
/// literal nor a name written as a constant (`UPPER_CASE`), or a call of `String.format`,
/// `formatted` or `concat`.
pub(crate) fn built_string(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == BINARY_EXPR {
        let operands = concat_operands(expr);
        if operands.len() < 2 || !operands.iter().any(|o| is_string_literal(*o)) {
            return false;
        }
        return operands.iter().any(|o| !is_string_literal(*o) && !constant_like(*o));
    }
    if let Some(call) = Call::of(expr) {
        let format = call.named("format")
            && call.receiver.is_some_and(|r| r.kind() == NAME_REF && r.text() == b"String")
            && call.arguments().skip(1).any(|a| !constant_like(a));
        let formatted = (call.named("formatted") || call.named("concat"))
            && call.receiver.is_some_and(is_string_literal)
            && call.arguments().any(|a| !constant_like(a));
        return format || formatted;
    }
    false
}

/// Whether an expression is a literal or a name written like a constant.
fn constant_like(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == LITERAL {
        return true;
    }
    let token = if expr.kind() == NAME_REF {
        expr.first_token()
    } else if expr.kind() == tx0_java::kind::FIELD_ACCESS {
        expr.last_token()
    } else {
        None
    };
    token.is_some_and(|t| {
        let text = t.text();
        text.len() > 1
            && text[0].is_ascii_uppercase()
            && text.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
    })
}

/// Whether a declaration carries an annotation, with a simple name among `names` if given.
pub(crate) fn annotated(decl: SyntaxNode<'_>, names: &[&str]) -> bool {
    let Some(modifiers) = decl.child(MODIFIERS) else { return false };
    modifiers
        .children()
        .filter(|c| c.kind() == ANNOTATION)
        .any(|a| names.is_empty() || annotation_name(a).is_some_and(|n| names.contains(&n)))
}

/// The simple name of an annotation, the last part of its qualified name.
pub(crate) fn annotation_name(annotation: SyntaxNode<'_>) -> Option<&str> {
    let qualified = annotation.child(tx0_java::kind::QUALIFIED_NAME)?;
    let last = qualified.last_token()?;
    std::str::from_utf8(last.text()).ok()
}

/// Whether a declaration has the given modifier keyword.
pub(crate) fn has_modifier(decl: SyntaxNode<'_>, keyword: SyntaxKind) -> bool {
    decl.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == keyword))
}

/// Whether a block holds nothing: no statements and no comments.
pub(crate) fn empty_block(block: SyntaxNode<'_>) -> bool {
    block.kind() == BLOCK && block.first_child().is_none() && !has_comment(block)
}

/// Whether there is a comment anywhere inside a node, after its first token.
pub(crate) fn has_comment(node: SyntaxNode<'_>) -> bool {
    node.tokens()
        .skip(1)
        .any(|t| t.leading_trivia().any(|p| matches!(p.class(), tx0_syntax::TriviaClass::Comment)))
}

/// The starts of the lines of a file, to find the line of an offset quickly.
pub(crate) struct Lines(Vec<u32>);

impl Lines {
    /// The lines of the file a rule is checking, shared by the rules that ask.
    pub(crate) fn of(cx: &tx0_rule::Context<'_>) -> std::rc::Rc<Self> {
        cx.shared(|tree| {
            let newlines = tree.text().iter().enumerate().filter(|(_, b)| **b == b'\n').map(|(i, _)| i + 1);
            Self(std::iter::once(0).chain(newlines).map(|i| u32::try_from(i).unwrap_or(u32::MAX)).collect())
        })
    }

    /// The line of an offset, counting from 0.
    pub(crate) fn line(&self, offset: u32) -> usize {
        self.0.partition_point(|&start| start <= offset).saturating_sub(1)
    }

    /// The number of lines of a node that hold code, rather than only comments or blanks.
    pub(crate) fn code(&self, node: SyntaxNode<'_>) -> usize {
        let mut count = 0;
        let mut last = usize::MAX;
        for token in node.tokens() {
            if token.text().is_empty() {
                continue;
            }
            let line = self.line(token.text_range().start);
            if line != last {
                count += 1;
                last = line;
            }
        }
        count
    }
}

/// Whether a call's receiver is written as the simple or qualified name `class`, such as
/// `MessageDigest` in `MessageDigest.getInstance(...)`, and is not a variable of this file.
pub(crate) fn receiver_is(scopes: &crate::scope::Scopes<'_>, call: &Call<'_>, class: &str) -> bool {
    let Some(receiver) = call.receiver.map(unparen) else { return false };
    let token = match receiver.kind() {
        k if k == NAME_REF => {
            if scopes.resolve(receiver) != crate::scope::Target::Unknown {
                return false;
            }
            receiver.first_token()
        }
        k if k == tx0_java::kind::FIELD_ACCESS => receiver.last_token(),
        _ => None,
    };
    token.is_some_and(|t| t.text() == class.as_bytes())
}

/// The calls of a file with one of the given names, in text order.
pub(crate) fn calls_named<'a>(cx: &tx0_rule::Context<'a>, names: &[&str]) -> Vec<(SyntaxNode<'a>, Call<'a>)> {
    let tree = cx.tree();
    let index = cx.shared(|tree| {
        CallIndex(NameIndex::new(tree, cx.nodes_of(tx0_java::kind::METHOD_CALL), tx0_java::kind::METHOD_CALL))
    });
    let mut out: Vec<(SyntaxNode<'a>, Call<'a>)> = names
        .iter()
        .flat_map(|name| index.0.find(tree, name.as_bytes()))
        .filter_map(|node| Call::of(node).map(|call| (node, call)))
        .collect();
    out.sort_by_key(|(node, _)| node.id());
    out
}

/// The instance creations of a file whose class has one of the given simple names, as
/// `Cookie` for `new Cookie(...)` and `new javax.servlet.http.Cookie(...)`.
pub(crate) fn news_of<'a>(cx: &tx0_rule::Context<'a>, classes: &[&str]) -> Vec<SyntaxNode<'a>> {
    let tree = cx.tree();
    let index = cx.shared(|tree| {
        NewIndex(NameIndex::new(tree, cx.nodes_of(tx0_java::kind::NEW_EXPR), tx0_java::kind::NEW_EXPR))
    });
    let mut out: Vec<SyntaxNode<'a>> =
        classes.iter().flat_map(|name| index.0.find(tree, name.as_bytes())).collect();
    out.sort_by_key(|node| node.id());
    out
}

/// The method calls of a file by name, kept apart from [`NewIndex`] since shared facts are
/// told apart by their type.
struct CallIndex(NameIndex);

/// The instance creations of a file by the simple name of their class.
struct NewIndex(NameIndex);

/// The method calls or instance creations of a file, by the name of the method or the
/// simple name of the class, so that a rule looking for a few names does not visit them all.
pub(crate) struct NameIndex {
    /// The name token and the node, sorted by the text of the name.
    entries: Vec<(tx0_syntax::TokenId, tx0_syntax::NodeId)>,
}

impl NameIndex {
    fn new<'a>(
        tree: &tx0_syntax::SyntaxTree,
        nodes: impl Iterator<Item = SyntaxNode<'a>>,
        kind: tx0_syntax::SyntaxKind,
    ) -> Self {
        let mut entries: Vec<_> =
            nodes.filter_map(|node| Some((index_name(node, kind)?, node.id()))).collect();
        entries.sort_by(|a, b| tree.token(a.0).text().cmp(tree.token(b.0).text()));
        Self { entries }
    }

    fn find<'a>(&self, tree: &'a tx0_syntax::SyntaxTree, name: &[u8]) -> Vec<SyntaxNode<'a>> {
        let start = self.entries.partition_point(|e| tree.token(e.0).text() < name);
        self.entries[start..]
            .iter()
            .take_while(|e| tree.token(e.0).text() == name)
            .map(|e| tree.node(e.1))
            .collect()
    }
}

/// The name token a node is indexed by: the method name of a call, or the last name of the
/// class of an instance creation.
fn index_name(node: SyntaxNode<'_>, kind: tx0_syntax::SyntaxKind) -> Option<tx0_syntax::TokenId> {
    if kind == tx0_java::kind::NEW_EXPR {
        return node
            .child(tx0_java::kind::CLASS_TYPE)?
            .child_tokens()
            .filter(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind()))
            .last()
            .map(tx0_syntax::SyntaxToken::id);
    }
    Call::of(node).map(|c| c.name.id())
}

/// The words of a name in camel case or snake case, in lower case: `apiKeySecret` and
/// `API_KEY_SECRET` give `api`, `key`, `secret`.
pub(crate) fn name_words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }
        let boundary = c.is_uppercase()
            && i > 0
            && (chars[i - 1].is_lowercase()
                || chars[i - 1].is_ascii_digit()
                || (chars[i - 1].is_uppercase() && chars.get(i + 1).is_some_and(|n| n.is_lowercase())));
        if boundary && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
        current.extend(c.to_lowercase());
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// The expression after `=` in a declarator or resource, if any.
pub(crate) fn initializer(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut after_eq = false;
    decl.elements().find_map(|e| match e {
        tx0_syntax::Element::Token(t) if t.kind() == tx0_java::kind::EQ => {
            after_eq = true;
            None
        }
        tx0_syntax::Element::Node(n) if after_eq => Some(n),
        _ => None,
    })
}

/// The cookies a file creates with `new Cookie(...)` of the servlet API or `new
/// HttpCookie(...)` of `java.net` whose flag set
/// by `setter`, such as `setSecure`, is never turned on in the code that creates them. A
/// cookie in a local variable counts as turned on after a call `cookie.setter(x)` with `x`
/// anything but `false`; one that is returned or passed to a method other than `addCookie`
/// may be set up there and is left alone.
pub(crate) fn cookies_without<'a>(
    cx: &tx0_rule::Context<'a>,
    scopes: &crate::scope::Scopes<'a>,
    setter: &str,
) -> Vec<SyntaxNode<'a>> {
    let mut found = Vec::new();
    for expr in news_of(cx, &["Cookie", "HttpCookie"]) {
        let class = expr
            .child(tx0_java::kind::CLASS_TYPE)
            .and_then(tx0_syntax::SyntaxNode::last_token)
            .map(tx0_syntax::SyntaxToken::text);
        let known = match class {
            Some(b"Cookie") => {
                scopes.type_is(b"Cookie", "javax.servlet.http.Cookie")
                    || scopes.type_is(b"Cookie", "jakarta.servlet.http.Cookie")
            }
            _ => scopes.type_is(b"HttpCookie", "java.net.HttpCookie"),
        };
        if !known || expr.child(CLASS_BODY).is_some() {
            continue;
        }
        let parent = expr.parent();
        let Some(decl) = parent.filter(|p| p.kind() == tx0_java::kind::DECLARATOR) else {
            let direct = parent.is_some_and(|p| p.kind() == tx0_java::kind::ARG_LIST)
                && parent
                    .and_then(SyntaxNode::parent)
                    .and_then(Call::of)
                    .is_some_and(|c| c.named("addCookie"));
            if direct {
                found.push(expr);
            }
            continue;
        };
        let Some(code) = enclosing_code(expr) else { continue };
        let uses: Vec<SyntaxNode<'a>> = code
            .descendants()
            .filter(|d| d.kind() == NAME_REF)
            .filter(|d| scopes.variable_of(*d).is_some_and(|v| v.node == decl))
            .collect();
        let mut turned_on = false;
        let mut escapes = false;
        for name in uses {
            let Some(parent) = name.parent() else { continue };
            if let Some(call) = Call::of(parent).filter(|c| c.receiver == Some(name)) {
                if call.named(setter) && !call.arguments().next().is_some_and(is_false) {
                    turned_on = true;
                }
                continue;
            }
            if parent.kind() == tx0_java::kind::ARG_LIST {
                let consumer = parent.parent().and_then(Call::of);
                if !consumer.is_some_and(|c| c.named("addCookie")) {
                    escapes = true;
                }
                continue;
            }
            escapes = true;
        }
        if !turned_on && !escapes {
            found.push(expr);
        }
    }
    found
}

fn is_false(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == tx0_java::kind::FALSE_KW)
}

/// Reports each name that does not match the pattern in the rule's parameter `pattern`.
/// `what` says what the names are, as `method`. A pattern that cannot be read checks
/// nothing.
pub(crate) fn report_names(cx: &mut tx0_rule::Context<'_>, what: &str, names: Vec<SyntaxNode<'_>>) {
    let source = cx.string("pattern");
    let Some(pattern) = super::pattern::Pattern::new(source) else { return };
    for node in names {
        let Some(token) = node.first_token() else { continue };
        let Ok(name) = std::str::from_utf8(token.text()) else { continue };
        if name == "_" || pattern.matches(name) {
            continue;
        }
        cx.report(node, format!("the {what} name `{name}` does not match `{source}`")).emit();
    }
}

/// The parameter of a naming rule.
pub(crate) fn naming_param(default: &str) -> [(&'static str, ParamValue, &'static str); 1] {
    [("pattern", ParamValue::String(default.to_owned()), "the regular expression a whole name must match")]
}

/// The names of the fields of a file: with `constants`, those of constants (`static final`
/// fields of a primitive type or `String`, and the fields of interfaces of these types);
/// otherwise those of fields that are not `static final`. Fields named by the serialization
/// API are left out of both.
pub(crate) fn constant_fields<'a>(cx: &tx0_rule::Context<'a>, constants: bool) -> Vec<SyntaxNode<'a>> {
    use tx0_java::kind::{
        ANNOTATION_TYPE_DECL, CLASS_TYPE, DECLARATOR, FIELD_DECL, FINAL_KW, INTERFACE_DECL, PRIMITIVE_TYPE,
        STATIC_KW,
    };
    let mut out = Vec::new();
    for field in cx.nodes_of(FIELD_DECL) {
        let in_interface = field
            .parent()
            .and_then(SyntaxNode::parent)
            .is_some_and(|d| d.kind() == INTERFACE_DECL || d.kind() == ANNOTATION_TYPE_DECL);
        let static_final = in_interface || (has_modifier(field, STATIC_KW) && has_modifier(field, FINAL_KW));
        let simple = field
            .children()
            .find(|c| c.kind() == PRIMITIVE_TYPE || c.kind() == CLASS_TYPE)
            .is_some_and(|t| {
                t.kind() == PRIMITIVE_TYPE
                    || (t.child_tokens().count() == 1
                        && t.first_token().is_some_and(|n| n.text() == b"String"))
            });
        let wanted = if constants { static_final && simple } else { !static_final };
        if !wanted {
            continue;
        }
        for decl in field.children().filter(|d| d.kind() == DECLARATOR) {
            if decl.child(tx0_java::kind::DIMS).is_some() && constants {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            if name.text() == b"serialVersionUID" || name.text() == b"serialPersistentFields" {
                continue;
            }
            out.push(name);
        }
    }
    out
}

/// An import declaration, taken apart.
pub(crate) struct ImportDecl<'a> {
    pub(crate) node: SyntaxNode<'a>,
    /// The imported name without `.*`, without spaces or comments.
    pub(crate) path: String,
    pub(crate) is_static: bool,
    pub(crate) on_demand: bool,
}

/// The import declarations of a file, in order.
pub(crate) fn imports<'a>(cx: &tx0_rule::Context<'a>) -> Vec<ImportDecl<'a>> {
    use tx0_java::kind::{IMPORT_DECL, QUALIFIED_NAME, STAR};
    cx.nodes_of(IMPORT_DECL)
        .filter_map(|node| {
            let name = node.child(QUALIFIED_NAME)?;
            let path: String = name
                .tokens()
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .collect::<Vec<_>>()
                .concat();
            Some(ImportDecl {
                node,
                path,
                is_static: node.child_token(tx0_java::kind::STATIC_KW).is_some(),
                on_demand: node.child_token(STAR).is_some(),
            })
        })
        .collect()
}

/// An edit that removes a whole declaration and the line break after it.
pub(crate) fn remove_line(text: &str, node: SyntaxNode<'_>) -> tx0_diagnostics::Edit {
    let range = node.text_range();
    let rest = &text[range.end as usize..];
    let spaces = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    let after = &rest[spaces..];
    let newline = if after.starts_with("\r\n") { 2 } else { usize::from(after.starts_with('\n')) };
    let end = range.end + u32::try_from(if newline > 0 { spaces + newline } else { 0 }).unwrap_or(0);
    tx0_diagnostics::Edit { span: tx0_diagnostics::Span::new(range.start, end), replacement: String::new() }
}

/// The words a file uses outside its imports and the name of its package: every identifier,
/// and every word in its documentation comments, where links refer to classes. Kept as
/// ranges of the text, sorted by their words.
pub(crate) struct UsedWords(Vec<(u32, u32)>);

impl UsedWords {
    pub(crate) fn of(cx: &tx0_rule::Context<'_>) -> std::rc::Rc<Self> {
        cx.shared(|tree| {
            use tx0_java::kind::{IMPORT_DECL, PACKAGE_DECL};
            let text = tree.text();
            let mut words: Vec<(u32, u32)> = Vec::new();
            let skip: Vec<(u32, u32)> = tree
                .root()
                .children()
                .filter(|c| c.kind() == IMPORT_DECL || c.kind() == PACKAGE_DECL)
                .filter_map(|c| {
                    if c.kind() == PACKAGE_DECL { c.child(tx0_java::kind::QUALIFIED_NAME) } else { Some(c) }
                })
                .map(|c| (c.text_range().start, c.text_range().end))
                .collect();
            let token_count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
            for i in 0..token_count {
                let token = tree.token(tx0_syntax::TokenId(i));
                for piece in token.leading_trivia() {
                    if piece.kind() != tx0_java::kind::DOC_COMMENT {
                        continue;
                    }
                    let range = piece.text_range();
                    let mut start = None;
                    for at in range.start..=range.end {
                        let word_byte = at < range.end && {
                            let b = text[at as usize];
                            b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
                        };
                        match (word_byte, start) {
                            (true, None) => start = Some(at),
                            (false, Some(s)) => {
                                words.push((s, at - s));
                                start = None;
                            }
                            _ => {}
                        }
                    }
                }
                let range = token.text_range();
                if tx0_java::kind::NAME_TOKENS.contains(token.kind())
                    && !skip.iter().any(|(s, e)| *s <= range.start && range.start < *e)
                {
                    words.push((range.start, range.end - range.start));
                }
            }
            let word = |w: &(u32, u32)| &text[w.0 as usize..(w.0 + w.1) as usize];
            words.sort_unstable_by(|a, b| word(a).cmp(word(b)));
            words.dedup_by(|a, b| word(a) == word(b));
            Self(words)
        })
    }

    /// Whether the file uses a word; `text` is the text of the file.
    pub(crate) fn contains(&self, text: &[u8], word: &[u8]) -> bool {
        self.0.binary_search_by(|w| text[w.0 as usize..(w.0 + w.1) as usize].cmp(word)).is_ok()
    }
}

/// Every identifier of a file and the string literals, for finding out cheaply whether a
/// name occurs somewhere: identifiers as their ranges, sorted by word and then by position;
/// literals by their contents, sorted.
pub(crate) struct Occurrences {
    names: Vec<(u32, u32)>,
    strings: Vec<String>,
}

impl Occurrences {
    pub(crate) fn of(cx: &tx0_rule::Context<'_>) -> std::rc::Rc<Self> {
        cx.shared(|tree| {
            let text = tree.text();
            let mut names = Vec::new();
            let mut strings = Vec::new();
            let token_count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
            for i in 0..token_count {
                let token = tree.token(tx0_syntax::TokenId(i));
                let range = token.text_range();
                if tx0_java::kind::NAME_TOKENS.contains(token.kind()) {
                    names.push((range.start, range.end - range.start));
                } else if token.kind() == STRING_LITERAL {
                    let raw = String::from_utf8_lossy(token.text());
                    strings.push(raw.trim_matches('"').to_owned());
                }
            }
            let word = |w: &(u32, u32)| &text[w.0 as usize..(w.0 + w.1) as usize];
            names.sort_unstable_by(|a, b| word(a).cmp(word(b)).then(a.0.cmp(&b.0)));
            strings.sort_unstable();
            strings.dedup();
            Self { names, strings }
        })
    }

    /// How often `name` occurs as an identifier between the offsets `from` and `to`.
    pub(crate) fn count_in(&self, text: &[u8], name: &[u8], from: u32, to: u32) -> usize {
        let word = |w: &(u32, u32)| &text[w.0 as usize..(w.0 + w.1) as usize];
        let start = self.names.partition_point(|w| word(w) < name || (word(w) == name && w.0 < from));
        self.names[start..].iter().take_while(|w| word(w) == name && w.0 < to).count()
    }

    /// How often `name` occurs as an identifier in the file.
    pub(crate) fn count(&self, text: &[u8], name: &[u8]) -> usize {
        self.count_in(text, name, 0, u32::MAX)
    }

    /// Whether a string literal of the file contains exactly `name`, as reflection would
    /// name a member.
    pub(crate) fn in_string(&self, name: &str) -> bool {
        self.strings.binary_search_by(|s| s.as_str().cmp(name)).is_ok()
    }
}

/// Whether a file may reach members in ways this file does not show: it uses Lombok, whose
/// annotations generate accessors, or declares a `native` method, whose code may read
/// fields.
pub(crate) fn hidden_access(cx: &tx0_rule::Context<'_>) -> bool {
    imports(cx).iter().any(|i| i.path.starts_with("lombok"))
        || cx.nodes_of(tx0_java::kind::METHOD_DECL).any(|m| has_modifier(m, tx0_java::kind::NATIVE_KW))
}
