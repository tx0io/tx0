//! A check of regular expressions as Python's `re` module reads them, for patterns
//! written as literals: whether `re` accepts them, and which groups they define.
//!
//! Only what `re` rejects is reported; a pattern the checker does not understand fully,
//! such as one in verbose mode, is accepted.

/// The groups a pattern defines.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Groups {
    pub(crate) count: usize,
    pub(crate) names: Vec<String>,
}

/// Why `re` refuses a pattern, in the words of a message.
pub(crate) type Refusal = String;

struct Parser {
    chars: Vec<char>,
    at: usize,
    bytes: bool,
    /// The groups of the whole pattern, counted beforehand, for back references.
    total: usize,
    groups: Groups,
    open: Vec<Option<usize>>,
}

/// Checks a pattern. `Ok(None)` means it uses verbose mode, which is not checked.
pub(crate) fn check(pattern: &str, bytes: bool) -> Result<Option<Groups>, Refusal> {
    let total = count_groups(pattern);
    let mut parser = Parser {
        chars: pattern.chars().collect(),
        at: 0,
        bytes,
        total,
        groups: Groups::default(),
        open: Vec::new(),
    };
    parser.run().map(|verbose| (!verbose).then_some(parser.groups))
}

/// The number of capturing groups, counted roughly: `(` not followed by `?`, and named
/// groups, outside character classes and escapes.
fn count_groups(pattern: &str) -> usize {
    let chars: Vec<char> = pattern.chars().collect();
    let (mut at, mut count, mut in_class) = (0, 0, false);
    while at < chars.len() {
        match chars[at] {
            '\\' => at += 1,
            '[' if !in_class => {
                in_class = true;
                if chars.get(at + 1) == Some(&'^') {
                    at += 1;
                }
                if chars.get(at + 1) == Some(&']') {
                    at += 1;
                }
            }
            ']' if in_class => in_class = false,
            '(' if !in_class => {
                let next = chars.get(at + 1);
                if next != Some(&'?')
                    || (chars.get(at + 2) == Some(&'P') && chars.get(at + 3) == Some(&'<'))
                    || (chars.get(at + 2) == Some(&'<') && !matches!(chars.get(at + 3), Some('=' | '!')))
                {
                    count += 1;
                }
            }
            _ => {}
        }
        at += 1;
    }
    count
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    /// Nothing that can be repeated: the start, `(`, `|` or an anchor.
    Nothing,
    Item,
    /// A quantifier, possibly followed by `?` or `+`.
    Quantifier,
    /// A quantifier with its `?` or `+`.
    Modified,
}

