//! Random C programs that are valid GNU C, and random layouts for them.
//!
//! A program is a list of top-level items, each a list of tokens: a fixed prelude of
//! types and globals, then directives, declarations, typedefs and function definitions
//! with statements and expressions of all kinds, GNU extensions and directives inside
//! functions included. Every directive is an item of its own at the top level, as it is a
//! node of its own in the tree. Layout is chosen separately when rendering: spaces, tabs,
//! comments and line breaks between tokens, with lines indented as code usually is.
//! Every layout of a program must give the same tree.
//!
//! The programs are meant to be accepted by `gcc -std=gnu17 -fsyntax-only`, and the
//! differential test checks that they are. Everything has type `int` or is used as one,
//! so that the generator needs no type checker of its own.

use tx0_testkit::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tok {
    /// A token, separated from the one before by layout.
    Text(String),
    /// A whole directive, on a line of its own.
    Directive(String),
    /// A line break, where the parser needs one, as after a macro that makes a statement.
    Break,
}

#[derive(Clone, Debug)]
pub(crate) struct Program {
    pub(crate) items: Vec<Vec<Tok>>,
}

/// Lvalues of type `int` that are visible in every function, as tokens.
const LVALUES: [&[&str]; 12] = [
    &["a"],
    &["b"],
    &["x"],
    &["y"],
    &["g0"],
    &["g1"],
    &["arr", "[", "1", "]"],
    &["s", ".", "a"],
    &["sp", "->", "a"],
    &["st", ".", "b", "[", "2", "]"],
    &["*", "p"],
    &["*", "gp"],
];
const LITERALS: [&str; 15] = [
    "0", "1", "42", "0x1F", "017", "0b101", "10u", "7L", "3ull", "'a'", "'\\n'", "L'x'", "u'y'", "'\\x41'",
    "E1",
];

impl Program {
    pub(crate) fn random(seed: u64) -> Self {
        let mut g = Gen::new(seed);
        let mut items = Vec::new();
        for item in PRELUDE {
            g.words(item);
            items.push(g.take());
        }
        for _ in 0..=g.rng.below(6) {
            g.item(&mut items);
        }
        Self { items }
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
                    "\n/** Doc. */\n",
                ]));
            }
            let mut layout = Layout::default();
            for (at, tok) in item.iter().enumerate() {
                match tok {
                    Tok::Text(text) => {
                        if at > 0 && !out.ends_with('\n') {
                            layout.gap(&mut rng, &mut out, text);
                        } else if at > 0 {
                            layout.indent(&mut rng, &mut out, text);
                        }
                        out.push_str(text);
                        layout.token(text);
                    }
                    Tok::Directive(text) => {
                        // A directive starts a line, also after a line continuation.
                        if !out.is_empty() && !out.ends_with('\n') || out.ends_with("\\\n") {
                            out.push('\n');
                        }
                        if rng.chance(1, 4) {
                            out.push_str("  ");
                        }
                        out.push_str(text);
                        out.push('\n');
                    }
                    Tok::Break => {
                        if !out.ends_with('\n') {
                            out.push('\n');
                        }
                    }
                }
            }
        }
        out.push('\n');
        out
    }
}

/// Types and globals every program declares, each an item.
const PRELUDE: [&[&str]; 7] = [
    &[
        "struct", "S", "{", "int", "a", ";", "int", "b", "[", "4", "]", ";", "struct", "S", "*", "next", ";",
        "unsigned", "f", ":", "3", ";", "}", ";",
    ],
    &["typedef", "int", "T", ";"],
    &["typedef", "struct", "S", "S_t", ";"],
    &["enum", "E", "{", "E0", ",", "E1", "=", "5", ",", "E2", ",", "}", ";"],
    &["int", "g0", ",", "g1", "=", "2", ",", "arr", "[", "10", "]", ",", "*", "gp", ";"],
    &["struct", "S", "s", ",", "*", "sp", ";"],
    &["static", "int", "twice", "(", "int", "v", ")", "{", "return", "v", "*", "2", ";", "}"],
];

