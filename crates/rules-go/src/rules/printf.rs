use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ARG_LIST, BINARY_EXPR, CALL_EXPR, ELLIPSIS, LITERAL, NAME, PLUS, STRING};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{operator, string_value, unparen};

/// Calls of the formatting functions of `fmt` and `log` whose format reads a different
/// number of arguments than the call passes, and calls of their printing functions whose
/// first argument contains a formatting directive, which they print as it is.
///
/// The package is resolved through the imports of the file, so an alias is followed and a
/// local variable named `fmt` is not mistaken for it. Only constant formats are checked:
/// string literals, their concatenations and constants declared in the file. A format
/// that picks arguments by explicit index, as `%[1]d` does, is left alone, and so is a
/// call that passes a slice with `args...`.
pub(crate) struct Printf(RuleInfo);

impl Printf {
    pub(crate) fn new() -> Self {
        Self(info(
            "printf",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a format and its arguments do not match",
        ))
    }
}

impl Default for Printf {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that take a format, with the position of the format.
const FORMATTING: [(&str, &str, usize); 8] = [
    ("fmt", "Printf", 0),
    ("fmt", "Sprintf", 0),
    ("fmt", "Errorf", 0),
    ("fmt", "Fprintf", 1),
    ("fmt", "Appendf", 1),
    ("log", "Printf", 0),
    ("log", "Fatalf", 0),
    ("log", "Panicf", 0),
];

/// The functions that print their arguments as they are, with the position of the first
/// printed argument and the function that formats instead.
const PRINTING: [(&str, &str, usize, &str); 14] = [
    ("fmt", "Print", 0, "Printf"),
    ("fmt", "Println", 0, "Printf"),
    ("fmt", "Sprint", 0, "Sprintf"),
    ("fmt", "Sprintln", 0, "Sprintf"),
    ("fmt", "Fprint", 1, "Fprintf"),
    ("fmt", "Fprintln", 1, "Fprintf"),
    ("fmt", "Append", 1, "Appendf"),
    ("fmt", "Appendln", 1, "Appendf"),
    ("log", "Print", 0, "Printf"),
    ("log", "Println", 0, "Printf"),
    ("log", "Fatal", 0, "Fatalf"),
    ("log", "Fatalln", 0, "Fatalf"),
    ("log", "Panic", 0, "Panicf"),
    ("log", "Panicln", 0, "Panicf"),
];

impl Rule for Printf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"fmt") && !scope::imports(tree, b"log") {
            return;
        }
        let scopes = Scopes::new(tree);
        for call in tree.root().descendants().filter(|n| n.kind() == CALL_EXPR) {
            let (Some(callee), Some(args)) = (call.first_child(), call.child(ARG_LIST)) else { continue };
            let Some((path, function)) = scopes.imported(callee) else { continue };
            if args.child_token(ELLIPSIS).is_some() {
                continue;
            }
            let args: Vec<SyntaxNode<'_>> = args.children().collect();
            let package = callee.first_child().map_or("", |q| cx.text_of(q));
            let named = |name: &str| format!("{package}.{name}");
            let function = String::from_utf8_lossy(function);
            if let Some(&(_, _, at)) =
                FORMATTING.iter().find(|(p, f, _)| p.as_bytes() == path && *f == function)
            {
                let Some(&format) = args.get(at) else { continue };
                let Some(reads) = constant_string(&scopes, format).as_deref().and_then(arguments_read) else {
                    continue;
                };
                let given = args.len() - at - 1;
                if reads != given {
                    let message = format!(
                        "`{}` format reads {}, but {} given",
                        named(&function),
                        count(reads, "argument", "arguments"),
                        match given {
                            0 => "none is".to_owned(),
                            1 => "1 is".to_owned(),
                            n => format!("{n} are"),
                        }
                    );
                    cx.report(format, message).emit();
                }
            } else if let Some(&(_, _, at, formatting)) =
                PRINTING.iter().find(|(p, f, _, _)| p.as_bytes() == path && *f == function)
            {
                let Some(&first) = args.get(at) else { continue };
                let Some(text) = constant_string(&scopes, first) else { continue };
                if let Some(directive) = directive(&text) {
                    let message = format!(
                        "`{}` prints `{}` as it is; `{}` would format it",
                        named(&function),
                        String::from_utf8_lossy(directive),
                        named(formatting)
                    );
                    cx.report(first, message).emit();
                }
            }
        }
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// The value of a constant string expression: a string literal, a concatenation of such,
/// or a constant declared in this file with such a value.
fn constant_string(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<Vec<u8>> {
    /// How many constants may refer to each other before the search gives up.
    const MAX_INDIRECTIONS: u8 = 8;
    let mut value = Vec::new();
    let mut parts = vec![(expr, 0)];
    while let Some((part, indirections)) = parts.pop() {
        let part = unparen(part);
        match part.kind() {
            k if k == LITERAL => value.extend(string_value(part.child_token(STRING)?.text())?),
            k if k == BINARY_EXPR && operator(part) == Some(PLUS) => {
                let mut operands = part.children();
                let (left, right) = (operands.next()?, operands.next()?);
                parts.extend([(right, indirections), (left, indirections)]);
            }
            k if k == NAME && indirections < MAX_INDIRECTIONS => match scopes.resolve(part) {
                Target::Decl(Decl { kind: DeclKind::Const, value: Some(constant), .. }) => {
                    parts.push((constant, indirections + 1));
                }
                _ => return None,
            },
            _ => return None,
        }
    }
    Some(value)
}

/// How many arguments a format reads, following the rules of `fmt`: every verb but `%%`
/// reads one, and so does every `*` for a width or precision. `None` if the format picks
/// arguments by index or ends inside a directive.
fn arguments_read(format: &[u8]) -> Option<usize> {
    let (mut reads, mut i) = (0, 0);
    while i < format.len() {
        if format[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        while format.get(i).is_some_and(|b| b"#0+- ".contains(b)) {
            i += 1;
        }
        reads += width(format, &mut i);
        if format.get(i) == Some(&b'.') {
            i += 1;
            reads += width(format, &mut i);
        }
        let verb = *format.get(i)?;
        if verb == b'[' {
            return None;
        }
        if verb != b'%' {
            reads += 1;
        }
        i += utf8_len(verb);
    }
    Some(reads)
}

/// Skips a width or precision at `i`, and returns how many arguments it reads: one for
/// `*`, none for digits.
fn width(format: &[u8], i: &mut usize) -> usize {
    if format.get(*i) == Some(&b'*') {
        *i += 1;
        return 1;
    }
    while format.get(*i).is_some_and(u8::is_ascii_digit) {
        *i += 1;
    }
    0
}

/// The length of the UTF-8 sequence that starts with `lead`, as `fmt` decodes it: one for
/// a byte that starts no sequence.
fn utf8_len(lead: u8) -> usize {
    match lead {
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => 1,
    }
}

/// The first formatting directive in a text that is printed as it is, such as `%d` in
/// `"%d items"`. A `%` at the end and `%%` are not directives, and neither is a `%`
/// followed by two hexadecimal digits, as in the escaped URL `a%2Fb`.
fn directive(text: &[u8]) -> Option<&[u8]> {
    let mut i = 0;
    while i < text.len() {
        if text[i] != b'%' {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        if text.get(i) == Some(&b'%') {
            i += 1;
            continue;
        }
        while text.get(i).is_some_and(|b| b"#0+-".contains(b)) {
            i += 1;
        }
        while text.get(i).is_some_and(|b| b.is_ascii_digit() || *b == b'.') {
            i += 1;
        }
        let Some(verb) = text.get(i) else { break };
        let hex = text.get(start + 1..start + 3).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit));
        if b"bcdefgopqstvxEFGTUX".contains(verb) && !hex {
            return Some(&text[start..=i]);
        }
    }
    None
}
