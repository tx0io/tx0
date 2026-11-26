//! Random Python programs that are syntactically valid, and random layouts for them.
//!
//! A program is a list of top-level items, each a list of tokens with the logical line
//! structure made explicit. Layout is chosen separately when rendering, so one program
//! can be printed in many ways that must all parse to the same tree: with any unit of
//! indentation, spaces, comments, blank lines, line continuations, and line breaks inside
//! brackets.

use tx0_testkit::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tok {
    Text(String),
    /// Ends a logical line.
    Newline,
    /// Opens an indented block; follows a `Newline`.
    Indent,
    /// Closes an indented block; follows a `Newline`.
    Dedent,
}

#[derive(Clone, Debug)]
pub(crate) struct Program {
    pub(crate) items: Vec<Vec<Tok>>,
}

impl Program {
    pub(crate) fn random(seed: u64) -> Self {
        let mut g = Gen { rng: Rng::new(seed), out: Vec::new(), depth: 0, function: false, looping: false };
        let mut items = Vec::new();
        for _ in 0..=g.rng.below(8) {
            g.item();
            items.push(std::mem::take(&mut g.out));
        }
        Self { items }
    }

    /// Renders with a layout chosen by `seed`.
    pub(crate) fn render(&self, seed: u64) -> String {
        let mut rng = Rng::new(seed);
        let unit = *rng.pick(&["    ", "  ", "\t", "   ", "\t  "]);
        let mut out = String::new();
        for (index, item) in self.items.iter().enumerate() {
            if index > 0 && rng.chance(1, 3) {
                out.push_str(rng.pick(&["\n", "# a comment\n", "\n\n", "   \n", "  # indented comment\n"]));
            }
            // Each item is laid out on its own, so that damage to one leaves the layout of
            // the others alone.
            let (mut depth, mut brackets, mut line_start) = (0usize, 0usize, true);
            for tok in item {
                match tok {
                    Tok::Text(text) => {
                        if line_start {
                            if rng.chance(1, 8) {
                                out.push_str(rng.pick(&["\n", "\t\n", "# between\n", "        # deep\n"]));
                            }
                            for _ in 0..depth {
                                out.push_str(unit);
                            }
                        } else {
                            gap(&mut rng, &mut out, brackets > 0);
                        }
                        out.push_str(text);
                        line_start = false;
                        match text.as_str() {
                            "(" | "[" | "{" => brackets += 1,
                            ")" | "]" | "}" => brackets = brackets.saturating_sub(1),
                            _ => {}
                        }
                    }
                    Tok::Newline => {
                        if rng.chance(1, 6) {
                            out.push_str(rng.pick(&["  # end", " # note", "\t#"]));
                        }
                        out.push_str(if rng.chance(1, 10) { "\r\n" } else { "\n" });
                        line_start = true;
                    }
                    Tok::Indent => depth += 1,
                    Tok::Dedent => depth = depth.saturating_sub(1),
                }
            }
        }
        out
    }
}

/// Space between two tokens of one logical line. Inside brackets a line may break
/// anywhere, with any indentation and with comments; outside, only after a backslash.
fn gap(rng: &mut Rng, out: &mut String, in_brackets: bool) {
    if in_brackets && rng.chance(1, 6) {
        out.push_str(rng.pick(&["\n", " # inside\n", "\n\n", "\n# at the margin\n"]));
        out.push_str(rng.pick(&["", " ", "        ", "\t"]));
    } else if rng.chance(1, 20) {
        out.push_str(rng.pick(&[" \\\n", "\\\n  ", " \\\n\t"]));
    } else {
        out.push_str(rng.pick(&[" ", " ", " ", "  ", "\t"]));
    }
}

struct Gen {
    rng: Rng,
    out: Vec<Tok>,
    depth: u32,
    function: bool,
    looping: bool,
}

const NAMES: [&str; 14] =
    ["a", "b", "x", "y", "n", "self", "value", "T", "Foo", "_", "δ", "item2", "match", "type"];
