//! Random Go programs that are syntactically valid, and random layouts for them.
//!
//! A program is a list of top-level items, each a list of tokens. Layout is chosen
//! separately when rendering, so one program can be printed in many ways that must all
//! parse to the same tree: with spaces, tabs, comments and line breaks wherever Go allows
//! them, and with each statement separator written as `;` or left to semicolon insertion.

use tx0_testkit::Rng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tok {
    Text(String),
    /// Ends a statement, declaration or field: `;`, or a line break where that inserts one.
    Sep,
}

#[derive(Clone, Debug)]
pub(crate) struct Program {
    pub(crate) items: Vec<Vec<Tok>>,
}

impl Program {
    pub(crate) fn random(seed: u64) -> Self {
        let mut g = Gen { rng: Rng::new(seed), out: Vec::new(), depth: 0 };
        let mut items = Vec::new();
        g.words(&["package", "main"]);
        g.sep();
        items.push(g.take());
        for _ in 0..g.rng.below(3) {
            g.import();
            items.push(g.take());
        }
        for _ in 0..=g.rng.below(8) {
            match g.rng.below(10) {
                0..=4 => g.func(),
                5 | 6 => g.type_decl(),
                7 => g.value_decl("var"),
                8 => g.value_decl("const"),
                _ => g.method(),
            }
            g.sep();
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
        for (index, item) in self.items.iter().enumerate() {
            if index > 0 && rng.chance(1, 4) {
                out.push_str(rng.pick(&["\n", "// a comment\n", "/* a\n   block */\n"]));
            }
            let mut prev: Option<&str> = None;
            for (at, tok) in item.iter().enumerate() {
                let last = at + 1 == item.len();
                match tok {
                    Tok::Text(text) => {
                        if let Some(prev) = prev {
                            gap(&mut rng, &mut out, prev);
                        }
                        out.push_str(text);
                        prev = Some(text);
                    }
                    Tok::Sep => {
                        separator(&mut rng, &mut out, prev.is_some_and(ends_line), last);
                        prev = Some(";");
                    }
                }
            }
        }
        out
    }
}

/// Space between two tokens of one item. A line break is allowed only where it does not
/// insert a semicolon, and is always followed by indentation, so that no line inside an
/// item starts at the first column.
fn gap(rng: &mut Rng, out: &mut String, prev: &str) {
    if !ends_line(prev) && rng.chance(1, 8) {
        out.push_str(rng.pick(&["\n", " // note\n", "\n\n"]));
        indent(rng, out);
    } else {
        out.push_str(rng.pick(&[" ", " ", " ", "  ", "\t", " /* c */ "]));
    }
}

fn separator(rng: &mut Rng, out: &mut String, can_insert: bool, item_end: bool) {
    let inserted = can_insert && rng.chance(1, 2);
    if !inserted {
        out.push(';');
    }
    if item_end {
        out.push_str(rng.pick(&["\n", " // end\n", "\n\n"]));
    } else if inserted || rng.chance(1, 2) {
        out.push_str(rng.pick(&["\n", " // next\n", "\n\n"]));
        indent(rng, out);
    } else {
        out.push(' ');
    }
}

fn indent(rng: &mut Rng, out: &mut String) {
    for _ in 0..=rng.below(3) {
        out.push('\t');
    }
}

/// Whether a line break after this token would insert a semicolon.
pub(crate) fn ends_line(token: &str) -> bool {
    let first = token.as_bytes()[0];
    let word_or_literal = first.is_ascii_alphanumeric()
        || matches!(first, b'_' | b'"' | b'`' | b'\'')
        || first == b'.' && token.len() > 1 && token != "..."
        || !first.is_ascii();
    matches!(token, "break" | "continue" | "fallthrough" | "return" | "++" | "--" | ")" | "]" | "}")
        || word_or_literal && !is_keyword(token)
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "break"
            | "case"
            | "chan"
            | "const"
            | "continue"
            | "default"
            | "defer"
            | "else"
            | "fallthrough"
            | "for"
            | "func"
            | "go"
            | "goto"
            | "if"
            | "import"
            | "interface"
            | "map"
            | "package"
            | "range"
            | "return"
            | "select"
            | "struct"
            | "switch"
            | "type"
            | "var"
    )
}

