//! Random C# programs that are syntactically valid, and random layouts for them.
//!
//! A program is a list of top-level items, each a list of tokens: `using` directives and
//! declarations of classes, structs, records, interfaces and enums with
//! their members, statements and expressions. Layout is chosen separately when rendering:
//! spaces, comments and line breaks between tokens. Every layout of a program must give
//! the same tree. Each item starts at the first column.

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
        let mut g = Gen { rng: Rng::new(seed), out: Vec::new(), depth: 0 };
        let mut items = Vec::new();
        for _ in 0..g.rng.below(3) {
            g.words(&["using", "System", ".", "Collections", ".", "Generic", ";"]);
            items.push(g.take());
        }
        for _ in 0..=g.rng.below(4) {
            g.type_decl();
            items.push(g.take());
        }
        Self { items }
    }

    /// The tokens of all items, for tests that work on the token level.
    pub(crate) fn tokens(&self) -> impl Iterator<Item = &Tok> {
        self.items.iter().flatten()
    }

    /// Renders with a layout chosen by `seed`.
    pub(crate) fn render(&self, seed: u64) -> String {
        let mut rng = Rng::new(seed);
        let mut out = String::new();
        for item in &self.items {
            let mut first = true;
            for tok in item {
                match tok {
                    Tok::Glued(text) => out.push_str(text),
                    Tok::Text(text) => {
                        if !first {
                            match rng.below(16) {
                                0 => out.push_str("\n    "),
                                1 => out.push_str(" /* note */ "),
                                2 => out.push_str(" // note\n    "),
                                3 => out.push_str("\n\n    "),
                                4 => out.push('\t'),
                                _ => out.push(' '),
                            }
                        }
                        out.push_str(text);
                    }
                }
                first = false;
            }
            out.push('\n');
        }
        out
    }
}

struct Gen {
    rng: Rng,
    out: Vec<Tok>,
    depth: u32,
}

const NAMES: &[&str] = &["a", "b", "count", "items", "value", "_cache", "Name", "data"];
const TYPES: &[&str] = &["int", "string", "bool", "double", "object", "Foo", "var"];

impl Gen {
    fn take(&mut self) -> Vec<Tok> {
        std::mem::take(&mut self.out)
    }

    fn word(&mut self, text: &str) {
        self.out.push(Tok::Text(text.to_owned()));
    }

    fn glued(&mut self, text: &str) {
        self.out.push(Tok::Glued(text.to_owned()));
    }

    fn words(&mut self, words: &[&str]) {
        for w in words {
            self.word(w);
        }
    }

    fn name(&mut self) {
        let n = *self.rng.pick(NAMES);
        self.word(n);
    }

    fn deeper(&self) -> bool {
        self.depth < 4
    }

    fn ty(&mut self) {
        match self.rng.below(9) {
            0 => {
                self.words(&["List", "<"]);
                self.ty_no_var();
                self.word(">");
            }
            1 => {
                self.words(&["Dictionary", "<", "string", ",", "List", "<", "int", ">"]);
                self.glued(">");
            }
            2 => {
                self.ty_no_var();
                self.words(&["[", "]"]);
            }
            3 => {
                self.ty_no_var();
                self.glued("?");
            }
            4 => self.words(&["(", "int", "x", ",", "string", ")"]),
            _ => {
                let t = *self.rng.pick(&TYPES[..TYPES.len() - 1]);
                self.word(t);
            }
        }
    }

    fn ty_no_var(&mut self) {
        let t = *self.rng.pick(&TYPES[..TYPES.len() - 1]);
        self.word(t);
    }

    fn modifiers(&mut self) {
        if self.rng.chance(1, 3) {
            self.words(&["[", "Obsolete", "(", "\"old\"", ")", "]"]);
        }
        let m = *self.rng.pick(&["public", "private", "internal", "protected internal", "public static", ""]);
        for w in m.split_whitespace() {
            self.word(w);
        }
    }

