//! Random programs that are syntactically valid, and random layouts for them.
//!
//! A program is a list of top-level items, each a list of tokens. Statement ends are
//! decided with the program, as a written `;` or as a line break where automatic semicolon
//! insertion applies, since the two give different tokens. Layout is chosen separately when
//! rendering: spaces, tabs and comments between tokens, and line breaks only after tokens
//! where a line break cannot end a statement. Every layout of a program must give the same
//! tree.
//!
//! The programs are TypeScript, with JSX for the TSX dialect; for JavaScript they use no
//! types.

use tx0_testkit::Rng;
use tx0_ts::Dialect;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tok {
    Text(String),
    /// Ends a statement by a line break, where automatic semicolon insertion applies.
    Break,
}

#[derive(Clone, Debug)]
pub(crate) struct Program {
    pub(crate) dialect: Dialect,
    pub(crate) items: Vec<Vec<Tok>>,
}

impl Program {
    pub(crate) fn random(seed: u64, dialect: Dialect) -> Self {
        let mut g = Gen {
            rng: Rng::new(seed),
            out: Vec::new(),
            depth: 0,
            dialect,
            in_async: false,
            in_generator: false,
            in_type: false,
        };
        let mut items = Vec::new();
        for _ in 0..g.rng.below(3) {
            g.import();
            items.push(g.take());
        }
        for _ in 0..=g.rng.below(8) {
            g.item();
            items.push(g.take());
        }
        Self { dialect, items }
    }

    /// Renders with a layout chosen by `seed`.
    pub(crate) fn render(&self, seed: u64) -> String {
        let mut rng = Rng::new(seed);
        let mut out = String::new();
        for (index, item) in self.items.iter().enumerate() {
            if index > 0 {
                out.push_str(rng.pick(&["\n", "\n\n", "\n// a comment\n", "\n/* a\n   block */\n"]));
            }
            let mut prev: Option<&str> = None;
            for tok in item {
                match tok {
                    Tok::Text(text) => {
                        if let Some(prev) = prev {
                            gap(&mut rng, &mut out, prev);
                        }
                        out.push_str(text);
                        prev = Some(text);
                    }
                    Tok::Break => {
                        out.push_str(rng.pick(&["\n", " // end\n", "\n\n"]));
                        indent(&mut rng, &mut out);
                        prev = None;
                    }
                }
            }
        }
        out.push('\n');
        out
    }
}

/// Space between two tokens of one item. A line break is allowed only after tokens that
/// cannot end a statement, and is always followed by indentation.
fn gap(rng: &mut Rng, out: &mut String, prev: &str) {
    let continues = matches!(prev, "(" | "[" | "{" | "," | "=" | "=>" | "&&" | "||" | "?" | ":" | "+" | "*");
    if continues && rng.chance(1, 6) {
        out.push_str(rng.pick(&["\n", " // note\n", "\n\n"]));
        indent(rng, out);
    } else {
        out.push_str(rng.pick(&[" ", " ", " ", "  ", "\t", " /* c */ "]));
    }
}

fn indent(rng: &mut Rng, out: &mut String) {
    for _ in 0..=rng.below(3) {
        out.push_str("  ");
    }
}

struct Gen {
    rng: Rng,
    out: Vec<Tok>,
    depth: u32,
    dialect: Dialect,
    in_async: bool,
    in_generator: bool,
    /// Inside a type, where parameters get no default values: those are invalid there,
    /// and while speculating the parser skips them as tokens rather than parsing them.
    in_type: bool,
}

const NAMES: [&str; 14] =
    ["a", "b", "x", "y", "n", "value", "item2", "_tmp", "$el", "δ", "get", "of", "from", "type"];
const TYPE_NAMES: [&str; 10] =
    ["string", "number", "boolean", "unknown", "never", "T", "Node", "Array<T>", "Map<K, V>", "void"];