/// Indentation as code is usually laid out: the lines inside braces are indented further
/// than the line with the `{`, and a `}` that starts a line is indented like that line.
/// Lines that continue a statement are indented a little more.
#[derive(Default)]
struct Layout {
    /// Indentation of the current line.
    line: usize,
    /// Indentation of the lines that opened the braces still open.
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

    /// Indentation for a token at the start of a line.
    fn indent(&mut self, rng: &mut Rng, out: &mut String, next: &str) {
        self.line = match (self.open.last(), next) {
            (Some(&opener), "}") => opener,
            (Some(&opener), _) => opener + 2 + 2 * rng.index(3),
            (None, _) => 2 + 2 * rng.index(2),
        };
        for _ in 0..self.line / 2 {
            out.push_str("  ");
        }
    }

    /// Space before the token `next`: blanks, a comment, or a line break followed by
    /// indentation. No line inside an item starts at the first column.
    fn gap(&mut self, rng: &mut Rng, out: &mut String, next: &str) {
        if rng.chance(1, 8) {
            out.push_str(rng.pick(&["\n", " // note\n", "\n\n", " /* c\n */\n", " \\\n"]));
            self.indent(rng, out, next);
        } else {
            out.push_str(rng.pick(&[" ", " ", " ", "  ", "\t", " /* c */ "]));
        }
    }
}

struct Gen {
    rng: Rng,
    out: Vec<Tok>,
    depth: u32,
    /// Counter for fresh names.
    fresh: u32,
    /// Functions defined so far, with the number of their parameters.
    functions: Vec<(String, usize)>,
    /// Labels of the function being generated.
    labels: Vec<String>,
    /// Inside a loop, where `break` and `continue` are allowed.
    looping: bool,
}