    fn type_decl(&mut self) {
        self.modifiers();
        match self.rng.below(6) {
            0 => {
                self.words(&["enum", "Color", "{", "Red", ",", "Green", "=", "2", ",", "Blue", "}"]);
                return;
            }
            1 => {
                self.words(&["record", "Point", "(", "int", "X", ",", "int", "Y", ")", ";"]);
                return;
            }
            2 => self.words(&["interface", "IShape", "{", "double", "Area", "(", ")", ";", "}"]),
            3 => self.words(&["struct", "Pair", "<", "T", ">", "where", "T", ":", "struct"]),
            4 => self.words(&["class", "Service", "(", "int", "limit", ")", ":", "Base", "(", "limit", ")"]),
            _ => self.words(&["partial", "class", "Widget", ":", "IDisposable"]),
        }
        if self.out.last() == Some(&Tok::Text("}".to_owned())) {
            return;
        }
        self.word("{");
        for _ in 0..=self.rng.below(5) {
            self.member();
        }
        self.word("}");
    }

    fn member(&mut self) {
        self.modifiers();
        match self.rng.below(6) {
            0 => {
                self.ty();
                self.name();
                if self.rng.chance(1, 2) {
                    self.word("=");
                    self.expr();
                }
                self.word(";");
            }
            1 => {
                self.ty();
                self.word("Prop");
                self.words(&["{", "get", ";", "set", ";", "}"]);
            }
            2 => {
                self.ty();
                self.words(&["Computed", "=>"]);
                self.expr();
                self.word(";");
            }
            3 => {
                self.words(&[
                    "async", "Task", "<", "int", ">", "RunAsync", "(", "int", "n", ",", "string", "s", "=",
                    "null", ")",
                ]);
                self.block();
            }
            _ => {
                self.words(&[
                    "void", "Method", "<", "T", ">", "(", "T", "arg", ",", "ref", "int", "x", ")", "where",
                    "T", ":", "class",
                ]);
                self.block();
            }
        }
    }

    fn block(&mut self) {
        self.word("{");
        if self.deeper() {
            self.depth += 1;
            for _ in 0..self.rng.below(5) {
                self.statement();
            }
            self.depth -= 1;
        }
        self.word("}");
    }

    fn statement(&mut self) {
        match self.rng.below(14) {
            0 => {
                self.ty();
                self.name();
                self.word("=");
                self.expr();
                self.word(";");
            }
            1 => {
                self.words(&["if", "("]);
                self.expr();
                self.word(")");
                self.block();
                if self.rng.chance(1, 2) {
                    self.word("else");
                    self.block();
                }
            }
            2 => {
                self.words(&["foreach", "(", "var", "item", "in"]);
                self.expr();
                self.word(")");
                self.block();
            }
            3 => {
                self.words(&["for", "(", "int", "i", "=", "0", ";", "i", "<", "n", ";", "i", "++", ")"]);
                self.block();
            }
            4 => {
                self.words(&["switch", "("]);
                self.expr();
                self.words(&[
                    ")", "{", "case", "1", ":", "case", "int", "k", "when", "k", ">", "2", ":", "break", ";",
                    "default", ":", "return", ";", "}",
                ]);
            }
            5 => {
                self.words(&["try"]);
                self.block();
                self.words(&[
                    "catch",
                    "(",
                    "Exception",
                    "e",
                    ")",
                    "when",
                    "(",
                    "e",
                    "is",
                    "not",
                    "null",
                    ")",
                ]);
                self.block();
                self.word("finally");
                self.block();
            }
            6 => {
                self.words(&["using", "var", "stream", "=", "new", "MemoryStream", "(", ")", ";"]);
            }
            7 => {
                self.words(&["await", "Task", ".", "Delay", "("]);
                self.expr();
                self.words(&[")", ";"]);
            }
            8 => {
                self.words(&["return"]);
                self.expr();
                self.word(";");
            }
            9 => {
                self.words(&["int", "Local", "(", "int", "x", ")", "=>", "x", "*", "2", ";"]);
            }
            10 => {
                self.words(&["lock", "(", "this", ")"]);
                self.block();
            }
            _ => {
                self.expr();
                self.word(";");
            }
        }
    }