impl Parser {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.at + offset).copied()
    }

    /// Reads the pattern; `Ok(true)` if it turns on verbose mode.
    fn run(&mut self) -> Result<bool, Refusal> {
        let mut last = Last::Nothing;
        while let Some(c) = self.peek(0) {
            self.at += 1;
            match c {
                '\\' => last = self.escape(false)?,
                '[' => {
                    self.class()?;
                    last = Last::Item;
                }
                '(' => {
                    if self.group()? {
                        return Ok(true);
                    }
                    last = Last::Nothing;
                }
                ')' => {
                    if self.open.pop().is_none() {
                        return Err("a `)` closes no group".to_owned());
                    }
                    last = Last::Item;
                }
                '|' | '^' | '$' => last = Last::Nothing,
                '*' | '+' | '?' => last = repeat(last, c)?,
                '{' => {
                    if let Some((low, high)) = self.braces() {
                        if let (Some(low), Some(high)) = (low, high)
                            && low > high
                        {
                            return Err(format!(
                                "the repeat `{{{low},{high}}}` has a minimum above its maximum"
                            ));
                        }
                        last = repeat(last, '{')?;
                    } else {
                        last = Last::Item;
                    }
                }
                _ => last = Last::Item,
            }
        }
        if !self.open.is_empty() {
            return Err("a `(` is never closed".to_owned());
        }
        Ok(false)
    }

    /// A `{m,n}` quantifier after its `{`, with its bounds; `None`, with nothing consumed,
    /// if the brace is a literal.
    fn braces(&mut self) -> Option<(Option<u64>, Option<u64>)> {
        let rest: String = self.chars[self.at..].iter().collect();
        let end = rest.find('}')?;
        let inner = &rest[..end];
        let (low, high) = match inner.split_once(',') {
            Some((low, high)) => (low, high),
            None => (inner, inner),
        };
        let number = |s: &str| -> Option<Option<u64>> {
            if s.is_empty() {
                Some(None)
            } else if s.chars().all(|c| c.is_ascii_digit()) {
                s.parse().ok().map(Some)
            } else {
                None
            }
        };
        let (low, high) = (number(low)?, number(high)?);
        if inner.is_empty() || (low.is_none() && high.is_none() && !inner.contains(',')) {
            return None;
        }
        if low.is_none() && high.is_none() {
            return None;
        }
        self.at += end + 1;
        Some((low, high))
    }

    /// An escape after its backslash.
    fn escape(&mut self, in_class: bool) -> Result<Last, Refusal> {
        let Some(c) = self.peek(0) else { return Err("the pattern ends with a backslash".to_owned()) };
        self.at += 1;
        match c {
            // `\z` is the spelling of `\Z` that Python 3.14 added.
            'b' | 'B' | 'A' | 'Z' | 'z' if !in_class => Ok(Last::Nothing),
            'b' | 'd' | 'D' | 's' | 'S' | 'w' | 'W' | 'a' | 'f' | 'n' | 'r' | 't' | 'v' => Ok(Last::Item),
            'x' => self.hex(2, c),
            'u' | 'U' if !self.bytes => self.hex(if c == 'u' { 4 } else { 8 }, c),
            'N' if !self.bytes => {
                if self.peek(0) != Some('{') || !self.chars[self.at..].contains(&'}') {
                    return Err("`\\N` needs a name in braces".to_owned());
                }
                while self.peek(0) != Some('}') {
                    self.at += 1;
                }
                self.at += 1;
                Ok(Last::Item)
            }
            '0' => {
                let digits =
                    (0..2).take_while(|i| self.peek(*i).is_some_and(|d| ('0'..='7').contains(&d))).count();
                self.at += digits;
                Ok(Last::Item)
            }
            '1'..='9' => {
                let mut digits = String::from(c);
                if self.peek(0).is_some_and(|d| d.is_ascii_digit()) {
                    digits.push(self.peek(0).unwrap_or('0'));
                    self.at += 1;
                    // Three octal digits are an octal escape.
                    if self.peek(0).is_some_and(|d| ('0'..='7').contains(&d))
                        && digits.chars().all(|d| ('0'..='7').contains(&d))
                    {
                        self.at += 1;
                        return Ok(Last::Item);
                    }
                }
                if in_class {
                    return Err(format!(
                        "`\\{digits}` is a group reference, which a character class cannot hold"
                    ));
                }
                let number: usize = digits.parse().unwrap_or(0);
                if number > self.total {
                    return Err(format!(
                        "`\\{digits}` refers to group {number}, which the pattern does not have"
                    ));
                }
                Ok(Last::Item)
            }
            c if c.is_ascii_alphabetic() => Err(format!("`\\{c}` is not an escape that `re` knows")),
            _ => Ok(Last::Item),
        }
    }

    fn hex(&mut self, len: usize, c: char) -> Result<Last, Refusal> {
        let ok = (0..len).all(|i| self.peek(i).is_some_and(|d| d.is_ascii_hexdigit()));
        if !ok {
            return Err(format!("`\\{c}` needs {len} hexadecimal digits"));
        }
        self.at += len;
        Ok(Last::Item)
    }

    /// A character class after its `[`.
    fn class(&mut self) -> Result<(), Refusal> {
        if self.peek(0) == Some('^') {
            self.at += 1;
        }
        let mut first = true;
        loop {
            let Some(c) = self.peek(0) else { return Err("a `[` is never closed".to_owned()) };
            self.at += 1;
            if c == ']' && !first {
                return Ok(());
            }
            first = false;
            let value = if c == '\\' {
                let start = self.at;
                self.escape(true)?;
                let escaped: String = self.chars[start..self.at].iter().collect();
                simple_escape(&escaped)
            } else {
                Some(c)
            };
            // A range `a-z`: the `-` is followed by something other than `]`. A doubled
            // `--` is the set difference of newer versions, which is not checked.
            if self.peek(0) == Some('-') && self.peek(1) == Some('-') {
                while let Some(c) = self.peek(0) {
                    self.at += if c == '\\' { 2 } else { 1 };
                    if c == ']' {
                        return Ok(());
                    }
                }
                return Err("a `[` is never closed".to_owned());
            }
            if self.peek(0) == Some('-') && self.peek(1).is_some_and(|n| n != ']') {
                self.at += 1;
                let Some(high) = self.peek(0) else { return Err("a `[` is never closed".to_owned()) };
                self.at += 1;
                let high_value = if high == '\\' {
                    let start = self.at;
                    self.escape(true)?;
                    let escaped: String = self.chars[start..self.at].iter().collect();
                    match simple_escape(&escaped) {
                        Some(v) => Some(v),
                        None => return Err(format!("`\\{escaped}` cannot end a range")),
                    }
                } else {
                    Some(high)
                };
                match (value, high_value) {
                    (None, _) => return Err("a class escape such as `\\d` cannot start a range".to_owned()),
                    (Some(low), Some(high)) if low > high => {
                        return Err(format!("the range `{low}-{high}` runs backwards"));
                    }
                    _ => {}
                }
            }
        }
    }

    /// A group after its `(`; `Ok(true)` if it turns on verbose mode.
    fn group(&mut self) -> Result<bool, Refusal> {
        if self.peek(0) != Some('?') {
            self.groups.count += 1;
            self.open.push(Some(self.groups.count));
            return Ok(false);
        }
        self.at += 1;
        let Some(kind) = self.peek(0) else { return Err("the pattern ends inside `(?`".to_owned()) };
        self.at += 1;
        match kind {
            ':' | '=' | '!' | '>' => self.open.push(None),
            '<' => match self.peek(0) {
                Some('=' | '!') => {
                    self.at += 1;
                    self.open.push(None);
                }
                _ => self.named_group()?,
            },
            'P' => match self.peek(0) {
                Some('<') => {
                    self.at += 1;
                    self.named_group()?;
                }
                Some('=') => {
                    self.at += 1;
                    let name = self.name_until(')')?;
                    if !self.groups.names.contains(&name) {
                        return Err(format!("`(?P={name})` refers to a group that is not defined before it"));
                    }
                }
                _ => return Err("`(?P` is followed by something other than `<` or `=`".to_owned()),
            },
            '#' => {
                while self.peek(0).is_some_and(|c| c != ')') {
                    self.at += 1;
                }
                if self.peek(0).is_none() {
                    return Err("a `(?#` comment is never closed".to_owned());
                }
                self.at += 1;
            }
            '(' => {
                // A conditional, `(?(1)yes|no)`; its condition is not checked.
                while self.peek(0).is_some_and(|c| c != ')') {
                    self.at += 1;
                }
                self.at += 1;
                self.open.push(None);
            }
            c if "aiLmsux-".contains(c) => {
                let mut flags = String::from(c);
                while let Some(f) = self.peek(0).filter(|f| "aiLmsux-".contains(*f)) {
                    flags.push(f);
                    self.at += 1;
                }
                if flags.contains('x') {
                    return Ok(true);
                }
                match self.peek(0) {
                    Some(':') => {
                        self.at += 1;
                        self.open.push(None);
                    }
                    Some(')') if !flags.contains('-') => self.at += 1,
                    _ => return Err(format!("`(?{flags}` is not a flag group that `re` knows")),
                }
            }
            c => return Err(format!("`(?{c}` is not a group that `re` knows")),
        }
        Ok(false)
    }

    fn named_group(&mut self) -> Result<(), Refusal> {
        let name = self.name_until('>')?;
        if self.groups.names.contains(&name) {
            return Err(format!("the group name `{name}` is defined twice"));
        }
        self.groups.count += 1;
        self.groups.names.push(name);
        self.open.push(Some(self.groups.count));
        Ok(())
    }

    fn name_until(&mut self, end: char) -> Result<String, Refusal> {
        let mut name = String::new();
        while let Some(c) = self.peek(0) {
            self.at += 1;
            if c == end {
                let valid = name.chars().next().is_some_and(|f| f.is_alphabetic() || f == '_')
                    && name.chars().all(|c| c.is_alphanumeric() || c == '_');
                return if valid { Ok(name) } else { Err(format!("`{name}` is not a valid group name")) };
            }
            name.push(c);
        }
        Err("a group name is never closed".to_owned())
    }
}