struct Gen {
    rng: Rng,
    out: Vec<Tok>,
    depth: u32,
}

const NAMES: [&str; 12] = ["a", "b", "x", "y", "n", "err", "v", "T", "Foo", "_", "δ", "item2"];
const TYPE_NAMES: [&str; 6] = ["int", "string", "error", "T", "Node", "any"];
const LITERALS: [&str; 24] = [
    "0",
    "42",
    "0x1F",
    "0o17",
    "0b1010",
    "1_000_000",
    "017",
    "1.5",
    ".25",
    "1e9",
    "6.02e+23",
    "0x1p-2",
    "2i",
    "1.5i",
    "'a'",
    "'\\n'",
    "'\\x41'",
    "'\\u00e9'",
    "'\\''",
    "\"hi\"",
    "\"a\\tb\\\"c\"",
    "`raw`",
    "`two\nlines`",
    "\"\\U0001F600\"",
];
const BINARY: [&str; 19] =
    ["+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", "&^", "&&", "||", "==", "!=", "<", "<=", ">", ">="];
const ASSIGN: [&str; 12] = ["=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "&^="];

impl Gen {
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

    fn sep(&mut self) {
        self.out.push(Tok::Sep);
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

    fn list(&mut self, max: u64, mut f: impl FnMut(&mut Self)) {
        let count = self.rng.below(max + 1);
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            f(self);
        }
    }

    fn import(&mut self) {
        self.word("import");
        let spec = |g: &mut Self| {
            match g.rng.below(4) {
                0 => g.name(),
                1 => g.word("."),
                _ => {}
            }
            let path = *g.rng.pick(&["\"fmt\"", "\"net/http\"", "`os`"]);
            g.word(path);
        };
        if self.chance(1, 2) {
            self.word("(");
            for _ in 0..self.rng.below(3) {
                spec(self);
                self.sep();
            }
            self.word(")");
        } else {
            spec(self);
        }
        self.sep();
    }

    fn func(&mut self) {
        self.word("func");
        self.name();
        if self.chance(1, 3) {
            self.type_params();
        }
        self.signature();
        if self.chance(9, 10) {
            self.block();
        }
    }

    fn method(&mut self) {
        self.words(&["func", "("]);
        if self.chance(2, 3) {
            self.name();
        }
        if self.chance(1, 2) {
            self.word("*");
        }
        self.word("Node");
        if self.chance(1, 3) {
            self.word("[");
            self.word("T");
            if self.chance(1, 2) {
                self.words(&[",", "U"]);
            }
            self.word("]");
        }
        self.word(")");
        self.name();
        if self.chance(1, 6) {
            self.type_params();
        }
        self.signature();
        self.block();
    }

    fn type_params(&mut self) {
        self.word("[");
        let count = 1 + self.rng.below(3);
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            self.word(["K", "V", "T"][usize::try_from(i).unwrap()]);
            if self.chance(1, 3) {
                self.words(&[",", "U"]);
            }
            self.constraint();
        }
        if self.chance(1, 5) {
            self.word(",");
        }
        self.word("]");
    }

    fn constraint(&mut self) {
        match self.rng.below(5) {
            0 => self.word("any"),
            1 => self.word("comparable"),
            2 => {
                self.words(&["~", "int"]);
                for _ in 0..self.rng.below(3) {
                    self.word("|");
                    if self.chance(1, 2) {
                        self.word("~");
                    }
                    self.type_name();
                }
            }
            3 => self.interface(),
            _ => self.type_name(),
        }
    }

    fn signature(&mut self) {
        self.params(true);
        match self.rng.below(4) {
            0 => self.type_(),
            1 => self.params(false),
            _ => {}
        }
    }

    /// Parameters, either all named, in groups, or all types. Only the last one of an
    /// input parameter list may be variadic.
    fn params(&mut self, variadic: bool) {
        self.word("(");
        let named = self.chance(1, 2);
        let count = self.rng.below(4);
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            let mut grouped = false;
            if named {
                self.name();
                while self.chance(1, 4) {
                    self.word(",");
                    self.name();
                    grouped = true;
                }
            }
            if variadic && i + 1 == count && !grouped && self.chance(1, 5) {
                self.word("...");
            }
            self.type_();
        }
        if count > 0 && self.chance(1, 6) {
            self.word(",");
        }
        self.word(")");
    }

    fn type_name(&mut self) {
        if self.chance(1, 5) {
            self.words(&["pkg", "."]);
        }
        let name = *self.rng.pick(&TYPE_NAMES);
        self.word(name);
        if self.chance(1, 6) {
            self.word("[");
            let count = 1 + self.rng.below(2);
            for i in 0..count {
                if i > 0 {
                    self.word(",");
                }
                self.nested(Self::type_);
            }
            self.word("]");
        }
    }

    fn type_(&mut self) {
        if !self.deeper() {
            return self.type_name();
        }
        self.nested(|g| match g.rng.below(11) {
            0 => {
                g.word("*");
                g.type_();
            }
            1 => {
                g.words(&["[", "]"]);
                g.type_();
            }
            2 => {
                // In `type A [N...` a name followed by more than `]` would start type
                // parameters, so longer lengths are parenthesized.
                g.word("[");
                match g.rng.below(3) {
                    0 => g.word("4"),
                    1 => g.name(),
                    _ => {
                        g.word("(");
                        g.expr(false);
                        g.word(")");
                    }
                }
                g.word("]");
                g.type_();
            }
            3 => {
                g.words(&["map", "["]);
                g.type_name();
                g.word("]");
                g.type_();
            }
            4 => {
                let chan: &[&str] = g.rng.pick(&[&["chan"][..], &["chan", "<-"], &["<-", "chan"]]);
                g.words(chan);
                g.type_name();
            }
            5 => {
                g.word("func");
                g.signature();
            }
            6 => g.struct_(),
            7 => g.interface(),
            8 => {
                g.word("(");
                g.type_();
                g.word(")");
            }
            _ => g.type_name(),
        });
    }

    fn struct_(&mut self) {
        self.words(&["struct", "{"]);
        for _ in 0..self.rng.below(4) {
            match self.rng.below(4) {
                0 => {
                    if self.chance(1, 2) {
                        self.word("*");
                    }
                    self.type_name();
                }
                1 => {
                    self.name();
                    self.words(&[",", "y"]);
                    self.type_();
                }
                2 => {
                    self.name();
                    self.words(&["[", "4", "]"]);
                    self.type_();
                }
                _ => {
                    self.name();
                    self.type_();
                }
            }
            if self.chance(1, 4) {
                self.word("`json:\"f\"`");
            }
            self.sep();
        }
        self.word("}");
    }

    fn interface(&mut self) {
        self.words(&["interface", "{"]);
        for _ in 0..self.rng.below(4) {
            match self.rng.below(3) {
                0 => {
                    self.name();
                    self.signature();
                }
                1 => self.constraint(),
                _ => self.type_name(),
            }
            self.sep();
        }
        self.word("}");
    }

    fn type_decl(&mut self) {
        self.word("type");
        let spec = |g: &mut Self| {
            g.word("Node");
            if g.chance(1, 3) {
                g.type_params();
            }
            if g.chance(1, 5) {
                g.word("=");
            }
            match g.rng.below(4) {
                0 => g.struct_(),
                1 => g.interface(),
                2 => {
                    g.words(&["[", "N", "]"]);
                    g.type_();
                }
                _ => g.type_(),
            }
        };
        self.group(spec);
    }

    fn value_decl(&mut self, keyword: &str) {
        self.word(keyword);
        let constant = keyword == "const";
        self.group(|g| {
            g.name();
            if g.chance(1, 3) {
                g.words(&[",", "y"]);
            }
            let typed = g.chance(1, 2);
            if typed {
                g.type_();
            }
            if !typed || constant || g.chance(1, 2) {
                g.word("=");
                g.expr_list(false);
            }
        });
    }

    fn group(&mut self, mut spec: impl FnMut(&mut Self)) {
        if self.chance(1, 3) {
            self.word("(");
            for _ in 0..self.rng.below(3) {
                spec(self);
                self.sep();
            }
            self.word(")");
        } else {
            spec(self);
        }
    }

    fn block(&mut self) {
        self.word("{");
        self.nested(|g| {
            for _ in 0..g.rng.below(if g.depth < 3 { 5 } else { 2 }) {
                g.stmt();
                g.sep();
            }
        });
        self.word("}");
    }

    fn expr_list(&mut self, header: bool) {
        self.expr(header);
        while self.chance(1, 4) {
            self.word(",");
            self.expr(header);
        }
    }

    fn stmt(&mut self) {
        if !self.deeper() {
            return self.simple_stmt(false);
        }
        match self.rng.below(16) {
            0 => self.if_stmt(),
            1 => self.for_stmt(),
            2 => self.switch_stmt(),
            3 => self.type_switch(),
            4 => self.select_stmt(),
            5 => self.block(),
            6 => {
                let keyword = *self.rng.pick(&["go", "defer"]);
                self.word(keyword);
                self.primary(false);
                self.call();
            }
            7 => {
                self.word("return");
                if self.chance(1, 2) {
                    self.expr_list(false);
                }
            }
            8 => {
                let keyword = *self.rng.pick(&["break", "continue", "goto", "fallthrough"]);
                self.word(keyword);
                if keyword == "goto" || keyword != "fallthrough" && self.chance(1, 2) {
                    self.word("L");
                }
            }
            9 => {
                self.words(&["L", ":"]);
                self.stmt();
            }
            10 => {
                let keyword = if self.chance(1, 2) { "var" } else { "const" };
                self.value_decl(keyword);
            }
            11 => self.type_decl(),
            _ => self.simple_stmt(false),
        }
    }

    fn simple_stmt(&mut self, header: bool) {
        match self.rng.below(6) {
            0 => {
                self.expr_list(header);
                self.word(":=");
                self.expr_list(header);
            }
            1 => {
                self.expr_list(header);
                let op = *self.rng.pick(&ASSIGN);
                self.word(op);
                self.expr_list(header);
            }
            2 => {
                self.primary(header);
                let op = *self.rng.pick(&["++", "--"]);
                self.word(op);
            }
            3 => {
                self.primary(header);
                self.word("<-");
                self.expr(header);
            }
            _ => {
                self.primary(header);
                self.call();
            }
        }
    }

    fn if_stmt(&mut self) {
        self.word("if");
        if self.chance(1, 3) {
            self.simple_stmt(true);
            self.word(";");
        }
        self.expr(true);
        self.block();
        if self.chance(1, 2) {
            self.word("else");
            if self.chance(1, 2) {
                self.nested(Self::if_stmt);
            } else {
                self.block();
            }
        }
    }

    fn for_stmt(&mut self) {
        self.word("for");
        match self.rng.below(5) {
            0 => {}
            1 => self.expr(true),
            2 => {
                if self.chance(1, 2) {
                    self.simple_stmt(true);
                }
                self.word(";");
                if self.chance(1, 2) {
                    self.expr(true);
                }
                self.word(";");
                if self.chance(1, 2) {
                    self.simple_stmt(true);
                }
            }
            3 => {
                self.words(&["k", ",", "v"]);
                let op = *self.rng.pick(&[":=", "="]);
                self.words(&[op, "range"]);
                self.expr(true);
            }
            _ => {
                self.word("range");
                self.expr(true);
            }
        }
        self.block();
    }

    fn switch_stmt(&mut self) {
        self.word("switch");
        if self.chance(1, 3) {
            self.simple_stmt(true);
            self.word(";");
        }
        if self.chance(2, 3) {
            self.expr(true);
        }
        self.clauses(|g| g.expr_list(false));
    }

    fn type_switch(&mut self) {
        self.word("switch");
        if self.chance(1, 2) {
            self.words(&["v", ":="]);
        }
        self.primary(true);
        self.words(&[".", "(", "type", ")"]);
        self.clauses(|g| {
            g.type_();
            if g.chance(1, 3) {
                g.words(&[",", "nil"]);
            }
        });
    }

    fn select_stmt(&mut self) {
        self.word("select");
        self.clauses(|g| match g.rng.below(3) {
            0 => g.words(&["v", ":=", "<-", "ch"]),
            1 => g.words(&["ch", "<-", "1"]),
            _ => g.words(&["<-", "ch"]),
        });
    }

    fn clauses(&mut self, mut case: impl FnMut(&mut Self)) {
        self.word("{");
        let count = self.rng.below(4);
        let default = if count > 0 && self.chance(1, 2) { self.rng.below(count) } else { count };
        for i in 0..count {
            if i == default {
                self.word("default");
            } else {
                self.word("case");
                case(self);
            }
            self.word(":");
            self.nested(|g| {
                for _ in 0..g.rng.below(3) {
                    g.stmt();
                    g.sep();
                }
            });
        }
        self.word("}");
    }

    /// An expression. In a statement header, `{` after a type name would open the block,
    /// so composite literals there are parenthesized.
    fn expr(&mut self, header: bool) {
        if self.deeper() {
            self.nested(|g| {
                if g.chance(1, 3) {
                    let op = *g.rng.pick(&["-", "+", "!", "^", "*", "&", "<-"]);
                    g.word(op);
                    g.primary(header);
                } else {
                    g.expr(header);
                    let op = *g.rng.pick(&BINARY);
                    g.word(op);
                    g.expr(header);
                }
            });
        } else {
            self.primary(header);
        }
    }

    fn primary(&mut self, header: bool) {
        self.operand(header);
        while self.deeper() {
            self.nested(|g| match g.rng.below(6) {
                0 => {
                    g.word(".");
                    g.name();
                }
                1 => {
                    g.word("[");
                    g.expr(false);
                    g.word("]");
                }
                2 => {
                    g.word("[");
                    let three = g.chance(1, 3);
                    if three || g.chance(1, 2) {
                        g.expr(false);
                    }
                    g.word(":");
                    if three || g.chance(1, 2) {
                        g.expr(false);
                    }
                    if three {
                        g.word(":");
                        g.expr(false);
                    }
                    g.word("]");
                }
                3 => {
                    g.words(&[".", "("]);
                    g.type_();
                    g.word(")");
                }
                4 => {
                    g.word("[");
                    g.type_();
                    g.words(&[",", "int", "]"]);
                }
                _ => g.call(),
            });
        }
    }

    fn call(&mut self) {
        self.word("(");
        self.list(3, |g| g.expr(false));
        if self.chance(1, 8) {
            if self.out.last() != Some(&Tok::Text("(".to_owned())) {
                self.word(",");
            }
            self.words(&["x", "..."]);
        }
        self.word(")");
    }

    fn operand(&mut self, header: bool) {
        if !self.deeper() {
            if self.chance(1, 2) {
                let literal = *self.rng.pick(&LITERALS);
                self.word(literal);
            } else {
                self.name();
            }
            return;
        }
        self.nested(|g| match g.rng.below(8) {
            0 => {
                g.word("(");
                g.expr(false);
                g.word(")");
            }
            1 => {
                g.word("func");
                g.signature();
                g.block();
            }
            2 => {
                if header {
                    g.word("(");
                }
                g.composite();
                if header {
                    g.word(")");
                }
            }
            3 => {
                g.words(&["[", "]", "byte", "("]);
                g.expr(false);
                g.word(")");
            }
            4 => {
                g.words(&["(", "*", "Node", ")", "("]);
                g.expr(false);
                g.word(")");
            }
            5 => {
                g.words(&["make", "(", "chan", "int", ")"]);
            }
            _ => g.name(),
        });
    }

    fn composite(&mut self) {
        match self.rng.below(5) {
            0 => self.words(&["[", "]", "int"]),
            1 => self.words(&["[", "...", "]", "string"]),
            2 => self.words(&["map", "[", "string", "]", "Node"]),
            3 => self.words(&["struct", "{", "a", "int", "}"]),
            _ => self.type_name(),
        }
        self.literal_value();
    }

    fn literal_value(&mut self) {
        self.word("{");
        let count = self.rng.below(4);
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            if self.chance(1, 3) {
                self.element();
                self.word(":");
            }
            self.element();
        }
        if count > 0 && self.chance(1, 3) {
            self.word(",");
        }
        self.word("}");
    }

    fn element(&mut self) {
        if self.deeper() && self.chance(1, 2) {
            self.nested(Self::literal_value);
        } else {
            self.expr(false);
        }
    }
}