const LITERALS: [&str; 26] = [
    "0",
    "42",
    "1_000_000",
    "0x1F",
    "0o17",
    "0b1010",
    "1.5",
    ".25",
    "1e9",
    "6.02e+23",
    "10n",
    "0xFFn",
    "'s'",
    "\"d\"",
    "'it\\'s'",
    "\"\\u{1F600}\\x41\\n\"",
    "'\\u00e9\\0'",
    "true",
    "false",
    "null",
    "this",
    "`plain`",
    "/ab+c/gi",
    "/[/]\\//u",
    "/(?<y>\\d{4})/v",
    "'line\\\n continued'",
];
const BINARY: [&str; 25] = [
    "+",
    "-",
    "*",
    "/",
    "%",
    "**",
    "<<",
    ">>",
    ">>>",
    "&",
    "|",
    "^",
    "&&",
    "||",
    "??",
    "==",
    "!=",
    "===",
    "!==",
    "<",
    "<=",
    ">",
    ">=",
    "instanceof",
    "in",
];
const ASSIGN: [&str; 16] =
    ["=", "+=", "-=", "*=", "/=", "%=", "**=", "<<=", ">>=", ">>>=", "&=", "|=", "^=", "&&=", "||=", "??="];

impl Gen {
    fn take(&mut self) -> Vec<Tok> {
        std::mem::take(&mut self.out)
    }

    fn word(&mut self, text: &str) {
        self.out.push(Tok::Text(text.to_owned()));
    }

    fn pick_word(&mut self, choices: &[&str]) {
        let text = *self.rng.pick(choices);
        self.word(text);
    }

    fn words(&mut self, texts: &[&str]) {
        for text in texts {
            self.word(text);
        }
    }

    fn chance(&mut self, num: u64, den: u64) -> bool {
        self.rng.chance(num, den)
    }

    fn typed(&self) -> bool {
        self.dialect.typescript
    }

    /// Ends a statement with `;`, or with a line break when `next_safe` says that the
    /// next statement cannot continue this one.
    fn end(&mut self) {
        if self.chance(1, 2) {
            self.word(";");
        } else {
            self.out.push(Tok::Break);
        }
    }

    fn name(&mut self) {
        let name = *self.rng.pick(&NAMES);
        self.word(name);
    }