const NUMBERS: [&str; 18] = [
    "0",
    "42",
    "0x1F",
    "0o17",
    "0b1010",
    "1_000_000",
    "1.5",
    ".25",
    "1e9",
    "6.02e+23",
    "1.",
    "2j",
    "1.5J",
    "0_0",
    "00",
    "1E-3",
    "0XdeadBEEF",
    "3.14_15",
];
const STRINGS: [&str; 26] = [
    "''",
    "\"hi\"",
    "'it''s'",
    "\"a\\tb\\\"c\"",
    "r'\\d+'",
    "b'bytes'",
    "Rb\"\\x00\"",
    "u'text'",
    "'''triple\nquoted'''",
    "\"\"\"doc \"string\" \"\"\"",
    "'\\N{BULLET}'",
    "'\\u00e9\\U0001F600'",
    "f'{x}'",
    "f\"{a.b!r:>10} and {c=}\"",
    "f'{x:{width}.{precision}f}'",
    "F'{{escaped}} {n + 1}'",
    "rf'\\d{n}'",
    "f'{\"nested\"} {f\"{y}\"}'",
    "f'''{\n  x\n}'''",
    "f'{x!s:^{w}}'",
    "f'{ {1: 2}[1] }'",
    "f'{(lambda: 1)()}'",
    "f'{a if b else c:>{w}}'",
    "t'{x}'",
    "t\"{name!r} {value:.2f}\"",
    "'snow\u{2603}man'",
];
const BINARY: [&str; 13] = ["+", "-", "*", "/", "//", "%", "@", "<<", ">>", "&", "|", "^", "**"];
const COMPARE: [&str; 10] = ["<", ">", "==", ">=", "<=", "!=", "in", "not in", "is", "is not"];
const AUGMENTED: [&str; 13] =
    ["+=", "-=", "*=", "/=", "//=", "%=", "@=", "&=", "|=", "^=", ">>=", "<<=", "**="];

/// Precedence levels, from lambdas and conditional expressions to atoms.
const EXPRESSION: u8 = 0;
const OR: u8 = 1;
const NOT: u8 = 3;
const COMPARISON: u8 = 4;
const BIT_OR: u8 = 5;
const UNARY: u8 = 11;
const AWAIT: u8 = 13;
const PRIMARY: u8 = 14;

impl Gen {
    fn word(&mut self, text: &str) {
        self.out.push(Tok::Text(text.to_owned()));
    }

    fn words(&mut self, texts: &[&str]) {
        for text in texts {
            self.word(text);
        }
    }

    fn one_of(&mut self, texts: &[&str]) {
        let text = *self.rng.pick(texts);
        self.word(text);
    }

    fn newline(&mut self) {
        self.out.push(Tok::Newline);
    }

    fn name(&mut self) {
        let name = *self.rng.pick(&NAMES);
        self.word(name);
    }

    fn chance(&mut self, num: u64, den: u64) -> bool {
        self.rng.chance(num, den)
    }

    /// Whether to go deeper, which gets less likely with depth.
    fn deeper(&mut self) -> bool {
        self.depth < 4 && self.rng.below(u64::from(self.depth) + 2) == 0
    }

    fn nested(&mut self, f: impl FnOnce(&mut Self)) {
        self.depth += 1;
        f(self);
        self.depth -= 1;
    }

