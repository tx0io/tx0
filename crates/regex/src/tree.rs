//! The syntax tree of a pattern and walks over it.

/// How a quantifier matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Greedy,
    Reluctant,
    Possessive,
}

/// The kind of a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Group {
    /// A capturing group, with its number and name.
    Capturing(u32, Option<String>),
    NonCapturing,
    /// `(?=` and `(?!`: whether it is negative.
    Lookahead(bool),
    /// `(?<=` and `(?<!`.
    Lookbehind(bool),
    Atomic,
    /// A group with flags, as `(?i:...)`.
    Flags(String),
}

/// An item of a character class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Char(char),
    Range(char, char),
    /// A predefined class such as `\d` or `\p{L}`, by its text.
    Set(String),
}

/// A part of a regular expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Empty,
    Char(char),
    /// `.`
    Any,
    /// A class in brackets: whether it is negated, its items, and whether it has nested
    /// classes or intersections, which the items do not describe.
    Class(bool, Vec<Item>, bool),
    /// A predefined class outside brackets, as `\d`.
    Set(String),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    Group(Group, Box<Node>),
    Repeat(Box<Node>, u32, Option<u32>, Mode),
    /// `^`, `$`, `\b`, `\B`, `\A`, `\G`, `\z`, `\Z`, by the character after the backslash
    /// or the character itself.
    Anchor(char),
    /// A back reference by number, with the number of groups opened before it.
    Backref(u32, u32),
    NamedBackref(String),
    /// Flags switched on or off for the rest of the group, as `(?i)`.
    Flags(String),
}

/// What the engine would reject, or what this crate does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem(pub String);

/// Whether a part of a pattern can match the empty string.
#[must_use]
pub fn nullable(node: &Node) -> bool {
    match node {
        Node::Empty
        | Node::Anchor(_)
        | Node::Flags(_)
        | Node::Backref(..)
        | Node::NamedBackref(_)
        | Node::Group(Group::Lookahead(_) | Group::Lookbehind(_), _) => true,
        Node::Char(_) | Node::Any | Node::Class(..) | Node::Set(_) => false,
        Node::Seq(items) => items.iter().all(nullable),
        Node::Alt(items) => items.iter().any(nullable),
        Node::Group(_, body) => nullable(body),
        Node::Repeat(body, min, ..) => *min == 0 || nullable(body),
    }
}

/// Calls `f` on every part of a pattern, outermost first, with the parts around it.
pub fn walk<'n>(node: &'n Node, f: &mut dyn FnMut(&'n Node, &[&'n Node])) {
    fn go<'n>(node: &'n Node, path: &mut Vec<&'n Node>, f: &mut dyn FnMut(&'n Node, &[&'n Node])) {
        f(node, path);
        path.push(node);
        match node {
            Node::Seq(items) | Node::Alt(items) => {
                for item in items {
                    go(item, path, f);
                }
            }
            Node::Group(_, body) | Node::Repeat(body, ..) => go(body, path, f),
            _ => {}
        }
        path.pop();
    }
    go(node, &mut Vec::new(), f);
}

/// The items of a sequence: those of a `Seq`, or the node alone.
#[must_use]
pub fn items(node: &Node) -> &[Node] {
    match node {
        Node::Seq(items) => items,
        other => std::slice::from_ref(other),
    }
}

/// Whether a part of a pattern always matches at least one character.
#[must_use]
pub fn consumes(node: &Node) -> bool {
    !nullable(node)
}

/// Whether a part of a pattern that matches one character can match `c`, as far as can be
/// told without the flags: `None` when it cannot be told.
#[must_use]
pub fn matches_char(node: &Node, c: char) -> Option<bool> {
    match node {
        Node::Char(x) => Some(*x == c),
        Node::Any => Some(c != '\n' && c != '\r'),
        Node::Set(name) => set_matches(name, c),
        Node::Class(negated, items, false) => {
            let mut any = false;
            for item in items {
                let hit = match item {
                    Item::Char(x) => *x == c,
                    Item::Range(a, b) => (*a..=*b).contains(&c),
                    Item::Set(name) => set_matches(name, c)?,
                };
                any |= hit;
            }
            Some(any != *negated)
        }
        _ => None,
    }
}

fn set_matches(name: &str, c: char) -> Option<bool> {
    Some(match name {
        "\\d" => c.is_ascii_digit(),
        "\\D" => !c.is_ascii_digit(),
        "\\w" => c.is_ascii_alphanumeric() || c == '_',
        "\\W" => !(c.is_ascii_alphanumeric() || c == '_'),
        "\\s" => matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'),
        "\\S" => !matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'),
        _ => return None,
    })
}
