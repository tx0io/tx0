//! Random Rust programs that are syntactically valid, and random layouts for them.
//!
//! A program is a list of top-level items, each a list of tokens: functions, structs,
//! enums, traits, implementations, modules, `use` declarations, constants, statics, type
//! aliases, macro definitions and invocations. Layout is chosen separately when rendering:
//! spaces, tabs, comments and line breaks between tokens. Every layout of a program must
//! give the same tree. Each item starts at the first column, and every line inside an
//! item is indented, as code usually is.

use tx0_testkit::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tok {
    /// A token, separated from the one before by layout.
    Text(String),
    /// A token that follows the one before without layout, as the second `>` of `>>`.
    Glued(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Program {
    pub(crate) items: Vec<Vec<Tok>>,
}

impl Program {
    pub(crate) fn random(seed: u64) -> Self {
        let mut g =
            Gen { rng: Rng::new(seed), out: Vec::new(), depth: 0, looping: false, asynchronous: false };
        let mut items = Vec::new();
        for _ in 0..=g.rng.below(6) {
            g.item();
            items.push(g.take());
        }
        Self { items }
    }

    /// The same as [`Program::random`]; every program is a list of declarations.
    pub(crate) fn random_declarations(seed: u64) -> Self {
        Self::random(seed)
    }

    /// The tokens of all items, for tests that work on the token level.
    pub(crate) fn tokens(&self) -> impl Iterator<Item = &Tok> {
        self.items.iter().flatten()
    }

    /// Renders with a layout chosen by `seed`.
    pub(crate) fn render(&self, seed: u64) -> String {
        let mut rng = Rng::new(seed);
        let mut out = String::new();
        for (index, item) in self.items.iter().enumerate() {
            if index > 0 {
                out.push_str(rng.pick(&[
                    "\n",
                    "\n\n",
                    "\n// a comment\n",
                    "\n/* a\n   block */\n",
                    "\n/// Doc.\n",
                ]));
            }
            let mut layout = Layout::default();
            for (at, tok) in item.iter().enumerate() {
                match tok {
                    Tok::Text(text) => {
                        if at > 0 {
                            layout.gap(&mut rng, &mut out, text);
                        }
                        out.push_str(text);
                        layout.token(text);
                    }
                    Tok::Glued(text) => out.push_str(text),
                }
            }
        }
        out.push('\n');
        out
    }
}

/// Indentation as code is usually laid out: the lines inside braces are indented further
/// than the line with the `{`, and a `}` that starts a line is indented like that line.
#[derive(Default)]
struct Layout {
    line: usize,
    open: Vec<usize>,
}

impl Layout {
    fn token(&mut self, text: &str) {
        match text {
            "{" => self.open.push(self.line),
            "}" => {
                self.open.pop();
            }
            _ => {}
        }
    }

    /// Space before the token `next`: blanks, a comment, or a line break followed by
    /// indentation. No line inside an item starts at the first column.
    fn gap(&mut self, rng: &mut Rng, out: &mut String, next: &str) {
        if rng.chance(1, 8) {
            out.push_str(rng.pick(&["\n", " // note\n", "\n\n", " /* c\n */\n", "\n/* /* nested */ */\n"]));
            self.line = match (self.open.last(), next) {
                (Some(&opener), "}") => opener,
                (Some(&opener), _) => opener + 4 + 4 * rng.index(2),
                (None, _) => 4,
            };
            for _ in 0..self.line.max(1) {
                out.push(' ');
            }
        } else {
            out.push_str(rng.pick(&[" ", " ", " ", "  ", "\t", " /* c */ "]));
        }
    }
}

struct Gen {
    rng: Rng,
    out: Vec<Tok>,
    depth: u32,
    looping: bool,
    asynchronous: bool,
}

const NAMES: [&str; 10] = ["a", "b", "x", "y", "n", "value", "item2", "_tmp", "δ", "r#type"];
const TYPE_NAMES: [&str; 6] = ["String", "Vec", "Option", "T", "Node", "Foo"];
const PRIMITIVES: [&str; 8] = ["u8", "i32", "u64", "usize", "bool", "f64", "char", "str"];
const LITERALS: [&str; 26] = [
    "0",
    "42",
    "1_000_000",
    "0x1F",
    "0o17",
    "0b1010",
    "123u64",
    "1.5",
    "1e9",
    "6.02e+23f64",
    "2.",
    "'a'",
    "'\\n'",
    "'\\''",
    "'\\u{1F600}'",
    "b'x'",
    "\"s\"",
    "\"a\\tb\\\"c\\\\\"",
    "\"line\nbreak\"",
    "r\"raw\"",
    "r#\"has \"quotes\"\"#",
    "b\"bytes\"",
    "br\"raw bytes\"",
    "c\"cstr\"",
    "true",
    "false",
];
const BINARY: [&str; 18] =
    ["+", "-", "*", "/", "%", "&&", "||", "&", "|", "^", "<<", ">>", "==", "!=", "<", "<=", ">", ">="];
const ASSIGN: [&str; 7] = ["=", "+=", "-=", "*=", "|=", "<<=", ">>="];

impl Gen {
    fn take(&mut self) -> Vec<Tok> {
        std::mem::take(&mut self.out)
    }

    fn word(&mut self, text: &str) {
        self.out.push(Tok::Text(text.to_owned()));
    }

    fn pick_word(&mut self, texts: &[&str]) {
        let text = *self.rng.pick(texts);
        self.word(text);
    }

    fn words(&mut self, texts: &[&str]) {
        for text in texts {
            self.word(text);
        }
    }

    /// An operator. Operators that start with `>` are written as adjacent tokens, which
    /// layout must not separate.
    fn operator(&mut self, op: &str) {
        if op.starts_with('>') && op.len() > 1 {
            self.word(">");
            for c in op[1..].chars() {
                self.out.push(Tok::Glued(c.to_string()));
            }
        } else {
            self.word(op);
        }
    }

    fn name(&mut self) {
        self.pick_word(&NAMES);
    }

    /// Calls `body` with one more level of nesting; at the limit, `leaf` instead.
    fn nested(&mut self, body: impl FnOnce(&mut Self), leaf: impl FnOnce(&mut Self)) {
        if self.depth >= 4 {
            leaf(self);
            return;
        }
        self.depth += 1;
        body(self);
        self.depth -= 1;
    }

    fn attribute(&mut self) {
        match self.rng.below(5) {
            0 => self.words(&["#", "[", "derive", "(", "Debug", ",", "Clone", ")", "]"]),
            1 => self.words(&["#", "[", "cfg", "(", "test", ")", "]"]),
            2 => self.words(&["#", "[", "doc", "=", "\"x\"", "]"]),
            3 => self.words(&["#", "[", "allow", "(", "dead_code", ")", "]"]),
            _ => self.words(&["#", "[", "inline", "]"]),
        }
    }

    fn visibility(&mut self) {
        match self.rng.below(5) {
            0 => self.word("pub"),
            1 => self.words(&["pub", "(", "crate", ")"]),
            2 => self.words(&["pub", "(", "in", "crate", "::", "a", ")"]),
            _ => {}
        }
    }

    fn item(&mut self) {
        if self.rng.chance(1, 4) {
            self.attribute();
        }
        match self.rng.below(12) {
            0..=2 => self.function(),
            3 => self.struct_(),
            4 => self.enum_(),
            5 => self.trait_(),
            6 => self.impl_(),
            7 => self.use_(),
            8 => {
                self.visibility();
                let keyword = if self.rng.chance(1, 2) { "const" } else { "static" };
                self.word(keyword);
                self.word("N");
                self.word(":");
                self.type_();
                self.word("=");
                self.expr();
                self.word(";");
            }
            9 => {
                self.words(&["type", "Alias", "<", "T", ">", "="]);
                self.type_();
                self.word(";");
            }
            10 => {
                self.words(&["macro_rules", "!", "m", "{", "(", "$", "x", ":", "expr", ")", "=>", "{"]);
                self.words(&["$", "x", "+", "1", "}", ";", "}"]);
            }
            _ => self.nested(
                |g| {
                    g.words(&["mod", "inner", "{"]);
                    g.item();
                    g.word("}");
                },
                |g| g.words(&["mod", "outside", ";"]),
            ),
        }
    }

    fn generic_params(&mut self) {
        match self.rng.below(4) {
            0 => self.words(&["<", "'a", ",", "T", ":", "Clone", "+", "'a", ">"]),
            1 => self.words(&["<", "const", "N", ":", "usize", ">"]),
            2 => self.words(&["<", "T", "=", "u8", ">"]),
            _ => {}
        }
    }

    fn where_clause(&mut self) {
        if self.rng.chance(1, 4) {
            self.words(&[
                "where", "T", ":", "Into", "<", "u8", ">", ",", "for", "<", "'b", ">", "F", ":", "Fn",
            ]);
            self.words(&["(", "&", "'b", "u8", ")", "->", "bool"]);
        }
    }

    fn function(&mut self) {
        self.visibility();
        let asynchronous = self.rng.chance(1, 4);
        match self.rng.below(5) {
            0 => self.word("const"),
            1 => self.words(&["unsafe", "extern", "\"C\""]),
            _ if asynchronous => self.word("async"),
            _ => {}
        }
        self.word("fn");
        self.name();
        self.generic_params();
        self.word("(");
        if self.rng.chance(1, 3) {
            self.pick_word(&["self", "&self", "&mut self", "mut self"]);
            self.word(",");
        }
        for _ in 0..self.rng.below(3) {
            self.pattern();
            self.word(":");
            self.type_();
            self.word(",");
        }
        self.word(")");
        if self.rng.chance(1, 2) {
            self.word("->");
            self.type_();
        }
        self.where_clause();
        let saved = (self.asynchronous, self.looping);
        self.asynchronous = asynchronous;
        self.looping = false;
        self.block();
        (self.asynchronous, self.looping) = saved;
    }

    fn struct_(&mut self) {
        self.visibility();
        self.words(&["struct", "Point"]);
        self.generic_params();
        match self.rng.below(3) {
            0 => self.word(";"),
            1 => {
                self.word("(");
                self.visibility();
                self.type_();
                self.words(&[",", ")", ";"]);
            }
            _ => {
                self.where_clause();
                self.word("{");
                for _ in 0..self.rng.below(3) {
                    self.visibility();
                    self.name();
                    self.word(":");
                    self.type_();
                    self.word(",");
                }
                self.word("}");
            }
        }
    }

    fn enum_(&mut self) {
        self.words(&["enum", "Shape", "{", "Empty", ",", "Circle", "(", "f64", ")", ",", "Rect", "{"]);
        self.words(&["w", ":", "u32", ",", "h", ":", "u32", "}", ",", "Code", "=", "3", ",", "}"]);
    }

    fn trait_(&mut self) {
        self.words(&[
            "pub", "trait", "Shape", ":", "Clone", "{", "type", "Out", ";", "const", "K", ":", "u8",
        ]);
        self.words(&["=", "1", ";", "fn", "area", "(", "&", "self", ")", "->", "f64", ";"]);
        self.words(&["fn", "name", "(", "&", "self", ")", "->", "String"]);
        self.block();
        self.word("}");
    }

    fn impl_(&mut self) {
        self.word("impl");
        self.generic_params();
        if self.rng.chance(1, 2) {
            self.words(&["Display", "for"]);
        }
        self.type_();
        self.word("{");
        for _ in 0..self.rng.below(3) {
            self.function();
        }
        self.word("}");
    }

    fn use_(&mut self) {
        match self.rng.below(4) {
            0 => self.words(&["use", "std", "::", "io", ";"]),
            1 => self.words(&[
                "use", "crate", "::", "a", "::", "{", "b", ",", "c", "as", "d", ",", "e", "::", "*", "}", ";",
            ]),
            2 => self.words(&["pub", "use", "super", "::", "x", "as", "_", ";"]),
            _ => self.words(&["use", "::", "core", "::", "fmt", "::", "{", "self", ",", "Write", "}", ";"]),
        }
    }

    fn type_(&mut self) {
        self.nested(
            |g| match g.rng.below(12) {
                0 => g.pick_word(&PRIMITIVES),
                1 => {
                    g.pick_word(&TYPE_NAMES);
                    g.word("<");
                    g.type_();
                    g.word(">");
                }
                2 => {
                    g.words(&["&", "'a"]);
                    if g.rng.chance(1, 2) {
                        g.word("mut");
                    }
                    g.type_();
                }
                3 => {
                    g.word("[");
                    g.type_();
                    g.words(&[";", "4", "]"]);
                }
                4 => {
                    g.word("(");
                    g.type_();
                    g.words(&[",", "u8", ")"]);
                }
                5 => g.words(&["fn", "(", "u8", ")", "->", "bool"]),
                6 => g.words(&["impl", "Iterator", "<", "Item", "=", "u8", ">"]),
                7 => g.words(&["Box", "<", "dyn", "Fn", "(", "u8", ")", "->", "u8", "+", "'static", ">"]),
                8 => g.words(&["*", "const", "u8"]),
                9 => g.words(&["<", "T", "as", "Iterator", ">", "::", "Item"]),
                10 => g.words(&[
                    "std",
                    "::",
                    "collections",
                    "::",
                    "HashMap",
                    "<",
                    "String",
                    ",",
                    "Vec",
                    "<",
                    "u8",
                    ">",
                    ">",
                ]),
                _ => g.word("()"),
            },
            |g| g.pick_word(&PRIMITIVES),
        );
    }

    fn pattern(&mut self) {
        self.nested(
            |g| match g.rng.below(9) {
                0 => g.word("_"),
                1 => {
                    g.words(&["(", "a", ","]);
                    g.pattern();
                    g.word(")");
                }
                2 => {
                    g.words(&["Some", "("]);
                    g.pattern();
                    g.word(")");
                }
                3 => g.words(&["Point", "{", "x", ",", "y", ":", "0", ",", "..", "}"]),
                4 => g.words(&["[", "first", ",", "..", ",", "last", "]"]),
                5 => g.words(&["ref", "mut", "n"]),
                6 => g.words(&["&", "(", "a", ",", "b", ")"]),
                7 => g.words(&["mut", "x"]),
                _ => g.name(),
            },
            Self::name,
        );
    }

    /// A pattern for `match` arms and `if let`, with alternatives and ranges.
    fn arm_pattern(&mut self) {
        match self.rng.below(5) {
            0 => self.words(&["1", "..=", "9"]),
            1 => self.words(&["'a'", "|", "'b'"]),
            2 => self.words(&["Shape", "::", "Rect", "{", "w", ",", "..", "}"]),
            3 => self.words(&["n", "@", "0", ".."]),
            _ => self.pattern(),
        }
    }

    fn block(&mut self) {
        self.word("{");
        self.nested(
            |g| {
                for _ in 0..g.rng.below(4) {
                    g.statement();
                }
                if g.rng.chance(1, 2) {
                    g.expr();
                }
            },
            |_| {},
        );
        self.word("}");
    }

    fn statement(&mut self) {
        match self.rng.below(10) {
            0..=2 => {
                self.word("let");
                self.pattern();
                if self.rng.chance(1, 2) {
                    self.word(":");
                    self.type_();
                }
                if self.rng.chance(2, 3) {
                    self.word("=");
                    self.expr();
                }
                self.word(";");
            }
            3 => {
                self.words(&["let", "Some", "(", "v", ")", "=", "opt", "else"]);
                self.words(&["{", "return", ";", "}", ";"]);
            }
            4 => {
                self.name();
                let op = *self.rng.pick(&ASSIGN);
                self.operator(op);
                self.expr();
                self.word(";");
            }
            5 => self.block_like(),
            6 => {
                self.words(&["println", "!", "(", "\"{}\"", ","]);
                self.expr();
                self.words(&[")", ";"]);
            }
            7 => self.nested(Self::function, |g| g.word(";")),
            _ => {
                self.expr();
                self.word(";");
            }
        }
    }

    /// An expression that ends with a block: `if`, `match`, loops, blocks.
    fn block_like(&mut self) {
        self.nested(
            |g| match g.rng.below(7) {
                0 => {
                    g.word("if");
                    g.condition();
                    g.block();
                    if g.rng.chance(1, 2) {
                        g.words(&["else", "if", "x", "{", "}", "else"]);
                        g.block();
                    }
                }
                1 => {
                    g.word("match");
                    g.operand();
                    g.word("{");
                    for _ in 0..=g.rng.below(3) {
                        g.arm_pattern();
                        if g.rng.chance(1, 3) {
                            g.words(&["if", "ok"]);
                        }
                        g.word("=>");
                        if g.rng.chance(1, 2) {
                            g.block();
                        } else {
                            g.expr();
                            g.word(",");
                        }
                    }
                    g.word("}");
                }
                2 => {
                    g.words(&["'outer", ":", "loop"]);
                    g.loop_body();
                }
                3 => {
                    g.word("while");
                    g.condition();
                    g.loop_body();
                }
                4 => {
                    g.word("for");
                    g.pattern();
                    g.word("in");
                    g.operand();
                    g.loop_body();
                }
                5 => {
                    g.word("unsafe");
                    g.block();
                }
                _ => g.block(),
            },
            |g| g.words(&["{", "}"]),
        );
    }

    fn loop_body(&mut self) {
        let saved = self.looping;
        self.looping = true;
        self.block();
        self.looping = saved;
    }

    /// The condition of `if` or `while`, or a scrutinee: no struct expression at the top.
    fn condition(&mut self) {
        match self.rng.below(4) {
            0 => {
                self.words(&["let", "Some", "(", "x", ")", "="]);
                self.operand();
                if self.rng.chance(1, 2) {
                    self.words(&["&&", "let", "Ok", "(", "y", ")", "=", "z"]);
                }
            }
            _ => self.operand(),
        }
    }

    fn expr(&mut self) {
        self.nested(
            |g| match g.rng.below(6) {
                0 => {
                    g.operand();
                    let op = *g.rng.pick(&BINARY);
                    g.operator(op);
                    g.operand();
                }
                1 => {
                    g.words(&["|", "a", ",", "b", ":", "u8", "|"]);
                    g.expr();
                }
                2 => {
                    g.words(&["move", "||", "->", "u8"]);
                    g.block();
                }
                _ => g.operand(),
            },
            |g| g.pick_word(&LITERALS),
        );
    }

    /// An expression that binds as tightly as an operand of a binary operator.
    fn operand(&mut self) {
        self.nested(
            |g| match g.rng.below(22) {
                0..=2 => g.pick_word(&LITERALS),
                3..=4 => g.name(),
                5 => {
                    g.word("(");
                    g.expr();
                    g.word(")");
                }
                6 => {
                    g.word("(");
                    g.expr();
                    g.words(&[",", ")"]);
                }
                7 => {
                    g.word("[");
                    g.expr();
                    g.words(&[";", "3", "]"]);
                }
                8 => {
                    g.pick_word(&["-", "!", "*", "&", "&mut"]);
                    g.operand();
                }
                9 => {
                    g.operand();
                    g.words(&[".", "len", "(", ")"]);
                }
                10 => {
                    g.operand();
                    g.words(&[".", "collect", "::", "<", "Vec", "<", "_", ">", ">", "(", ")"]);
                }
                11 => {
                    g.operand();
                    g.words(&[".", "0"]);
                }
                12 => {
                    g.operand();
                    g.word("[");
                    g.expr();
                    g.word("]");
                }
                13 => {
                    g.words(&["f", "("]);
                    g.expr();
                    g.words(&[",", ")"]);
                }
                14 => {
                    g.words(&["(", "x", "as", "u64", ")"]);
                }
                15 => {
                    g.words(&["Vec", "::", "<", "u8", ">", "::", "new", "(", ")"]);
                }
                16 => {
                    g.words(&["(", "Point", "{", "x", ":"]);
                    g.expr();
                    g.words(&[",", "y", ",", "..", "Default", "::", "default", "(", ")", "}", ")"]);
                }
                17 => {
                    g.words(&["vec", "!", "["]);
                    g.expr();
                    g.words(&[",", "1", "]"]);
                }
                18 => {
                    g.words(&["format", "!", "(", "\"{x}\"", ",", "x", "=", "1", ")"]);
                }
                19 => {
                    g.words(&["(", "0", "..", "n", ")"]);
                }
                20 => {
                    if g.asynchronous {
                        g.words(&["fetch", "(", ")", ".", "await", "?"]);
                    } else if g.looping {
                        g.word("(");
                        g.pick_word(&["break", "continue"]);
                        g.word(")");
                    } else {
                        g.words(&["opt", "?"]);
                    }
                }
                _ => {
                    g.word("(");
                    g.block_like();
                    g.word(")");
                }
            },
            |g| g.pick_word(&LITERALS),
        );
    }
}