    #[allow(clippy::too_many_lines, reason = "one arm per shape of expression")]
    fn expr(&mut self) {
        if !self.deeper() {
            self.atom();
            return;
        }
        self.depth += 1;
        match self.rng.below(22) {
            0 => {
                self.atom();
                let op = *self.rng.pick(&[
                    "+", "-", "*", "/", "%", "&&", "||", "==", "!=", "<", "<=", "??", "&", "|", "^", "<<",
                ]);
                self.word(op);
                self.expr();
            }
            1 => {
                self.atom();
                self.word(">");
                self.glued(">");
                self.atom();
            }
            2 => {
                self.atom();
                self.word(">");
                self.glued("=");
                self.atom();
            }
            3 => {
                self.word("(");
                self.expr();
                self.words(&[")", "?"]);
                self.expr();
                self.word(":");
                self.expr();
            }
            4 => {
                self.words(&["x", "=>"]);
                self.expr();
            }
            5 => {
                self.words(&["(", "int", "a", ",", "int", "b", ")", "=>", "{", "return", "a", ";", "}"]);
            }
            6 => {
                self.atom();
                self.words(&[
                    "switch",
                    "{",
                    "0",
                    "=>",
                    "\"zero\"",
                    ",",
                    ">",
                    "5",
                    "and",
                    "<",
                    "10",
                    "=>",
                    "\"mid\"",
                    ",",
                    "Foo",
                    "{",
                    "Name",
                    ":",
                    "\"x\"",
                    "}",
                    "f",
                    "=>",
                    "f",
                    ".",
                    "Name",
                    ",",
                    "_",
                    "=>",
                    "\"other\"",
                    "}",
                ]);
            }
            7 => {
                self.atom();
                self.words(&["is", "string", "s", "&&", "s", ".", "Length", ">", "0"]);
            }
            8 => {
                self.words(&[
                    "from",
                    "x",
                    "in",
                    "items",
                    "where",
                    "x",
                    ">",
                    "1",
                    "orderby",
                    "x",
                    "descending",
                    "select",
                    "x",
                    "*",
                    "2",
                ]);
            }
            9 => {
                self.words(&["new", "List", "<", "int", ">", "{", "1", ",", "2", ",", "3", "}"]);
            }
            10 => {
                self.words(&["new", "Foo", "(", ")", "{", "Name", "=", "\"n\"", ",", "Count", "=", "1", "}"]);
            }
            11 => {
                self.words(&["$\"value {", "a", ",", "5"]);
                self.glued(":");
                self.glued("F2");
                self.glued("} and {");
                self.words(&["b", "}\""]);
            }
            12 => {
                self.words(&["(", "int", ")"]);
                self.atom();
            }
            13 => {
                self.words(&["[", "1", ",", "..", "items", "]"]);
            }
            14 => {
                self.atom();
                self.words(&["?.", "Name", "??", "\"none\""]);
            }
            15 => {
                self.words(&["await", "LoadAsync", "<", "int", ">", "(", "a", ",", "out", "var", "r", ")"]);
            }
            16 => {
                self.words(&["typeof", "(", "Dictionary", "<", ",", ">", ")"]);
            }
            17 => {
                self.atom();
                self.words(&["with", "{", "X", "=", "1", "}"]);
            }
            18 => {
                self.words(&["(", "a", ",", "b", ")"]);
            }
            _ => {
                self.name();
                self.word(".");
                self.word("Method");
                self.word("(");
                self.expr();
                self.word(")");
            }
        }
        self.depth -= 1;
    }

    fn atom(&mut self) {
        match self.rng.below(8) {
            0 => self.word("42"),
            1 => self.word("\"text\""),
            2 => self.word("@\"C:\\dir\""),
            3 => self.word("null"),
            4 => self.word("3.5e2"),
            5 => self.word("'c'"),
            _ => self.name(),
        }
    }
}