/// What a quantifier after `last` leaves as the last item, or why `re` refuses it.
fn repeat(last: Last, c: char) -> Result<Last, Refusal> {
    match last {
        Last::Nothing => Err(format!("`{c}` has nothing to repeat")),
        Last::Item => Ok(Last::Quantifier),
        Last::Quantifier if c == '?' || c == '+' => Ok(Last::Modified),
        Last::Quantifier | Last::Modified => Err(format!("`{c}` repeats a repeat")),
    }
}

/// The character a simple escape in a class stands for; `None` for classes such as `\d`.
fn simple_escape(escaped: &str) -> Option<char> {
    let mut chars = escaped.chars();
    let first = chars.next()?;
    let rest: String = chars.collect();
    match first {
        'a' => Some('\x07'),
        'b' => Some('\x08'),
        'f' => Some('\x0c'),
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        'v' => Some('\x0b'),
        'x' | 'u' | 'U' => u32::from_str_radix(&rest, 16).ok().and_then(char::from_u32),
        '0'..='7' => u32::from_str_radix(escaped, 8).ok().and_then(char::from_u32),
        'd' | 'D' | 's' | 'S' | 'w' | 'W' | 'N' => None,
        c => Some(c),
    }
}

/// What is wrong with a replacement string for `re.sub`, given the groups of the
/// pattern, if anything.
pub(crate) fn replacement_problem(replacement: &str, groups: &Groups) -> Option<String> {
    let chars: Vec<char> = replacement.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] != '\\' {
            at += 1;
            continue;
        }
        let Some(&c) = chars.get(at + 1) else {
            return Some("the replacement ends with a backslash".to_owned());
        };
        at += 2;
        match c {
            'g' => {
                if chars.get(at) != Some(&'<') {
                    return Some("`\\g` needs a group in angle brackets".to_owned());
                }
                let end = chars[at..].iter().position(|c| *c == '>')?;
                let name: String = chars[at + 1..at + end].iter().collect();
                at += end + 1;
                let known = match name.parse::<usize>() {
                    Ok(n) => n <= groups.count,
                    Err(_) => groups.names.contains(&name),
                };
                if !known {
                    return Some(format!("`\\g<{name}>` refers to a group that the pattern does not have"));
                }
            }
            '1'..='9' => {
                let mut digits = String::from(c);
                if chars.get(at).is_some_and(char::is_ascii_digit) {
                    digits.push(chars[at]);
                    at += 1;
                }
                let n: usize = digits.parse().unwrap_or(0);
                if n > groups.count {
                    return Some(format!(
                        "`\\{digits}` refers to group {n}, which the pattern does not have"
                    ));
                }
            }
            c if c.is_ascii_alphabetic() && !"abfnrtv".contains(c) => {
                return Some(format!("`\\{c}` is not an escape that `re` knows in a replacement"));
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn accepted_patterns() {
        for pattern in [
            r"\d+\.\d*",
            "[a-z]+",
            "a*?b+?c??",
            "a{2,3}",
            "a{,3}",
            "a{2,}",
            "{",
            "x{}",
            "x{a}",
            "(a)(b)\\2",
            "(?P<word>\\w+) (?P=word)",
            "(?<name>x)",
            "(?:a|b)*",
            "(?i)abc",
            "(?i:x)",
            "(?#comment)x",
            "[]a]",
            "[^]a]",
            "[a-]",
            "[\\]]",
            "\\x41\\u00e9",
            "\\N{BULLET}",
            "a++",
            "(?>a)",
            "\\0\\012",
            "(?(1)a|b)",
            "^$",
            "[\\d-]",
            "\\$",
            "[*+?]",
            "x\\z",
            "[\\s--\\n]+",
        ] {
            assert!(check(pattern, false).is_ok(), "{pattern}: {:?}", check(pattern, false));
        }
        assert_eq!(check("(?x) a b", false), Ok(None));
    }

    #[test]
    fn refused_patterns() {
        for pattern in [
            "(a",
            "a)",
            "*a",
            "a**",
            "a{3,2}",
            "[a",
            "[z-a]",
            "\\q",
            "(?P<1>x)",
            "(?P<n>a)(?P<n>b)",
            "(?P=m)",
            "\\2(a)",
            "(?Q)",
            "a|*",
            "^*",
            "\\x4",
            "[\\d-z]",
            "a*?+",
        ] {
            assert!(check(pattern, false).is_err(), "{pattern}");
        }
    }
}
