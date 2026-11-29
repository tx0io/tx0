//! The descent over a pattern. It follows the syntax of `java.util.regex.Pattern`; the
//! other dialects change it only where `Dialect` is asked.

use crate::Dialect;
use crate::tree::{Group, Item, Mode, Node, Problem};

/// Reads a regular expression as the engine of `dialect` would.
///
/// # Errors
///
/// What the engine would reject, and constructs that are not read (conditionals,
/// recursion, balancing groups, backtracking verbs).
pub fn parse(source: &str, dialect: Dialect) -> Result<Node, Problem> {
    let mut parser =
        Parser { chars: source.chars().collect(), pos: 0, groups: 0, names: Vec::new(), depth: 0, dialect };
    let node = parser.alternatives()?;
    if parser.pos < parser.chars.len() {
        return Err(Problem("a `)` closes no group".to_owned()));
    }
    Ok(node)
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    groups: u32,
    names: Vec<String>,
    depth: u32,
    dialect: Dialect,
}

fn problem<T>(message: &str) -> Result<T, Problem> {
    Err(Problem(message.to_owned()))
}

impl Parser {
    fn java(&self) -> bool {
        self.dialect == Dialect::Java
    }

    fn javascript(&self) -> bool {
        matches!(self.dialect, Dialect::JavaScript { .. })
    }