impl Gen {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            out: Vec::new(),
            depth: 0,
            fresh: 0,
            functions: vec![("twice".to_owned(), 1)],
            labels: Vec::new(),
            looping: false,
        }
    }

    fn take(&mut self) -> Vec<Tok> {
        std::mem::take(&mut self.out)
    }

    fn word(&mut self, text: &str) {
        self.out.push(Tok::Text(text.to_owned()));
    }

    fn words(&mut self, texts: &[&str]) {
        for text in texts {
            self.word(text);
        }
    }

    fn directive(&mut self, text: &str) {
        self.out.push(Tok::Directive(text.to_owned()));
    }

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    /// One or more top-level items.
    fn item(&mut self, items: &mut Vec<Vec<Tok>>) {
        match self.rng.below(12) {
            0 => {
                let name = self.name("M");
                let text = *self.rng.pick(&[
                    "#define {}(v) ((v) + 1)",
                    "#define {} 3",
                    "#define {}(v, ...) twice(v)",
                    "#define {}(v) \\\n  ((v) * 2)",
                ]);
                self.directive(&text.replace("{}", &name));
                items.push(self.take());
            }
            1 => {
                let text = *self.rng.pick(&[
                    "#pragma GCC diagnostic ignored \"-Wunused\"",
                    "#include <stddef.h>",
                    "#ident \"generated\"",
                    "#undef NOT_DEFINED",
                    "#",
                ]);
                self.directive(text);
                items.push(self.take());
            }
            2 => {
                // An inactive branch with text that is not C, before the `#endif`.
                self.directive("#if 0");
                items.push(self.take());
                self.directive("this is ' not C } {\n#endif");
                items.push(self.take());
            }
            3 => {
                // Alternatives that are both parsed.
                let name = self.name("alt");
                self.directive("#ifdef NOT_DEFINED");
                items.push(self.take());
                self.words(&["int", &name, "=", "1", ";"]);
                items.push(self.take());
                self.directive("#else");
                items.push(self.take());
                self.words(&["int", &name, "=", "2", ";"]);
                items.push(self.take());
                self.directive("#endif");
                items.push(self.take());
            }
            4 => {
                self.global();
                items.push(self.take());
            }
            5 => {
                let name = self.name("T");
                match self.rng.below(3) {
                    0 => self.words(&["typedef", "unsigned", "long", &name, ";"]),
                    1 => self.words(&[
                        "typedef", "struct", "{", "int", "x", ";", "T", "y", "[", "2", "]", ";", "}", &name,
                        ";",
                    ]),
                    _ => self
                        .words(&["typedef", "int", "(", "*", &name, ")", "(", "int", ",", "int", ")", ";"]),
                }
                items.push(self.take());
                let var = self.name("v");
                self.words(&["static", &name, &var, ";"]);
                items.push(self.take());
            }
            6 => {
                self.words(&[
                    "_Static_assert",
                    "(",
                    "sizeof",
                    "(",
                    "int",
                    ")",
                    "==",
                    "4",
                    ",",
                    "\"int\"",
                    ")",
                    ";",
                ]);
                items.push(self.take());
            }
            7 => {
                let name = self.name("f");
                self.words(&["int", &name, "(", "int", ",", "T", ")", ";"]);
                items.push(self.take());
            }
            8 => {
                // An attribute macro, which the parser has to recognize without its
                // definition.
                let name = self.name("__attr");
                self.directive(&format!("#define {name} __attribute__((unused))"));
                items.push(self.take());
                let var = self.name("unused");
                self.words(&["static", "int", &name, &var, ";"]);
                items.push(self.take());
            }
            _ => {
                self.function();
                items.push(self.take());
            }
        }
    }

    fn global(&mut self) {
        let name = self.name("glob");
        match self.rng.below(7) {
            0 => {
                self.words(&["int", &name, "=", "("]);
                self.constant();
                self.words(&[")", ";"]);
            }
            1 => self.words(&[
                "struct", "S", &name, "=", "{", ".", "a", "=", "1", ",", ".", "b", "=", "{", "[", "0", "...",
                "2", "]", "=", "3", "}", ",", ".", "next", "=", "0", "}", ";",
            ]),
            2 => self.words(&[
                "int", &name, "[", "]", "=", "{", "[", "0", "...", "2", "]", "=", "1", ",", "[", "5", "]",
                "=", "2", ",", "}", ";",
            ]),
            3 => self.words(&["static", "const", "char", "*", &name, "=", "\"x\"", "\"y\"", ";"]),
            4 => self.words(&[
                "__extension__",
                "static",
                "__int128",
                &name,
                "__attribute__",
                "(",
                "(",
                "aligned",
                "(",
                "16",
                ")",
                ")",
                ")",
                ";",
            ]),
            5 => self.words(&["extern", "_Thread_local", "int", &name, ";"]),
            _ => self.words(&[
                "static", "_Alignas", "(", "8", ")", "volatile", "unsigned", "char", &name, "[", "3", "]",
                ";",
            ]),
        }
    }

    /// An integer constant expression.
    fn constant(&mut self) {
        match self.rng.below(4) {
            0 => {
                let literal = *self.rng.pick(&LITERALS);
                self.word(literal);
            }
            1 => self.words(&["sizeof", "(", "struct", "S", ")"]),
            2 => self.words(&["__builtin_offsetof", "(", "struct", "S", ",", "b", "[", "1", "]", ")"]),
            _ => self.words(&["1", "<<", "3", "|", "E2"]),
        }
    }

    fn function(&mut self) {
        let name = self.name("fn");
        self.labels = (0..self.rng.below(3)).map(|i| format!("L{i}")).collect();
        match self.rng.below(5) {
            0 => {
                // K&R.
                self.words(&["int", &name, "(", "x", ",", "y", ")", "int", "x", ";", "T", "y", ";"]);
            }
            1 => self.words(&[
                "static",
                "inline",
                "int",
                "__attribute__",
                "(",
                "(",
                "noinline",
                ")",
                ")",
                &name,
                "(",
                "int",
                "x",
                ",",
                "T",
                "y",
                ")",
            ]),
            2 => {
                self.words(&["static", "int"]);
                self.out.push(Tok::Break);
                self.words(&[&name, "(", "int", "x", ",", "int", "y", ")"]);
            }
            _ => self.words(&["int", &name, "(", "int", "x", ",", "int", "y", ")"]),
        }
        self.word("{");
        self.words(&["int", "a", "=", "x", ",", "b", "=", "y", ";"]);
        self.words(&["int", "*", "p", "=", "&", "a", ";"]);
        self.words(&["struct", "S", "st", "=", "{", "0", "}", ";"]);
        let labels = self.labels.clone();
        let mut placed = 0;
        for _ in 0..=self.rng.below(6) {
            if placed < labels.len() && self.rng.chance(1, 3) {
                self.words(&[&labels[placed], ":", ";"]);
                placed += 1;
            }
            self.statement();
        }
        for label in &labels[placed..] {
            self.words(&[label, ":", ";"]);
        }
        self.words(&["(", "void", ")", "p", ";", "(", "void", ")", "st", ";"]);
        self.word("return");
        self.expr();
        self.words(&[";", "}"]);
        self.functions.push((name, 2));
    }

    fn statement(&mut self) {
        if self.depth > 3 {
            self.simple_statement();
            return;
        }
        self.depth += 1;
        match self.rng.below(22) {
            0 => {
                self.words(&["if", "("]);
                self.expr();
                self.word(")");
                self.statement();
                while self.rng.chance(1, 3) {
                    self.words(&["else", "if", "("]);
                    self.expr();
                    self.word(")");
                    self.statement();
                }
                if self.rng.chance(1, 2) {
                    self.word("else");
                    self.statement();
                }
            }
            1 => {
                self.words(&["while", "("]);
                self.expr();
                self.word(")");
                self.loop_body();
            }
            2 => {
                self.word("do");
                self.loop_body();
                self.words(&["while", "("]);
                self.expr();
                self.words(&[")", ";"]);
            }
            3 => {
                let i = self.name("i");
                self.words(&["for", "(", "int", &i, "=", "0", ";", &i, "<", "3", ";", &i, "++", ")"]);
                self.loop_body();
            }
            4 => {
                self.words(&["for", "(", ";", ";", ")", "{", "break", ";", "}"]);
            }
            5 => {
                self.words(&["switch", "("]);
                self.expr();
                self.words(&[")", "{"]);
                let mut value = 0;
                for _ in 0..=self.rng.below(3) {
                    value += 1 + self.rng.below(3);
                    self.words(&["case", &value.to_string()]);
                    if self.rng.chance(1, 3) {
                        value += 2;
                        self.words(&["...", &value.to_string()]);
                    }
                    self.word(":");
                    self.simple_statement();
                    self.words(&["break", ";"]);
                }
                self.words(&["default", ":", ";", "}"]);
            }
            6 => {
                self.word("{");
                for _ in 0..self.rng.below(3) {
                    self.statement();
                }
                self.word("}");
            }
            7 => {
                // In braces, since a declaration is not a statement.
                self.word("{");
                self.declaration();
                self.word("}");
            }
            8 if !self.labels.is_empty() => {
                let label = self.rng.pick(&self.labels).clone();
                if self.rng.chance(1, 2) {
                    self.words(&["goto", &label, ";"]);
                } else {
                    let v = self.name("lp");
                    self.words(&["{", "void", "*", &v, "=", "&&", &label, ";", "goto", "*", &v, ";", "}"]);
                }
            }
            9..=14 => self.gnu_statement(),
            15 if self.looping => {
                let word = *self.rng.pick(&["break", "continue"]);
                self.words(&[word, ";"]);
            }
            _ => self.simple_statement(),
        }
        self.depth -= 1;
    }

    /// A statement with GNU extensions or directives.
    fn gnu_statement(&mut self) {
        match self.rng.below(6) + 9 {
            9 => {
                let asm = *self.rng.pick(&[
                    &[
                        "__asm__",
                        "__volatile__",
                        "(",
                        "\"\"",
                        ":",
                        "\"=r\"",
                        "(",
                        "a",
                        ")",
                        ":",
                        "\"r\"",
                        "(",
                        "b",
                        ")",
                        ":",
                        "\"memory\"",
                        ")",
                        ";",
                    ][..],
                    &["asm", "(", "\"nop\"", ")", ";"],
                    &["__asm__", "(", "\"\"", ":", ":", ":", "\"cc\"", ")", ";"],
                    &[
                        "asm", "volatile", "(", "\"\"", ":", "[", "out", "]", "\"=r\"", "(", "a", ")", ")",
                        ";",
                    ],
                ]);
                self.words(asm);
            }
            10 => {
                // A local label in a block of its own.
                let label = self.name("LL");
                self.words(&["{", "__label__", &label, ";", &label, ":", "a", "++", ";", "}"]);
            }
            11 => {
                self.directive("#if 1");
                self.statement();
                self.directive("#endif");
            }
            12 => {
                self.directive("#ifdef NOT_DEFINED");
                self.simple_statement();
                self.directive("#else");
                self.simple_statement();
                self.directive("#endif");
            }
            13 => {
                // A loop macro and a macro that makes nothing, in a block.
                self.word("{");
                let name = self.name("FOREACH");
                self.directive(&format!("#define {name}(i, n) for (int i = 0; i < n; i++)"));
                let i = self.name("k");
                self.words(&[&name, "(", &i, ",", "3", ")", "{", "a", "+=", &i, ";", "}"]);
                let nothing = self.name("NOTHING");
                self.directive(&format!("#define {nothing}"));
                self.word(&nothing);
                self.out.push(Tok::Break);
                self.words(&["a", "++", ";", "}"]);
            }
            14 => {
                // An operand made of a directive in the middle of an expression.
                self.words(&["a", "=", "1"]);
                self.directive("#if 1");
                self.words(&["+", "2"]);
                self.directive("#endif");
                self.word(";");
            }
            _ => unreachable!("six cases"),
        }
    }

    fn loop_body(&mut self) {
        let looping = std::mem::replace(&mut self.looping, true);
        self.statement();
        self.looping = looping;
    }

    fn declaration(&mut self) {
        let name = self.name("v");
        match self.rng.below(9) {
            0 => {
                self.words(&["int", &name, "="]);
                self.expr();
                self.word(";");
            }
            1 => {
                self.words(&["T", &name, "="]);
                self.expr();
                self.word(";");
            }
            2 => self.words(&["S_t", "*", &name, "=", "sp", ";"]),
            3 => self.words(&["static", "int", &name, ";"]),
            4 => self.words(&["register", "int", &name, "=", "1", ";"]),
            5 => self.words(&["__typeof__", "(", "a", ")", &name, "=", "a", ";"]),
            6 => {
                let other = self.name("q");
                self.words(&["int", "*", "const", &name, "=", "&", "b", ",", "*", &other, "=", "0", ";"]);
            }
            7 => self.words(&[
                "struct", "S", &name, "=", "{", ".", "a", "=", "1", ",", ".", "b", "=", "{", "1", ",", "2",
                "}", "}", ";",
            ]),
            _ => self.words(&["_Bool", &name, "=", "a", ">", "b", ";"]),
        }
    }

    fn simple_statement(&mut self) {
        match self.rng.below(6) {
            0 => {
                self.lvalue();
                let operator = *self.rng.pick(&["=", "+=", "-=", "*=", "|=", "<<=", "%="]);
                self.word(operator);
                if operator == "%=" {
                    self.word("7");
                } else {
                    self.expr();
                }
                self.word(";");
            }
            1 => {
                if self.rng.chance(1, 2) {
                    self.lvalue();
                    self.words(&["++", ";"]);
                } else {
                    self.word("--");
                    self.lvalue();
                    self.word(";");
                }
            }
            2 => {
                self.call();
                self.word(";");
            }
            3 => self.word(";"),
            _ => {
                // Cast to `void`, since `a * b;` would read as a declaration.
                self.words(&["(", "void", ")", "("]);
                self.expr();
                self.words(&[")", ";"]);
            }
        }
    }

    /// An expression of type `int`.
    fn expr(&mut self) {
        if self.depth > 6 || self.rng.chance(1, 3) {
            self.operand();
            return;
        }
        self.depth += 1;
        match self.rng.below(20) {
            0..=5 => {
                self.operand();
                let operator = *self.rng.pick(&[
                    "+", "-", "*", "&", "|", "^", "<<", ">>", "&&", "||", "<", ">", "<=", ">=", "==", "!=",
                ]);
                self.word(operator);
                self.expr();
            }
            6 => {
                let operator = *self.rng.pick(&["-", "+", "!", "~"]);
                self.word(operator);
                self.operand();
            }
            7 => {
                self.expr();
                self.word("?");
                if self.rng.chance(1, 2) {
                    self.expr();
                }
                self.word(":");
                self.expr();
            }
            8 => {
                let cast = *self.rng.pick(&[
                    &["(", "long", ")"][..],
                    &["(", "T", ")"],
                    &["(", "unsigned", "char", ")"],
                    &["(", "int", ")"],
                ]);
                self.words(cast);
                self.operand();
            }
            9 => {
                self.words(&["(", "{", "int", "t", "="]);
                self.expr();
                self.words(&[";", "t", "+", "1", ";", "}", ")"]);
            }
            10 => {
                self.words(&["_Generic", "("]);
                self.operand();
                self.words(&[",", "int", ":", "1", ",", "long", ":", "2", ",", "default", ":", "3", ")"]);
            }
            11 => {
                self.words(&["(", "T", ")", "{"]);
                self.expr();
                self.word("}");
            }
            12 => {
                self.word("(");
                self.lvalue();
                self.word("=");
                self.expr();
                self.word(")");
            }
            13 => {
                self.word("(");
                self.expr();
                self.word(",");
                self.expr();
                self.word(")");
            }
            14 => {
                let size = *self.rng.pick(&[
                    &["sizeof", "(", "int", ")"][..],
                    &["sizeof", "a"],
                    &["sizeof", "(", "struct", "S", "*", ")"],
                    &["_Alignof", "(", "T", ")"],
                    &["__alignof__", "(", "S_t", ")"],
                    &["sizeof", "(", "\"ab\"", "\"cd\"", ")"],
                    &["__builtin_types_compatible_p", "(", "int", ",", "T", ")"],
                    &["(", "int", ")", "1.5e3"],
                    &["(", "int", ")", "0x1p4"],
                ]);
                self.words(size);
            }
            15 => {
                self.words(&["__extension__", "("]);
                self.expr();
                self.word(")");
            }
            16 => {
                self.words(&["(", "(", "S_t", "*", ")", "sp", ")", "->", "a"]);
            }
            _ => {
                self.word("(");
                self.expr();
                self.word(")");
            }
        }
        self.depth -= 1;
    }

    fn operand(&mut self) {
        match self.rng.below(6) {
            0 => {
                let literal = *self.rng.pick(&LITERALS);
                self.word(literal);
            }
            1 => self.call(),
            _ => self.lvalue(),
        }
    }

    fn lvalue(&mut self) {
        let lvalue = *self.rng.pick(&LVALUES);
        self.words(lvalue);
    }

    /// A call of a function defined earlier, with operands as arguments.
    fn call(&mut self) {
        let (function, arity) = self.rng.pick(&self.functions).clone();
        self.words(&[&function, "("]);
        for index in 0..arity {
            if index > 0 {
                self.word(",");
            }
            self.operand();
        }
        self.word(")");
    }
}