    /// `count` elements produced by `f`, separated by commas.
    fn list(&mut self, count: u64, mut f: impl FnMut(&mut Self)) {
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            f(self);
        }
    }

    fn item(&mut self) {
        match self.rng.below(12) {
            0..=2 => self.function_def(),
            3 | 4 => self.class_def(),
            5 => self.import(),
            _ => self.statement(),
        }
    }

    fn statement(&mut self) {
        if !self.deeper() || self.chance(1, 2) {
            self.simple_line();
            return;
        }
        self.nested(|g| match g.rng.below(9) {
            0 => g.while_stmt(),
            1 => g.for_stmt(),
            2 => g.try_stmt(),
            3 => g.with_stmt(),
            4 => g.function_def(),
            5 => g.class_def(),
            6 => g.match_stmt(),
            _ => g.if_stmt(),
        });
    }

    /// Simple statements on one line, separated by `;`.
    fn simple_line(&mut self) {
        let count = if self.chance(1, 6) { 2 } else { 1 };
        for i in 0..count {
            if i > 0 {
                self.word(";");
            }
            self.simple_stmt();
        }
        if self.chance(1, 10) {
            self.word(";");
        }
        self.newline();
    }

    fn simple_stmt(&mut self) {
        match self.rng.below(16) {
            0..=3 => {
                self.targets();
                self.word("=");
                if self.chance(1, 5) {
                    self.targets();
                    self.word("=");
                }
                self.rhs();
            }
            4 => {
                self.single_target();
                let op = *self.rng.pick(&AUGMENTED);
                self.word(op);
                self.rhs();
            }
            5 => {
                self.single_target();
                self.word(":");
                self.expr(EXPRESSION);
                if self.chance(1, 2) {
                    self.word("=");
                    self.rhs();
                }
            }
            6 => self.word("pass"),
            7 if self.looping => self.one_of(&["break", "continue"]),
            8 if self.function => {
                self.word("return");
                if self.chance(3, 4) {
                    self.star_exprs();
                }
            }
            9 => {
                self.word("raise");
                if self.chance(3, 4) {
                    self.expr(EXPRESSION);
                    if self.chance(1, 3) {
                        self.word("from");
                        self.expr(EXPRESSION);
                    }
                }
            }
            10 => {
                self.word("del");
                let count = 1 + self.rng.below(2);
                self.list(count, Self::del_target);
                if self.chance(1, 6) {
                    self.word(",");
                }
            }
            11 => {
                let keyword = if self.chance(1, 2) || !self.function { "global" } else { "nonlocal" };
                self.word(keyword);
                let count = 1 + self.rng.below(3);
                self.list(count, Self::name);
            }
            12 => {
                self.word("assert");
                self.expr(EXPRESSION);
                if self.chance(1, 2) {
                    self.word(",");
                    self.expr(EXPRESSION);
                }
            }
            13 => {
                self.words(&["type", "Alias"]);
                if self.chance(1, 2) {
                    self.type_params();
                }
                self.word("=");
                self.expr(EXPRESSION);
            }
            14 if self.function => {
                self.word("yield");
                match self.rng.below(3) {
                    0 => {}
                    1 => {
                        self.word("from");
                        self.expr(EXPRESSION);
                    }
                    _ => self.star_exprs(),
                }
            }
            _ => self.expr(EXPRESSION),
        }
    }

    /// The right side of an assignment.
    fn rhs(&mut self) {
        if self.function && self.chance(1, 10) {
            self.word("yield");
            self.expr(EXPRESSION);
        } else {
            self.star_exprs();
        }
    }

    fn import(&mut self) {
        if self.chance(1, 2) {
            self.word("import");
            let count = 1 + self.rng.below(2);
            self.list(count, |g| {
                g.dotted();
                if g.chance(1, 3) {
                    g.words(&["as", "alias"]);
                }
            });
        } else {
            self.word("from");
            let dots = self.rng.below(3);
            for _ in 0..dots {
                self.one_of(&[".", ".", ".", "..."]);
            }
            if dots == 0 || self.chance(1, 2) {
                self.dotted();
            }
            self.word("import");
            if self.chance(1, 6) {
                self.word("*");
            } else {
                let parens = self.chance(1, 2);
                if parens {
                    self.word("(");
                }
                let count = 1 + self.rng.below(3);
                self.list(count, |g| {
                    g.name();
                    if g.chance(1, 3) {
                        g.words(&["as", "other"]);
                    }
                });
                if parens {
                    if self.chance(1, 3) {
                        self.word(",");
                    }
                    self.word(")");
                }
            }
        }
        self.newline();
    }

    fn dotted(&mut self) {
        self.name();
        for _ in 0..self.rng.below(3) {
            self.word(".");
            self.name();
        }
    }

    /// `':' NEWLINE INDENT statements DEDENT`, or simple statements on the same line.
    fn block(&mut self) {
        self.word(":");
        if self.chance(1, 5) {
            self.simple_line();
            return;
        }
        self.newline();
        self.out.push(Tok::Indent);
        for _ in 0..=self.rng.below(3) {
            self.statement();
        }
        self.out.push(Tok::Dedent);
    }

    fn if_stmt(&mut self) {
        self.word("if");
        self.condition();
        self.block();
        for _ in 0..self.rng.below(3) {
            self.word("elif");
            self.condition();
            self.block();
        }
        if self.chance(1, 2) {
            self.word("else");
            self.block();
        }
    }

    fn condition(&mut self) {
        if self.chance(1, 6) {
            self.words(&["(", "n", ":="]);
            self.expr(EXPRESSION);
            self.word(")");
        } else if self.chance(1, 8) {
            self.words(&["n", ":="]);
            self.expr(EXPRESSION);
        } else {
            self.expr(EXPRESSION);
        }
    }

    fn while_stmt(&mut self) {
        self.word("while");
        self.condition();
        self.loop_block();
        if self.chance(1, 4) {
            self.word("else");
            self.block();
        }
    }

    fn loop_block(&mut self) {
        let looping = std::mem::replace(&mut self.looping, true);
        self.block();
        self.looping = looping;
    }

    fn for_stmt(&mut self) {
        if self.function && self.chance(1, 4) {
            self.word("async");
        }
        self.word("for");
        self.targets();
        self.word("in");
        self.star_exprs();
        self.loop_block();
        if self.chance(1, 4) {
            self.word("else");
            self.block();
        }
    }

    fn try_stmt(&mut self) {
        self.word("try");
        self.block();
        let handlers = self.rng.below(3);
        let star = self.chance(1, 4);
        for _ in 0..handlers {
            self.word("except");
            if star {
                self.word("*");
            }
            match self.rng.below(5) {
                0 if !star => {}
                1 => {
                    self.words(&["(", "ValueError", ",", "TypeError", ")"]);
                    self.words(&["as", "error"]);
                }
                2 => self.words(&["ValueError", ",", "KeyError"]),
                _ => {
                    self.expr(BIT_OR);
                    if self.chance(1, 2) {
                        self.words(&["as", "error"]);
                    }
                }
            }
            self.block();
        }
        if handlers > 0 && self.chance(1, 3) {
            self.word("else");
            self.block();
        }
        if handlers == 0 || self.chance(1, 3) {
            self.word("finally");
            self.block();
        }
    }

    fn with_stmt(&mut self) {
        if self.function && self.chance(1, 4) {
            self.word("async");
        }
        self.word("with");
        let parens = self.chance(1, 3);
        if parens {
            self.word("(");
        }
        let count = 1 + self.rng.below(2);
        self.list(count, |g| {
            g.expr(EXPRESSION);
            if g.chance(1, 2) {
                g.word("as");
                g.single_target();
            }
        });
        if parens {
            if self.chance(1, 3) {
                self.word(",");
            }
            self.word(")");
        }
        self.block();
    }

    fn decorators(&mut self) {
        for _ in 0..self.rng.below(3) {
            self.word("@");
            match self.rng.below(3) {
                0 => self.name(),
                1 => self.words(&["functools", ".", "wraps", "(", "f", ")"]),
                _ => self.expr(EXPRESSION),
            }
            self.newline();
        }
    }

    fn function_def(&mut self) {
        self.decorators();
        let coroutine = self.chance(1, 5);
        if coroutine {
            self.word("async");
        }
        self.word("def");
        self.name();
        if self.chance(1, 4) {
            self.type_params();
        }
        self.word("(");
        self.parameters(true);
        self.word(")");
        if self.chance(1, 3) {
            self.word("->");
            self.expr(EXPRESSION);
        }
        let (function, looping) = (self.function, self.looping);
        self.function = true;
        self.looping = false;
        self.block();
        (self.function, self.looping) = (function, looping);
    }

    /// Parameters in the order Python requires: positional-only, positional, `*args` or
    /// a bare `*` followed by keyword-only parameters, and `**kwargs`.
    fn parameters(&mut self, annotated: bool) {
        let mut parts: Vec<Vec<Tok>> = Vec::new();
        let mut default = false;
        let positional = self.rng.below(4);
        for i in 0..positional {
            let start = self.out.len();
            self.word(["a", "b", "c", "d"][usize::try_from(i).unwrap()]);
            self.annotation(annotated);
            if default || self.chance(1, 3) {
                default = true;
                self.word("=");
                self.expr(EXPRESSION);
            }
            parts.push(self.out.split_off(start));
            if i == 0 && self.chance(1, 5) {
                parts.push(vec![Tok::Text("/".into())]);
            }
        }
        if self.chance(1, 3) {
            let start = self.out.len();
            if self.chance(1, 2) {
                self.words(&["*", "args"]);
                self.annotation(annotated);
            } else {
                self.word("*");
            }
            parts.push(self.out.split_off(start));
            let start = self.out.len();
            self.word("key");
            self.annotation(annotated);
            if self.chance(1, 2) {
                self.word("=");
                self.expr(EXPRESSION);
            }
            parts.push(self.out.split_off(start));
        }
        if self.chance(1, 4) {
            let start = self.out.len();
            self.words(&["**", "kwargs"]);
            self.annotation(annotated);
            parts.push(self.out.split_off(start));
        }
        for (index, part) in parts.into_iter().enumerate() {
            if index > 0 {
                self.word(",");
            }
            self.out.extend(part);
        }
    }

    fn annotation(&mut self, annotated: bool) {
        if annotated && self.chance(1, 3) {
            self.word(":");
            self.expr(EXPRESSION);
        }
    }

    fn type_params(&mut self) {
        self.word("[");
        let count = 1 + self.rng.below(3);
        self.list(count, |g| match g.rng.below(5) {
            0 => g.words(&["*", "Ts"]),
            1 => g.words(&["**", "P"]),
            2 => {
                g.words(&["T", ":"]);
                g.expr(EXPRESSION);
            }
            3 => g.words(&["T", "=", "int"]),
            _ => g.word("T"),
        });
        self.word("]");
    }

    fn class_def(&mut self) {
        self.decorators();
        self.word("class");
        self.name();
        if self.chance(1, 4) {
            self.type_params();
        }
        if self.chance(2, 3) {
            self.word("(");
            self.arguments();
            self.word(")");
        }
        let (function, looping) = (self.function, self.looping);
        self.function = false;
        self.looping = false;
        self.block();
        (self.function, self.looping) = (function, looping);
    }

    fn match_stmt(&mut self) {
        self.word("match");
        if self.chance(1, 4) {
            self.words(&["x", ","]);
        }
        self.expr(BIT_OR);
        self.word(":");
        self.newline();
        self.out.push(Tok::Indent);
        for _ in 0..=self.rng.below(3) {
            self.word("case");
            self.patterns();
            if self.chance(1, 4) {
                self.word("if");
                self.expr(EXPRESSION);
            }
            self.block();
        }
        self.out.push(Tok::Dedent);
    }

    fn patterns(&mut self) {
        if self.chance(1, 4) {
            let count = 2 + self.rng.below(2);
            self.list(count, Self::maybe_star_pattern);
        } else {
            self.pattern();
        }
    }

    fn maybe_star_pattern(&mut self) {
        if self.chance(1, 5) {
            self.word("*");
            self.one_of(&["rest", "_"]);
        } else {
            self.pattern();
        }
    }

    fn pattern(&mut self) {
        self.nested(|g| {
            let count = if g.deeper() { 1 + g.rng.below(3) } else { 1 };
            for i in 0..count {
                if i > 0 {
                    g.word("|");
                }
                g.closed_pattern();
            }
            if g.chance(1, 5) {
                g.words(&["as", "bound"]);
            }
        });
    }

    fn closed_pattern(&mut self) {
        let deeper = self.deeper();
        match self.rng.below(if deeper { 12 } else { 6 }) {
            0 => self.one_of(&["0", "-1", "1.5", "-2j", "1 + 2j", "-0.5 - 1j"]),
            1 => self.one_of(&["'text'", "b'raw'", "'a' 'b'", "None", "True", "False"]),
            2 => self.word("_"),
            3 => self.one_of(&["x", "item", "match", "case"]),
            4 | 5 => self.words(&["Color", ".", "RED"]),
            6 | 7 => {
                self.word("[");
                let count = self.rng.below(3);
                self.list(count, Self::maybe_star_pattern);
                self.word("]");
            }
            8 => {
                self.word("(");
                match self.rng.below(3) {
                    0 => {}
                    1 => self.pattern(),
                    _ => {
                        self.maybe_star_pattern();
                        self.word(",");
                    }
                }
                self.word(")");
            }
            9 => {
                self.word("{");
                let count = self.rng.below(3);
                self.list(count, |g| {
                    g.one_of(&["'key'", "1", "Color.RED", "None", "-1"]);
                    g.word(":");
                    g.pattern();
                });
                if self.chance(1, 3) {
                    if count > 0 {
                        self.word(",");
                    }
                    self.words(&["**", "rest"]);
                }
                self.word("}");
            }
            _ => {
                self.one_of(&["Point", "mod.Class", "int"]);
                self.word("(");
                let positional = self.rng.below(3);
                self.list(positional, Self::pattern);
                let keywords = self.rng.below(3);
                if positional > 0 && keywords > 0 {
                    self.word(",");
                }
                self.list(keywords, |g| {
                    g.words(&["attr", "="]);
                    g.pattern();
                });
                self.word(")");
            }
        }
    }

    /// Targets as on the left of `=`: one or several, with at most one starred.
    fn targets(&mut self) {
        let count = if self.chance(1, 4) { 2 + self.rng.below(2) } else { 1 };
        let star = if count > 1 && self.chance(1, 3) { self.rng.below(count) } else { count };
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            if i == star {
                self.word("*");
                self.name();
            } else {
                self.target();
            }
        }
        if count == 1 && self.chance(1, 8) {
            self.word(",");
        }
    }

    fn target(&mut self) {
        if self.deeper() {
            self.nested(|g| match g.rng.below(3) {
                0 => {
                    g.word("(");
                    g.targets();
                    g.word(")");
                }
                1 => {
                    g.word("[");
                    g.targets();
                    g.word("]");
                }
                _ => g.single_target(),
            });
        } else {
            self.single_target();
        }
    }

    /// A name, attribute or subscript.
    fn single_target(&mut self) {
        match self.rng.below(4) {
            0 => {
                self.name();
                self.word(".");
                self.name();
            }
            1 => {
                self.name();
                self.word("[");
                self.subscript();
                self.word("]");
            }
            _ => self.name(),
        }
    }

    fn del_target(&mut self) {
        if self.chance(1, 5) {
            self.word("(");
            self.single_target();
            self.words(&[",", "x", ")"]);
        } else {
            self.single_target();
        }
    }

    /// Expressions and starred expressions separated by commas.
    fn star_exprs(&mut self) {
        let count = if self.chance(1, 4) { 2 + self.rng.below(2) } else { 1 };
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            if count > 1 && self.chance(1, 4) {
                self.word("*");
                self.expr(BIT_OR);
            } else {
                self.expr(EXPRESSION);
            }
        }
    }

    /// An expression of at least precedence `min`, in parentheses if the chosen form
    /// binds less tightly.
    fn expr(&mut self, min: u8) {
        if !self.deeper() {
            self.atom();
            return;
        }
        self.nested(|g| {
            let (precedence, form) = match g.rng.below(20) {
                0 => (EXPRESSION, Form::Conditional),
                1 => (EXPRESSION, Form::Lambda),
                2 => (OR, Form::Boolean),
                3 => (NOT, Form::Not),
                4 => (COMPARISON, Form::Compare),
                5 | 6 => (BIT_OR, Form::Binary),
                7 => (UNARY, Form::Unary),
                8 if g.function => (AWAIT, Form::Await),
                9..=11 => (PRIMARY, Form::Call),
                12 => (PRIMARY, Form::Attribute),
                13 => (PRIMARY, Form::Subscript),
                14 => (PRIMARY, Form::Display),
                15 => (PRIMARY, Form::Comprehension),
                16 => (PRIMARY, Form::Walrus),
                _ => (PRIMARY, Form::Atom),
            };
            let parens = precedence < min;
            if parens {
                g.word("(");
            }
            g.form(form);
            if parens {
                g.word(")");
            }
        });
    }

    fn form(&mut self, form: Form) {
        match form {
            Form::Conditional => {
                self.expr(OR);
                self.word("if");
                self.expr(OR);
                self.word("else");
                self.expr(EXPRESSION);
            }
            Form::Lambda => {
                self.word("lambda");
                self.parameters(false);
                self.word(":");
                self.expr(EXPRESSION);
            }
            Form::Boolean => {
                self.expr(2);
                self.one_of(&["and", "or"]);
                self.expr(2);
            }
            Form::Not => {
                self.word("not");
                self.expr(NOT);
            }
            Form::Compare => {
                self.expr(BIT_OR);
                for _ in 0..=self.rng.below(2) {
                    let op = *self.rng.pick(&COMPARE);
                    self.words(&op.split(' ').collect::<Vec<_>>());
                    self.expr(BIT_OR);
                }
            }
            Form::Binary => {
                let op = *self.rng.pick(&BINARY);
                if op == "**" {
                    self.expr(AWAIT);
                    self.word(op);
                    self.expr(UNARY);
                } else {
                    // Operands of the tightest binary level are always valid on both sides.
                    self.expr(UNARY);
                    self.word(op);
                    self.expr(UNARY);
                }
            }
            Form::Unary => {
                self.one_of(&["-", "+", "~"]);
                self.expr(UNARY);
            }
            Form::Await => {
                self.word("await");
                self.expr(PRIMARY);
            }
            Form::Call => {
                self.primary();
                self.word("(");
                if self.chance(1, 8) {
                    self.expr(EXPRESSION);
                    self.comp_clauses();
                } else {
                    self.arguments();
                }
                self.word(")");
            }
            Form::Attribute => {
                self.primary();
                self.word(".");
                self.name();
            }
            Form::Subscript => {
                self.primary();
                self.word("[");
                self.subscript();
                self.word("]");
            }
            Form::Display => self.display(),
            Form::Comprehension => self.comprehension(),
            Form::Walrus => {
                self.word("(");
                self.words(&["n", ":="]);
                self.expr(EXPRESSION);
                self.word(")");
            }
            Form::Atom => self.atom(),
        }
    }

    /// An expression that attributes, calls and subscripts may follow.
    fn primary(&mut self) {
        match self.rng.below(4) {
            0 => self.form(Form::Call),
            1 => {
                self.word("(");
                self.expr(EXPRESSION);
                self.word(")");
            }
            2 => self.one_of(&STRINGS[..4]),
            _ => self.name(),
        }
    }

    fn atom(&mut self) {
        match self.rng.below(10) {
            0..=4 => self.name(),
            5 | 6 => self.one_of(&NUMBERS),
            7 => {
                let string = *self.rng.pick(&STRINGS);
                self.word(string);
                // Bytes and t-strings join only with their own kind.
                if self.chance(1, 4) && !string.contains('b') && !string.starts_with('t') {
                    self.one_of(&["'more'", "f'{x}'", "\"\"\"end\"\"\""]);
                }
            }
            8 => self.one_of(&["None", "True", "False", "..."]),
            _ => self.words(&["(", ")"]),
        }
    }

    fn arguments(&mut self) {
        let positional = self.rng.below(3);
        let keywords = self.rng.below(3);
        let mut first = true;
        for _ in 0..positional {
            if !first {
                self.word(",");
            }
            first = false;
            if self.chance(1, 5) {
                self.word("*");
            }
            self.expr(EXPRESSION);
        }
        for _ in 0..keywords {
            if !first {
                self.word(",");
            }
            first = false;
            if self.chance(1, 4) {
                self.word("**");
                self.expr(EXPRESSION);
            } else {
                self.words(&["key", "="]);
                self.expr(EXPRESSION);
            }
        }
        if !first && self.chance(1, 6) {
            self.word(",");
        }
    }

    fn subscript(&mut self) {
        let count = if self.chance(1, 4) { 2 } else { 1 };
        self.list(count, |g| match g.rng.below(4) {
            0 => {
                if g.chance(1, 2) {
                    g.expr(EXPRESSION);
                }
                g.word(":");
                if g.chance(1, 2) {
                    g.expr(EXPRESSION);
                }
                if g.chance(1, 3) {
                    g.word(":");
                    if g.chance(1, 2) {
                        g.expr(EXPRESSION);
                    }
                }
            }
            1 if count == 2 => {
                g.word("*");
                g.expr(BIT_OR);
            }
            _ => g.expr(EXPRESSION),
        });
    }

    fn display(&mut self) {
        let count = self.rng.below(4);
        match self.rng.below(4) {
            0 => {
                self.word("[");
                self.list(count, Self::element);
                self.word("]");
            }
            1 => {
                self.word("(");
                self.list(count, Self::element);
                if count == 1 {
                    self.word(",");
                }
                self.word(")");
            }
            2 => {
                self.word("{");
                self.list(count.max(1), Self::element);
                self.word("}");
            }
            _ => {
                self.word("{");
                self.list(count, |g| {
                    if g.chance(1, 5) {
                        g.word("**");
                        g.expr(BIT_OR);
                    } else {
                        g.expr(EXPRESSION);
                        g.word(":");
                        g.expr(EXPRESSION);
                    }
                });
                self.word("}");
            }
        }
    }

    fn element(&mut self) {
        if self.chance(1, 6) {
            self.word("*");
            self.expr(BIT_OR);
        } else {
            self.expr(EXPRESSION);
        }
    }

    fn comprehension(&mut self) {
        let (open, close) = *self.rng.pick(&[("[", "]"), ("(", ")"), ("{", "}")]);
        self.word(open);
        self.expr(EXPRESSION);
        if open == "{" && self.chance(1, 2) {
            self.word(":");
            self.expr(EXPRESSION);
        }
        self.comp_clauses();
        self.word(close);
    }

    fn comp_clauses(&mut self) {
        for _ in 0..=self.rng.below(2) {
            if self.function && self.chance(1, 6) {
                self.word("async");
            }
            self.word("for");
            self.targets();
            self.word("in");
            self.expr(OR);
            for _ in 0..self.rng.below(2) {
                self.word("if");
                self.expr(OR);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Form {
    Conditional,
    Lambda,
    Boolean,
    Not,
    Compare,
    Binary,
    Unary,
    Await,
    Call,
    Attribute,
    Subscript,
    Display,
    Comprehension,
    Walrus,
    Atom,
}