    /// Whether letters that are no escape mean themselves, as in JavaScript without `u`.
    fn identity_escapes(&self) -> bool {
        self.dialect == Dialect::JavaScript { unicode: false }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn alternatives(&mut self) -> Result<Node, Problem> {
        self.depth += 1;
        if self.depth > 200 {
            return problem("the pattern nests too deeply to read");
        }
        let mut alternatives = vec![self.sequence()?];
        while self.eat('|') {
            alternatives.push(self.sequence()?);
        }
        self.depth -= 1;
        Ok(if alternatives.len() == 1 {
            alternatives.pop().unwrap_or(Node::Empty)
        } else {
            Node::Alt(alternatives)
        })
    }

    fn sequence(&mut self) -> Result<Node, Problem> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            let atom = self.quantified(atom)?;
            items.push(atom);
        }
        Ok(match items.len() {
            0 => Node::Empty,
            1 => items.pop().unwrap_or(Node::Empty),
            _ => Node::Seq(items),
        })
    }

    fn quantified(&mut self, atom: Node) -> Result<Node, Problem> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0, None)
            }
            Some('+') => {
                self.pos += 1;
                (1, None)
            }
            Some('?') => {
                self.pos += 1;
                (0, Some(1))
            }
            Some('{') if self.java() => {
                self.pos += 1;
                self.bounds()?
            }
            Some('{') => {
                let start = self.pos;
                self.pos += 1;
                if let Ok(bounds) = self.bounds() {
                    bounds
                } else {
                    // A literal `{`, read as an atom of its own.
                    self.pos = start;
                    return Ok(atom);
                }
            }
            _ => return Ok(atom),
        };
        let possessive = matches!(self.dialect, Dialect::Java | Dialect::Python | Dialect::Pcre);
        let mode = if self.eat('?') {
            Mode::Reluctant
        } else if possessive && self.eat('+') {
            Mode::Possessive
        } else {
            Mode::Greedy
        };
        if matches!(self.peek(), Some('*' | '+' | '?')) || (self.peek() == Some('{') && self.starts_bounds())
        {
            return problem("a quantifier follows another quantifier");
        }
        Ok(Node::Repeat(Box::new(atom), min, max, mode))
    }

    /// Whether a `{` at the position starts a repetition; in Java every `{` does.
    fn starts_bounds(&mut self) -> bool {
        if self.java() {
            return true;
        }
        let start = self.pos;
        self.pos += 1;
        let ok = self.bounds().is_ok();
        self.pos = start;
        ok
    }

    /// The bounds of `{m}`, `{m,}` or `{m,n}`, after the brace.
    fn bounds(&mut self) -> Result<(u32, Option<u32>), Problem> {
        let min = match self.number() {
            Some(min) => min,
            // Python reads `{,n}` as `{0,n}`.
            None if self.dialect == Dialect::Python && self.peek() == Some(',') => 0,
            None => return problem("a `{` does not start a repetition such as `{2}`"),
        };
        let max =
            if self.eat(',') {
                if self.peek() == Some('}') {
                    None
                } else {
                    Some(self.number().ok_or_else(|| {
                        Problem("a `{` does not start a repetition such as `{2}`".to_owned())
                    })?)
                }
            } else {
                Some(min)
            };
        if !self.eat('}') {
            return problem("a `{` does not start a repetition such as `{2}`");
        }
        if max.is_some_and(|m| m < min) {
            return problem("the repetition has its upper bound below its lower bound");
        }
        Ok((min, max))
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        let digits: String = self.chars[start..self.pos].iter().collect();
        digits.parse().ok()
    }

    fn atom(&mut self) -> Result<Node, Problem> {
        let Some(c) = self.peek() else { return Ok(Node::Empty) };
        self.pos += 1;
        match c {
            '(' => self.group(),
            '[' => self.class(),
            '.' => Ok(Node::Any),
            '^' | '$' => Ok(Node::Anchor(c)),
            '\\' => self.escape(),
            '*' | '+' | '?' => problem("a quantifier has nothing before it to repeat"),
            '{' if self.java() => problem("a `{` does not start a repetition such as `{2}`"),
            _ => Ok(Node::Char(c)),
        }
    }

    /// The letters a dialect allows in inline flags, as `(?i)`.
    fn flag_letters(&self) -> &'static str {
        match self.dialect {
            Dialect::Java => "idmsuxU-",
            Dialect::JavaScript { .. } => "ims-",
            Dialect::Python => "aiLmsux-",
            Dialect::DotNet => "imnsx-",
            Dialect::Pcre => "imnsxJUX-^",
        }
    }

    fn group(&mut self) -> Result<Node, Problem> {
        let kind = if self.eat('?') {
            let letters = self.flag_letters();
            match self.peek() {
                Some(':') => {
                    self.pos += 1;
                    Group::NonCapturing
                }
                Some('=') => {
                    self.pos += 1;
                    Group::Lookahead(false)
                }
                Some('!') => {
                    self.pos += 1;
                    Group::Lookahead(true)
                }
                Some('>') if !self.javascript() => {
                    self.pos += 1;
                    Group::Atomic
                }
                Some('#') if matches!(self.dialect, Dialect::Python | Dialect::DotNet | Dialect::Pcre) => {
                    while self.peek().is_some_and(|c| c != ')') {
                        self.pos += 1;
                    }
                    if !self.eat(')') {
                        return problem("a comment is not closed with `)`");
                    }
                    return Ok(Node::Empty);
                }
                Some('P') if matches!(self.dialect, Dialect::Python | Dialect::Pcre) => {
                    self.pos += 1;
                    if self.eat('=') {
                        let name = self.group_name()?;
                        if !self.eat(')') {
                            return problem("a back reference by name is not closed with `)`");
                        }
                        return Ok(Node::NamedBackref(name));
                    }
                    if !self.eat('<') {
                        return problem("a `(?P` starts no known kind of group");
                    }
                    self.named_group('>')?
                }
                Some('\'') if matches!(self.dialect, Dialect::DotNet | Dialect::Pcre) => {
                    self.pos += 1;
                    self.named_group('\'')?
                }
                Some('<') => {
                    self.pos += 1;
                    if self.eat('=') {
                        Group::Lookbehind(false)
                    } else if self.eat('!') {
                        Group::Lookbehind(true)
                    } else {
                        self.named_group('>')?
                    }
                }
                Some(c) if letters.contains(c) => {
                    let start = self.pos;
                    while self.peek().is_some_and(|c| letters.contains(c)) {
                        self.pos += 1;
                    }
                    let flags: String = self.chars[start..self.pos].iter().collect();
                    if self.eat(')') {
                        return Ok(Node::Flags(flags));
                    }
                    if !self.eat(':') {
                        return problem("a `(?` starts no known kind of group");
                    }
                    Group::Flags(flags)
                }
                _ => return problem("a `(?` starts no known kind of group"),
            }
        } else {
            self.groups += 1;
            Group::Capturing(self.groups, None)
        };
        let body = self.alternatives()?;
        if !self.eat(')') {
            return problem("a group is not closed with `)`");
        }
        Ok(Node::Group(kind, Box::new(body)))
    }

    /// A named group after the character that opens its name, up to `close`.
    fn named_group(&mut self, close: char) -> Result<Group, Problem> {
        let name = self.group_name()?;
        if !self.eat(close) {
            return problem("the name of a group is not closed with `>`");
        }
        if self.names.contains(&name) {
            return problem("two groups have the same name");
        }
        self.names.push(name.clone());
        self.groups += 1;
        Ok(Group::Capturing(self.groups, Some(name)))
    }

    fn group_name(&mut self) -> Result<String, Problem> {
        let start = self.pos;
        if self.java() {
            if !self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                return problem("the name of a group does not start with a letter");
            }
            while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                self.pos += 1;
            }
        } else {
            if !self.peek().is_some_and(|c| c.is_alphabetic() || c == '_') {
                return problem("the name of a group does not start with a letter");
            }
            while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                self.pos += 1;
            }
        }
        Ok(self.chars[start..self.pos].iter().collect())
    }

    /// The classes a dialect writes as a backslash and a letter.
    fn set_letters(&self) -> &'static str {
        match self.dialect {
            Dialect::Java => "dDsSwWhHvVRX",
            Dialect::Pcre => "dDsSwWhHvVRXN",
            Dialect::JavaScript { .. } | Dialect::Python | Dialect::DotNet => "dDsSwW",
        }
    }

    /// The anchors a dialect writes as a backslash and a letter.
    fn anchor_letters(&self) -> &'static str {
        match self.dialect {
            Dialect::Java | Dialect::DotNet | Dialect::Pcre => "bBAGzZ",
            Dialect::JavaScript { .. } => "bB",
            Dialect::Python => "bBAZz",
        }
    }

    fn escape(&mut self) -> Result<Node, Problem> {
        let Some(c) = self.peek() else { return problem("the pattern ends in a lone `\\`") };
        self.pos += 1;
        match c {
            '1'..='9' => {
                let mut number = c.to_digit(10).unwrap_or(0);
                while let Some(d) = self.peek().and_then(|d| d.to_digit(10)) {
                    let next = number * 10 + d;
                    if next > self.groups {
                        break;
                    }
                    number = next;
                    self.pos += 1;
                }
                Ok(Node::Backref(number, self.groups))
            }
            'k' if self.java() => {
                if !self.eat('<') {
                    return problem("`\\k` is not followed by a group name in `<>`");
                }
                let name = self.group_name()?;
                if !self.eat('>') {
                    return problem("`\\k` is not followed by a group name in `<>`");
                }
                if !self.names.contains(&name) {
                    return problem("`\\k` refers to a group name that is not defined before it");
                }
                Ok(Node::NamedBackref(name))
            }
            'k' if !matches!(self.dialect, Dialect::Python)
                && matches!(self.peek(), Some('<' | '\'' | '{')) =>
            {
                let close = match self.peek() {
                    Some('<') => '>',
                    Some('\'') => '\'',
                    _ => '}',
                };
                self.pos += 1;
                let name = self.group_name()?;
                if !self.eat(close) {
                    return problem("`\\k` is not followed by a group name");
                }
                Ok(Node::NamedBackref(name))
            }
            'Q' if matches!(self.dialect, Dialect::Java | Dialect::Pcre) => {
                let mut items = Vec::new();
                while self.pos < self.chars.len() {
                    if self.peek() == Some('\\') && self.peek_at(1) == Some('E') {
                        self.pos += 2;
                        break;
                    }
                    items.push(Node::Char(self.chars[self.pos]));
                    self.pos += 1;
                }
                Ok(Node::Seq(items))
            }
            c if self.anchor_letters().contains(c) => {
                if c == 'b' && self.java() && self.peek() == Some('{') {
                    while self.pos < self.chars.len() && !self.eat('}') {
                        self.pos += 1;
                    }
                }
                Ok(Node::Anchor(c))
            }
            // A `\E` without `\Q` is left alone here.
            'E' if matches!(self.dialect, Dialect::Java | Dialect::Pcre) => Ok(Node::Empty),
            c if self.set_letters().contains(c) => Ok(Node::Set(format!("\\{c}"))),
            'p' | 'P' if self.has_properties() => Ok(Node::Set(self.property(c)?)),
            'g' | 'K' if self.dialect == Dialect::Pcre => problem("PCRE escapes of this kind are not read"),
            _ => self.char_escape(c).map(Node::Char),
        }
    }

    /// Whether `\p{...}` names a Unicode property in the dialect.
    fn has_properties(&self) -> bool {
        match self.dialect {
            Dialect::Java | Dialect::DotNet | Dialect::Pcre => true,
            Dialect::JavaScript { unicode } => unicode,
            Dialect::Python => false,
        }
    }

    /// The rest of `\p` or `\P`.
    fn property(&mut self, c: char) -> Result<String, Problem> {
        if self.eat('{') {
            let start = self.pos;
            while self.peek().is_some_and(|c| c != '}') {
                self.pos += 1;
            }
            let name: String = self.chars[start..self.pos].iter().collect();
            if !self.eat('}') {
                return problem("a `\\p{` is not closed with `}`");
            }
            return Ok(format!("\\{c}{{{name}}}"));
        }
        match self.peek() {
            Some(n) if n.is_ascii_alphabetic() => {
                self.pos += 1;
                Ok(format!("\\{c}{n}"))
            }
            _ => problem("`\\p` is not followed by a property name"),
        }
    }

    /// The character an escape stands for, after the backslash and `c`.
    fn char_escape(&mut self, c: char) -> Result<char, Problem> {
        Ok(match c {
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'f' => '\u{c}',
            'v' if !matches!(self.dialect, Dialect::Java | Dialect::Pcre) => '\u{b}',
            'a' if !self.javascript() => '\u{7}',
            'e' if matches!(self.dialect, Dialect::Java | Dialect::DotNet | Dialect::Pcre) => '\u{1b}',
            '0' if self.javascript() => {
                if self.peek().is_some_and(|d| d.is_ascii_digit()) {
                    return problem("`\\0` is followed by a digit");
                }
                '\0'
            }
            '0' if self.dialect == Dialect::Python => {
                let mut value = 0;
                let mut count = 0;
                while count < 2 && self.peek().is_some_and(|d| d.is_digit(8)) {
                    value = value * 8 + self.peek().and_then(|d| d.to_digit(8)).unwrap_or(0);
                    self.pos += 1;
                    count += 1;
                }
                char::from_u32(value).unwrap_or('\0')
            }
            '0' => {
                let mut value = 0;
                let mut count = 0;
                while count < 3 && self.peek().is_some_and(|d| d.is_digit(8)) {
                    let next = value * 8 + self.peek().and_then(|d| d.to_digit(8)).unwrap_or(0);
                    if next > 0o377 {
                        break;
                    }
                    value = next;
                    self.pos += 1;
                    count += 1;
                }
                if count == 0 && self.java() {
                    return problem("`\\0` is not followed by an octal digit");
                }
                char::from_u32(value).unwrap_or('\0')
            }
            'x' => {
                if matches!(self.dialect, Dialect::Java | Dialect::Pcre) && self.eat('{') {
                    let start = self.pos;
                    while self.peek().is_some_and(|d| d.is_ascii_hexdigit()) {
                        self.pos += 1;
                    }
                    let hex: String = self.chars[start..self.pos].iter().collect();
                    if hex.is_empty() || !self.eat('}') {
                        return problem("`\\x{` is not followed by hexadecimal digits and `}`");
                    }
                    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('\0')
                } else if self.identity_escapes() && self.hex(2).is_err() {
                    'x'
                } else {
                    if self.identity_escapes() {
                        self.pos -= 2;
                    }
                    self.hex(2)?
                }
            }
            'u' if self.dialect == Dialect::JavaScript { unicode: true } && self.eat('{') => {
                let start = self.pos;
                while self.peek().is_some_and(|d| d.is_ascii_hexdigit()) {
                    self.pos += 1;
                }
                let hex: String = self.chars[start..self.pos].iter().collect();
                if hex.is_empty() || !self.eat('}') {
                    return problem("`\\u{` is not followed by hexadecimal digits and `}`");
                }
                u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('\0')
            }
            'u' if self.dialect != Dialect::Pcre => self.hex(4)?,
            'U' if self.dialect == Dialect::Python => self.hex(8)?,
            'c' if self.dialect != Dialect::Python => {
                let Some(next) = self.peek() else { return problem("`\\c` is not followed by a character") };
                self.pos += 1;
                char::from_u32(u32::from(next) ^ 64).unwrap_or('\0')
            }
            'N' if matches!(self.dialect, Dialect::Java | Dialect::Python) => {
                if !self.eat('{') {
                    return problem("`\\N` is not followed by a character name in `{}`");
                }
                while self.pos < self.chars.len() && !self.eat('}') {
                    self.pos += 1;
                }
                '\u{fffd}'
            }
            c if c.is_ascii_alphabetic() && self.identity_escapes() => c,
            c if c.is_ascii_alphabetic() => {
                return Err(Problem(format!("`\\{c}` is not an escape that `Pattern` knows")));
            }
            c => c,
        })
    }

    fn hex(&mut self, digits: usize) -> Result<char, Problem> {
        let text: String =
            self.chars.get(self.pos..self.pos + digits).map(|s| s.iter().collect()).unwrap_or_default();
        if text.len() != digits || !text.chars().all(|d| d.is_ascii_hexdigit()) {
            return problem("a hexadecimal escape does not have enough digits");
        }
        self.pos += digits;
        Ok(u32::from_str_radix(&text, 16).ok().and_then(char::from_u32).unwrap_or('\u{fffd}'))
    }

    /// A class, after its `[`.
    #[allow(clippy::too_many_lines)] // One arm per kind of item and dialect.
    fn class(&mut self) -> Result<Node, Problem> {
        let negated = self.eat('^');
        let mut items = Vec::new();
        let mut complex = false;
        // In JavaScript, `[]` matches nothing and `[^]` anything.
        let mut first = !self.javascript();
        loop {
            let Some(c) = self.peek() else { return problem("a `[` is not closed with `]`") };
            if c == ']' && !first {
                self.pos += 1;
                break;
            }
            first = false;
            self.pos += 1;
            let start = match c {
                '[' if self.java() => {
                    // A class inside a class nests like a group, and counts against the
                    // same depth.
                    complex = true;
                    self.depth += 1;
                    if self.depth > 200 {
                        return problem("the pattern nests too deeply to read");
                    }
                    let _ = self.class()?;
                    self.depth -= 1;
                    continue;
                }
                '[' if self.dialect == Dialect::Pcre && self.peek() == Some(':') => {
                    // A POSIX class such as `[:alpha:]`.
                    complex = true;
                    while self.peek().is_some_and(|c| c != ']') {
                        self.pos += 1;
                    }
                    self.pos += 1;
                    continue;
                }
                '&' if self.java() && self.peek() == Some('&') => {
                    complex = true;
                    self.pos += 1;
                    continue;
                }
                '\\' => {
                    let Some(e) = self.peek() else { return problem("the pattern ends in a lone `\\`") };
                    self.pos += 1;
                    match e {
                        e if self.set_letters().contains(e) && !"RXN".contains(e) => {
                            items.push(Item::Set(format!("\\{e}")));
                            continue;
                        }
                        'p' | 'P' if self.has_properties() => {
                            items.push(Item::Set(self.property(e)?));
                            continue;
                        }
                        'Q' if matches!(self.dialect, Dialect::Java | Dialect::Pcre) => {
                            while self.pos < self.chars.len() {
                                if self.peek() == Some('\\') && self.peek_at(1) == Some('E') {
                                    self.pos += 2;
                                    break;
                                }
                                items.push(Item::Char(self.chars[self.pos]));
                                self.pos += 1;
                            }
                            continue;
                        }
                        'b' if !self.java() => '\u{8}',
                        'b' | 'B' | 'A' | 'G' | 'z' | 'Z' | 'R' | 'X' | 'k' if self.java() => {
                            // Rejected inside a class in recent versions, accepted in old ones.
                            complex = true;
                            continue;
                        }
                        '1'..='9' if self.java() => {
                            complex = true;
                            continue;
                        }
                        '1'..='9' => {
                            // An octal escape or a reference, which a class does not hold.
                            return problem("a class holds a numbered escape");
                        }
                        _ => self.char_escape(e)?,
                    }
                }
                c => c,
            };
            if self.dialect == Dialect::DotNet && self.peek() == Some('-') && self.peek_at(1) == Some('[') {
                return problem("a class subtraction is not read");
            }
            if self.peek() == Some('-')
                && self.peek_at(1).is_some_and(|n| n != ']' && (n != '[' || !self.java()))
            {
                self.pos += 1;
                let end = match self.peek() {
                    Some('\\') => {
                        self.pos += 1;
                        let Some(e) = self.peek() else { return problem("the pattern ends in a lone `\\`") };
                        self.pos += 1;
                        if "dDsSwWhHvVpP".contains(e) && (self.java() || self.set_letters().contains(e)) {
                            complex = true;
                            continue;
                        }
                        if e == 'b' && !self.java() { '\u{8}' } else { self.char_escape(e)? }
                    }
                    Some(n) => {
                        self.pos += 1;
                        n
                    }
                    None => return problem("a `[` is not closed with `]`"),
                };
                if end < start {
                    return problem("a range in a class runs backwards");
                }
                items.push(Item::Range(start, end));
            } else {
                items.push(Item::Char(start));
            }
        }
        Ok(Node::Class(negated, items, complex))
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::Dialect;
    use crate::tree::{Group, Node};

    #[test]
    fn valid_java_patterns() {
        for source in [
            "a|b",
            "(?<year>\\d{4})-\\k<year>",
            "[a-z&&[^aeiou]]",
            "[]a]",
            "x{2,}",
            "a++b*?c?+",
            "\\Q(\\E",
            "(?i)abc",
            "(?i:abc)",
            "\\p{Lu}\\P{IsAlphabetic}",
            "[\\-.]",
            "\\0101\\x41\\u0041\\cA",
            "}]",
            "(a)\\1",
            "^$",
            "[a-]",
        ] {
            assert!(parse(source, Dialect::Java).is_ok(), "{source}: {:?}", parse(source, Dialect::Java));
        }
    }

    #[test]
    fn invalid_java_patterns() {
        for source in [
            "(a", "a)", "[a", "*a", "a**", "{", "a{x}", "x{3,2}", "[z-a]", "\\i", "(?<1a>x)", "\\k<n>",
            "(?y)", "\\x4", "a|*",
        ] {
            assert!(parse(source, Dialect::Java).is_err(), "{source}: {:?}", parse(source, Dialect::Java));
        }
    }

    #[test]
    fn shapes() {
        assert_eq!(parse("ab", Dialect::Java).ok(), Some(Node::Seq(vec![Node::Char('a'), Node::Char('b')])));
    }

    #[test]
    fn other_dialects() {
        let js = Dialect::JavaScript { unicode: false };
        for (source, dialect) in [
            ("(?P<first_name>\\w+)(?P=first_name)", Dialect::Python),
            ("a{,3}", Dialect::Python),
            ("(?#note)a", Dialect::Python),
            ("a{x", js),
            ("[]", js),
            ("[^]", js),
            ("\\a\\-", js),
            ("(?'n'a)\\k'n'", Dialect::DotNet),
            ("a{", Dialect::DotNet),
            ("a*+b", Dialect::Pcre),
            ("[[:alpha:]]", Dialect::Pcre),
        ] {
            assert!(parse(source, dialect).is_ok(), "{source}: {:?}", parse(source, dialect));
        }
        for (source, dialect) in [
            ("a*+", js),
            ("(?>a)", js),
            ("a*+", Dialect::DotNet),
            ("(?(1)a|b)", Dialect::DotNet),
            ("(?<a-b>x)", Dialect::DotNet),
            ("(?R)", Dialect::Pcre),
            ("\\p{L}", Dialect::Python),
            ("\\q", Dialect::Python),
        ] {
            assert!(parse(source, dialect).is_err(), "{source}: {:?}", parse(source, dialect));
        }
        assert_eq!(
            parse("a{x", js).ok(),
            Some(Node::Seq(vec![Node::Char('a'), Node::Char('{'), Node::Char('x')]))
        );
        assert!(matches!(
            parse("(?P<n>a)", Dialect::Python),
            Ok(Node::Group(Group::Capturing(1, Some(ref n)), _)) if n == "n"
        ));
    }
}