    /// A name that is safe in every position, also at the start of a statement.
    fn plain_name(&mut self) {
        let name = *self.rng.pick(&NAMES[..10]);
        self.word(name);
    }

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
        match self.rng.below(6) {
            0 => {}
            1 => {
                self.plain_name();
                self.word("from");
            }
            2 => {
                self.words(&["*", "as"]);
                self.plain_name();
                self.word("from");
            }
            3 if self.typed() => {
                self.words(&["type", "{"]);
                self.plain_name();
                self.words(&["}", "from"]);
            }
            _ => {
                if self.chance(1, 3) {
                    self.plain_name();
                    self.word(",");
                }
                self.word("{");
                self.list(3, |g| {
                    if g.typed() && g.chance(1, 4) {
                        g.word("type");
                    }
                    g.plain_name();
                    if g.chance(1, 3) {
                        g.word("as");
                        g.plain_name();
                    }
                });
                self.words(&["}", "from"]);
            }
        }
        let path = *self.rng.pick(&["'./a'", "\"mod\"", "'../b.js'"]);
        self.word(path);
        if self.chance(1, 6) {
            self.words(&["with", "{", "type", ":", "'json'", "}"]);
        }
        self.word(";");
    }

    fn item(&mut self) {
        let export = self.chance(1, 4);
        match self.rng.below(if self.typed() { 14 } else { 9 }) {
            0..=2 => {
                if export {
                    self.word("export");
                }
                self.function();
            }
            3 | 4 => {
                if export {
                    self.word("export");
                }
                self.class();
            }
            5 => {
                if export {
                    self.word("export");
                }
                self.var_decl();
                self.end();
            }
            6 => {
                self.statement();
            }
            7 => {
                self.words(&["export", "{"]);
                self.list(3, |g| {
                    g.plain_name();
                    if g.chance(1, 3) {
                        g.words(&["as", "default"]);
                    }
                });
                self.word("}");
                if self.chance(1, 2) {
                    self.words(&["from", "'./m'"]);
                }
                self.word(";");
            }
            8 => {
                // Not an assignment expression: `export default class {}` would be a
                // declaration, and the `;` after it a statement of its own.
                self.words(&["export", "default"]);
                self.unary();
                self.word(";");
            }
            9 => self.interface(export),
            10 => self.type_alias(export),
            11 => self.enum_decl(export),
            12 => self.namespace(export),
            _ => {
                self.words(&["declare", "function"]);
                self.plain_name();
                self.signature();
                self.word(";");
            }
        }
    }

    fn function(&mut self) {
        let is_async = self.chance(1, 4);
        let generator = self.chance(1, 5);
        if is_async {
            self.word("async");
        }
        self.word("function");
        if generator {
            self.word("*");
        }
        self.plain_name();
        self.with_function(is_async, generator, |g| {
            g.signature();
            g.block();
        });
    }

    fn with_function(&mut self, is_async: bool, generator: bool, f: impl FnOnce(&mut Self)) {
        let saved = (self.in_async, self.in_generator);
        self.in_async = is_async;
        self.in_generator = generator;
        f(self);
        (self.in_async, self.in_generator) = saved;
    }

    /// Type parameters, parameters and return type.
    fn signature(&mut self) {
        if self.typed() && self.chance(1, 3) {
            self.type_params();
        }
        self.params();
        if self.typed() && self.chance(1, 2) {
            self.word(":");
            self.type_();
        }
    }

    fn params(&mut self) {
        self.word("(");
        let count = self.rng.below(4);
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            let rest = i + 1 == count && self.chance(1, 5);
            if rest {
                self.word("...");
            }
            self.binding();
            if self.typed() && self.chance(1, 2) {
                if !rest && self.chance(1, 4) {
                    self.word("?");
                }
                self.word(":");
                self.type_();
            } else if !rest && !self.in_type && self.chance(1, 4) {
                self.word("=");
                self.assign_expr();
            }
        }
        self.word(")");
    }

    fn binding(&mut self) {
        if !self.deeper() {
            self.plain_name();
            return;
        }
        self.nested(|g| {
            if g.chance(1, 2) {
                g.word("{");
                g.list(3, |g| {
                    if g.chance(1, 3) {
                        g.name();
                        g.word(":");
                        g.binding();
                    } else {
                        g.plain_name();
                    }
                    if !g.in_type && g.chance(1, 4) {
                        g.word("=");
                        g.assign_expr();
                    }
                });
                g.word("}");
            } else {
                g.word("[");
                g.list(3, |g| {
                    if g.chance(1, 5) {
                        return;
                    }
                    g.binding();
                });
                g.word("]");
            }
        });
    }

    fn type_params(&mut self) {
        self.word("<");
        let count = 1 + self.rng.below(3);
        for i in 0..count {
            if i > 0 {
                self.word(",");
            }
            match self.rng.below(5) {
                0 => self.word("const"),
                1 => self.word("in"),
                2 => self.words(&["in", "out"]),
                _ => {}
            }
            self.word(["T", "K", "V"][usize::try_from(i).unwrap()]);
            if self.chance(1, 3) {
                self.word("extends");
                self.type_();
            }
            if self.chance(1, 4) {
                self.word("=");
                self.type_();
            }
        }
        self.word(">");
    }

    fn class(&mut self) {
        if self.chance(1, 4) {
            self.decorator();
        }
        if self.typed() && self.chance(1, 5) {
            self.word("abstract");
        }
        self.word("class");
        self.plain_name();
        if self.typed() && self.chance(1, 3) {
            self.type_params();
        }
        if self.chance(1, 3) {
            self.word("extends");
            self.plain_name();
            if self.typed() && self.chance(1, 2) {
                self.words(&["<", "T", ">"]);
            }
        }
        if self.typed() && self.chance(1, 4) {
            self.words(&["implements", "Node", ",", "Iterable", "<", "T", ">"]);
        }
        self.word("{");
        // Members are not in the async function or generator around the class.
        self.with_function(false, false, |g| {
            for _ in 0..g.rng.below(5) {
                g.member();
            }
        });
        self.word("}");
    }

    fn decorator(&mut self) {
        self.word("@");
        self.plain_name();
        if self.chance(1, 2) {
            self.words(&[".", "dec"]);
        }
        if self.chance(1, 2) {
            self.word("(");
            self.list(2, Self::assign_expr);
            self.word(")");
        }
    }

    fn member(&mut self) {
        if self.chance(1, 10) {
            self.word("static");
            self.block();
            return;
        }
        if self.chance(1, 6) {
            self.decorator();
        }
        let typed = self.typed();
        if typed && self.chance(1, 4) {
            let modifier = *self.rng.pick(&["public", "private", "protected", "readonly", "override"]);
            self.word(modifier);
        }
        let is_static = self.chance(1, 5);
        if is_static {
            self.word("static");
        }
        match self.rng.below(7) {
            0 => {
                self.member_name();
                if typed && self.chance(1, 2) {
                    let mark = *self.rng.pick(&["?", "!", ""]);
                    if !mark.is_empty() {
                        self.word(mark);
                    }
                    self.word(":");
                    self.type_();
                }
                if self.chance(1, 2) {
                    self.word("=");
                    self.assign_expr();
                }
                self.word(";");
            }
            1 if !is_static => {
                self.word("constructor");
                self.word("(");
                if typed && self.chance(1, 2) {
                    self.words(&["private", "readonly"]);
                    self.plain_name();
                    self.words(&[":", "number"]);
                }
                self.word(")");
                self.block();
            }
            2 => {
                let kind = *self.rng.pick(&["get", "set"]);
                self.word(kind);
                self.member_name();
                self.word("(");
                if kind == "set" {
                    self.plain_name();
                }
                self.word(")");
                self.block();
            }
            3 => {
                self.word("#secret");
                self.word("=");
                self.assign_expr();
                self.word(";");
            }
            _ => {
                let is_async = self.chance(1, 4);
                let generator = self.chance(1, 4);
                if is_async {
                    self.word("async");
                }
                if generator {
                    self.word("*");
                }
                self.member_name();
                self.with_function(is_async, generator, |g| {
                    g.signature();
                    g.block();
                });
            }
        }
    }

    /// The name of a class member. A computed name holds a simple expression: `[async x`
    /// would start an index signature.
    fn member_name(&mut self) {
        match self.rng.below(6) {
            0 => self.word("'quoted'"),
            1 => self.word("42"),
            2 => {
                self.word("[");
                self.primary();
                self.word("]");
            }
            3 => self.word("#priv"),
            _ => self.name(),
        }
    }

    fn interface(&mut self, export: bool) {
        if export {
            self.word("export");
        }
        self.word("interface");
        self.plain_name();
        if self.chance(1, 3) {
            self.type_params();
        }
        if self.chance(1, 3) {
            self.words(&["extends", "Node", ",", "Base", "<", "T", ">"]);
        }
        self.object_type();
    }

    fn object_type(&mut self) {
        self.word("{");
        for _ in 0..self.rng.below(4) {
            match self.rng.below(6) {
                0 => self.member_signature(),
                1 => {
                    self.word("new");
                    self.member_signature();
                }
                2 => {
                    self.words(&["[", "key", ":", "string", "]", ":"]);
                    self.type_();
                }
                3 => {
                    self.name();
                    self.word("?");
                    self.member_signature();
                }
                _ => {
                    if self.chance(1, 4) {
                        self.word("readonly");
                    }
                    self.name();
                    if self.chance(1, 3) {
                        self.word("?");
                    }
                    self.word(":");
                    self.type_();
                }
            }
            let separator = *self.rng.pick(&[";", ","]);
            self.word(separator);
        }
        self.word("}");
    }

    /// The signature of a member of an object type. In TSX, an object type can be read in
    /// speculation, as type arguments of a call, where the lexer's reading of `<T>(` as a
    /// JSX element cannot be corrected; such signatures are left out there.
    fn member_signature(&mut self) {
        if self.dialect.jsx {
            self.params();
            self.word(":");
            self.type_();
        } else {
            self.signature();
        }
    }

    fn type_alias(&mut self, export: bool) {
        if export {
            self.word("export");
        }
        self.word("type");
        self.plain_name();
        if self.chance(1, 3) {
            self.type_params();
        }
        self.word("=");
        self.type_();
        self.word(";");
    }

    fn enum_decl(&mut self, export: bool) {
        if export {
            self.word("export");
        }
        if self.chance(1, 3) {
            self.word("const");
        }
        self.word("enum");
        self.plain_name();
        self.word("{");
        self.list(3, |g| {
            g.name();
            if g.chance(1, 2) {
                g.word("=");
                let value = *g.rng.pick(&["1", "'a'", "1 << 2"]);
                g.word(value);
            }
        });
        self.word("}");
    }

    fn namespace(&mut self, export: bool) {
        if export {
            self.word("export");
        }
        if self.chance(1, 3) {
            self.word("declare");
        }
        self.word("namespace");
        self.plain_name();
        if self.chance(1, 3) {
            self.words(&[".", "inner"]);
        }
        self.word("{");
        for _ in 0..self.rng.below(3) {
            self.word("export");
            self.var_decl();
            self.word(";");
        }
        self.word("}");
    }

    fn type_(&mut self) {
        if !self.deeper() {
            let name = *self.rng.pick(&TYPE_NAMES);
            for part in name.split(' ') {
                for piece in split_type(part) {
                    self.word(piece);
                }
            }
            return;
        }
        let saved = self.in_type;
        self.in_type = true;
        self.nested(Self::compound_type);
        self.in_type = saved;
    }

    fn compound_type(&mut self) {
        let g = self;
        match g.rng.below(16) {
            // Function and conditional types need parentheses in unions and intersections.
            0 | 1 => {
                let op = if g.chance(1, 2) { "|" } else { "&" };
                if g.chance(1, 4) {
                    g.word(op);
                }
                g.words(&["(", "string", ")"]);
                g.word(op);
                g.word("(");
                g.type_();
                g.word(")");
            }
            2 => {
                g.word("(");
                g.type_();
                g.words(&[")", "[", "]"]);
            }
            3 => {
                g.word("[");
                g.list(3, |g| match g.rng.below(4) {
                    0 => {
                        g.name();
                        g.words(&["?", ":"]);
                        g.type_();
                    }
                    1 => {
                        g.word("...");
                        g.type_();
                    }
                    _ => g.type_(),
                });
                g.word("]");
            }
            4 => {
                g.params_type();
                g.word("=>");
                g.type_();
            }
            5 => {
                g.word("new");
                g.params_type();
                g.word("=>");
                g.type_();
            }
            6 => {
                g.word("T");
                g.word("extends");
                let checked = *g.rng.pick(&TYPE_NAMES[..6]);
                g.word(checked);
                g.word("?");
                g.type_();
                g.word(":");
                g.type_();
            }
            7 => {
                g.words(&[
                    "{", "readonly", "[", "P", "in", "keyof", "T", "]", "?", ":", "T", "[", "P", "]", "}",
                ]);
            }
            8 => g.words(&["`prefix-${", "string", "}-${", "number", "}`"]),
            9 => g.words(&["keyof", "typeof", "x"]),
            10 => g.words(&["T", "[", "'key'", "]"]),
            11 => g.object_type(),
            12 => g.words(&["unique", "symbol"]),
            13 => g.words(&["import", "(", "'./m'", ")", ".", "Thing"]),
            14 => {
                g.words(&[
                    "T", "extends", "[", "infer", "U", "extends", "string", "]", "?", "U", ":", "never",
                ]);
            }
            _ => {
                g.word("Promise");
                g.word("<");
                g.type_();
                g.word(">");
            }
        }
    }

    fn params_type(&mut self) {
        self.word("(");
        self.list(2, |g| {
            g.plain_name();
            g.word(":");
            g.type_();
        });
        self.word(")");
    }

    fn var_decl(&mut self) {
        let keyword = *self.rng.pick(&["let", "const", "var"]);
        self.word(keyword);
        self.list_at_least_one(|g| {
            g.binding();
            if g.typed() && g.chance(1, 3) {
                g.word(":");
                g.type_();
            }
            g.word("=");
            g.assign_expr();
        });
    }

    fn list_at_least_one(&mut self, mut f: impl FnMut(&mut Self)) {
        f(self);
        while self.chance(1, 4) {
            self.word(",");
            f(self);
        }
    }

    fn block(&mut self) {
        self.word("{");
        if self.deeper() {
            self.nested(|g| {
                for _ in 0..=g.rng.below(3) {
                    g.statement();
                }
            });
        } else if self.chance(1, 2) {
            self.word("return");
            self.assign_expr();
            self.end();
        }
        self.word("}");
    }

    fn statement(&mut self) {
        match self.rng.below(18) {
            0 => {
                self.var_decl();
                self.end();
            }
            1 => {
                self.word("if");
                self.condition();
                self.block();
                if self.chance(1, 2) {
                    self.word("else");
                    if self.chance(1, 3) {
                        self.word("if");
                        self.condition();
                    }
                    self.block();
                }
            }
            2..=5 => self.loop_statement(),
            6 => self.switch(),
            7 => self.try_statement(),
            8 => {
                self.words(&["outer", ":", "for", "(", "const", "q", "of", "xs", ")", "{"]);
                self.pick_word(&["break", "continue"]);
                self.word("outer");
                self.end();
                self.word("}");
            }
            9 => {
                self.word("throw");
                self.words(&["new", "Error", "("]);
                self.assign_expr();
                self.word(")");
                self.end();
            }
            10 => self.function(),
            11 => self.class(),
            // A block with a label: after a line break that ends a statement, a bare `{`
            // would make `(a)` on the line before an arrow function with its `=>` missing.
            12 => {
                self.words(&["block", ":"]);
                self.block();
            }
            13 if self.in_generator => {
                self.word("yield");
                if self.chance(1, 3) {
                    self.word("*");
                }
                self.assign_expr();
                self.end();
            }
            _ => self.expr_statement(),
        }
    }

    fn loop_statement(&mut self) {
        match self.rng.below(4) {
            0 => {
                self.words(&["for", "("]);
                self.words(&["let", "i", "=", "0", ";", "i", "<", "n", ";", "i", "++"]);
                self.word(")");
            }
            1 => {
                self.word("for");
                let is_await = self.in_async && self.chance(1, 2);
                if is_await {
                    self.word("await");
                }
                self.words(&["(", "const"]);
                self.plain_name();
                if is_await {
                    self.word("of");
                } else {
                    self.pick_word(&["in", "of", "of", "of"]);
                }
                self.assign_expr();
                self.word(")");
            }
            2 => {
                self.word("while");
                self.condition();
            }
            _ => {
                self.word("do");
                self.block();
                self.word("while");
                self.condition();
                self.word(";");
                return;
            }
        }
        self.block();
    }

    fn switch(&mut self) {
        self.word("switch");
        self.condition();
        self.word("{");
        for _ in 0..self.rng.below(3) {
            self.word("case");
            self.assign_expr();
            self.word(":");
            self.expr_statement();
            if self.chance(1, 2) {
                self.word("break");
                self.end();
            }
        }
        if self.chance(1, 2) {
            self.words(&["default", ":"]);
        }
        self.word("}");
    }

    fn try_statement(&mut self) {
        self.word("try");
        self.block();
        match self.rng.below(3) {
            0 => {
                self.word("catch");
                self.block();
            }
            1 => {
                self.words(&["catch", "(", "e", ")"]);
                self.block();
                self.word("finally");
                self.block();
            }
            _ => {
                self.word("finally");
                self.block();
            }
        }
    }

    fn condition(&mut self) {
        self.word("(");
        self.expr();
        self.word(")");
    }

    /// An expression statement. It never starts with `{`, `function`, `class` or a token
    /// that could continue the previous line, so either kind of statement end works.
    fn expr_statement(&mut self) {
        match self.rng.below(4) {
            0 => {
                self.plain_name();
                if self.chance(1, 2) {
                    self.words(&[".", "prop"]);
                }
                let op = *self.rng.pick(&ASSIGN);
                self.word(op);
                self.assign_expr();
            }
            1 => {
                self.plain_name();
                self.word("(");
                self.list(3, Self::assign_expr);
                self.word(")");
            }
            2 => {
                self.plain_name();
                self.pick_word(&["++", "--"]);
            }
            _ => {
                self.plain_name();
                self.word("?.");
                self.word("method");
                self.word("(");
                self.word(")");
            }
        }
        self.end();
    }

    fn expr(&mut self) {
        self.assign_expr();
        if self.chance(1, 8) {
            self.word(",");
            self.assign_expr();
        }
    }

    fn assign_expr(&mut self) {
        if !self.deeper() {
            self.primary();
            return;
        }
        self.nested(|g| match g.rng.below(22) {
            0..=3 => {
                let op = *g.rng.pick(&BINARY);
                // A unary expression cannot be the left operand of `**`.
                if op == "**" {
                    g.primary();
                } else {
                    g.unary();
                }
                g.word(op);
                g.unary();
            }
            4 => {
                g.unary();
                g.word("?");
                g.assign_expr();
                g.word(":");
                g.assign_expr();
            }
            5 => g.arrow(),
            6 => g.array(),
            7 => g.object(),
            8..=10 => g.call(),
            11 => {
                g.word("`a${");
                g.expr();
                g.word("}b${");
                g.assign_expr();
                g.word("}c`");
            }
            12 => {
                g.plain_name();
                g.word("`tag ${");
                g.assign_expr();
                g.word("}`");
            }
            13 if g.typed() => {
                g.unary();
                g.pick_word(&["as", "satisfies"]);
                g.type_();
            }
            14 if g.typed() => {
                g.plain_name();
                g.words(&["!", ".", "x"]);
            }
            15 => {
                g.plain_name();
                g.words(&["?.", "[", "0", "]", "?.", "(", ")"]);
            }
            16 if g.in_async => {
                g.word("await");
                g.unary();
            }
            17 => g.function_expr(),
            18 if g.dialect.jsx => g.jsx(),
            19 if g.typed() && !g.dialect.jsx => {
                g.words(&["<", "T", ">"]);
                g.unary();
            }
            20 => {
                g.words(&["class", "{", "}"]);
            }
            _ => {
                g.primary();
                g.pick_word(&["&&", "||", "+", "**"]);
                g.word("(");
                g.assign_expr();
                g.word(")");
            }
        });
    }

    fn array(&mut self) {
        self.word("[");
        self.list(3, |g| {
            if g.chance(1, 4) {
                g.word("...");
            }
            g.assign_expr();
        });
        self.word("]");
    }

    /// A call, a call with type arguments or a `new` expression.
    fn call(&mut self) {
        match self.rng.below(3) {
            0 if self.typed() => {
                self.plain_name();
                self.word("<");
                self.type_();
                self.word(">");
            }
            1 => {
                self.words(&["new", "Map"]);
                if self.typed() && self.chance(1, 2) {
                    self.words(&["<", "string", ",", "number", ">"]);
                }
            }
            _ => self.unary(),
        }
        self.word("(");
        self.list(3, |g| {
            if g.chance(1, 5) {
                g.word("...");
            }
            g.assign_expr();
        });
        self.word(")");
    }

    fn unary(&mut self) {
        match self.rng.below(10) {
            0 => {
                let op = *self.rng.pick(&["!", "-", "+", "~", "typeof", "void", "delete"]);
                self.word(op);
                self.primary();
            }
            1 => {
                self.word("++");
                self.plain_name();
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) {
        match self.rng.below(8) {
            0..=2 => {
                let literal = *self.rng.pick(&LITERALS);
                self.word(literal);
            }
            3 if self.deeper() => {
                self.word("(");
                self.nested(Self::expr);
                self.word(")");
            }
            4 => {
                self.plain_name();
                self.words(&[".", "b", ".", "c"]);
            }
            5 => self.words(&["import", ".", "meta"]),
            _ => self.name(),
        }
    }

    fn arrow(&mut self) {
        let is_async = self.chance(1, 4);
        if is_async {
            self.word("async");
        }
        self.with_function(is_async, false, |g| {
            if g.chance(1, 3) {
                g.plain_name();
            } else {
                if g.typed() && g.chance(1, 4) {
                    if g.dialect.jsx {
                        g.words(&["<", "T", ",", ">"]);
                    } else {
                        g.words(&["<", "T", ">"]);
                    }
                }
                g.params();
                // A return type ending in `(T)` would make `(T) =>` a function type.
                if g.typed() && g.chance(1, 3) {
                    g.word(":");
                    g.pick_word(&TYPE_NAMES[..6]);
                }
            }
            g.word("=>");
            // A body starting with `{` is a block, so other expressions that might start
            // with one are parenthesized.
            match g.rng.below(3) {
                0 => g.block(),
                1 => {
                    g.word("(");
                    g.assign_expr();
                    g.word(")");
                }
                _ => g.unary(),
            }
        });
    }

    fn function_expr(&mut self) {
        self.word("(");
        self.word("function");
        let generator = self.chance(1, 4);
        if generator {
            self.word("*");
        }
        if self.chance(1, 2) {
            self.plain_name();
        }
        self.with_function(false, generator, |g| {
            g.params();
            g.block();
        });
        self.word(")");
    }

    fn object(&mut self) {
        self.word("{");
        self.list(4, |g| match g.rng.below(6) {
            0 => g.plain_name(),
            1 => {
                g.word("...");
                g.assign_expr();
            }
            2 => {
                g.member_name_no_private();
                g.words(&["(", ")"]);
                g.with_function(false, false, Self::block);
            }
            3 => {
                g.word("get");
                g.member_name_no_private();
                g.words(&["(", ")"]);
                g.with_function(false, false, Self::block);
            }
            _ => {
                g.member_name_no_private();
                g.word(":");
                g.assign_expr();
            }
        });
        self.word("}");
    }

    fn member_name_no_private(&mut self) {
        match self.rng.below(5) {
            0 => self.word("'k'"),
            1 => self.word("1"),
            2 => {
                self.word("[");
                self.assign_expr();
                self.word("]");
            }
            _ => self.name(),
        }
    }

    /// A JSX element, as one token: inside elements, whitespace and comments would be text.
    fn jsx(&mut self) {
        let mut text = String::new();
        self.jsx_element(&mut text, 0);
        self.out.push(Tok::Text(text));
    }

    fn jsx_element(&mut self, out: &mut String, depth: u32) {
        let tag = *self.rng.pick(&["div", "Foo", "a.b", "svg:path", "my-tag"]);
        if self.chance(1, 6) {
            out.push_str("<>");
            self.jsx_children(out, depth);
            out.push_str("</>");
            return;
        }
        out.push('<');
        out.push_str(tag);
        for _ in 0..self.rng.below(3) {
            match self.rng.below(4) {
                0 => out.push_str(" disabled"),
                1 => out.push_str(" class=\"c\\d\""),
                2 => out.push_str(" onClick={() => go(1)}"),
                _ => out.push_str(" {...rest}"),
            }
        }
        if self.chance(1, 3) {
            out.push_str(" />");
            return;
        }
        out.push('>');
        self.jsx_children(out, depth);
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
    }

    fn jsx_children(&mut self, out: &mut String, depth: u32) {
        for _ in 0..self.rng.below(3) {
            match self.rng.below(4) {
                0 => out.push_str("some text, it's fine"),
                1 => out.push_str("{value}"),
                2 => out.push_str("\n    "),
                _ if depth < 3 => self.jsx_element(out, depth + 1),
                _ => out.push_str("{/* comment */}"),
            }
        }
    }
}

/// The tokens of a simple type written as one string, such as `Map<K, V>`.
fn split_type(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    for (index, c) in text.char_indices() {
        if matches!(c, '<' | '>' | ',') {
            if start < index {
                pieces.push(&text[start..index]);
            }
            pieces.push(&text[index..=index]);
            start = index + 1;
        }
    }
    if start < text.len() {
        pieces.push(&text[start..]);
    }
    pieces
}
