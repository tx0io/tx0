//! Random Java programs that are syntactically valid, and random layouts for them.
//!
//! A program is a list of top-level items, each a list of tokens: a package declaration,
//! imports, and declarations of classes, interfaces, enums and records with their members,
//! or the methods and fields of a compact source file. Layout is chosen separately when
//! rendering: spaces, tabs, comments and line breaks between tokens. Every layout of a
//! program must give the same tree. Each item starts at the first column, and every line
//! inside an item is indented, as code usually is.
//!
//! The programs are meant to be accepted by the Java compiler's parser; the differential
//! test checks that they are.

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
        let mut g = Gen { rng: Rng::new(seed), out: Vec::new(), depth: 0, scope: Scope::default() };
        let mut items = Vec::new();
        let compact = g.rng.chance(1, 8);
        let module = !compact && g.rng.chance(1, 16);
        if !compact && !module && g.rng.chance(1, 2) {
            g.words(&["package", "com", ".", "example", ".", "app", ";"]);
            items.push(g.take());
        }
        for _ in 0..g.rng.below(3) {
            g.import();
            items.push(g.take());
        }
        if module {
            g.module();
            items.push(g.take());
            return Self { items };
        }
        for _ in 0..=g.rng.below(5) {
            if compact && g.rng.chance(2, 3) {
                g.top_level_member();
            } else {
                g.type_decl(Place::Top);
            }
            items.push(g.take());
        }
        if compact {
            g.words(&["void", "main", "(", ")", "{", "}"]);
            items.push(g.take());
        }
        Self { items }
    }

    /// Type declarations only, which can follow each other in one file.
    pub(crate) fn random_declarations(seed: u64) -> Self {
        let mut g = Gen { rng: Rng::new(seed), out: Vec::new(), depth: 0, scope: Scope::default() };
        let mut items = Vec::new();
        for _ in 0..=g.rng.below(5) {
            g.type_decl(Place::Top);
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

    /// Space before the token `next`: blanks, a comment, or a line break followed by
    /// indentation. No line inside an item starts at the first column.
    fn gap(&mut self, rng: &mut Rng, out: &mut String, next: &str) {
        if rng.chance(1, 8) {
            out.push_str(rng.pick(&["\n", " // note\n", "\n\n", " /* c\n */\n"]));
            self.line = match (self.open.last(), next) {
                (Some(&opener), "}") => opener,
                (Some(&opener), _) => opener + 2 + 2 * rng.index(3),
                (None, _) => 2 + 2 * rng.index(2),
            };
            for _ in 0..self.line / 2 {
                out.push_str("  ");
            }
        } else {
            out.push_str(rng.pick(&[" ", " ", " ", "  ", "\t", " /* c */ "]));
        }
    }
}

/// What the code being generated is inside of.
#[derive(Clone, Copy, Default)]
struct Scope {
    /// Inside a switch expression, where `yield` is allowed.
    switch_expression: bool,
    /// Inside a loop, where `break` and `continue` are allowed.
    looping: bool,
}

struct Gen {
    rng: Rng,
    out: Vec<Tok>,
    depth: u32,
    scope: Scope,
}

const NAMES: [&str; 12] = ["a", "b", "x", "y", "n", "value", "item2", "$el", "_tmp", "δ", "record", "with"];
const TYPE_NAMES: [&str; 6] = ["String", "Object", "Integer", "T", "Node", "Foo"];
const PRIMITIVES: [&str; 8] = ["int", "long", "boolean", "double", "char", "byte", "short", "float"];
const LITERALS: [&str; 30] = [
    "0",
    "42",
    "1_000_000",
    "0x1F",
    "0X7fff_ffff",
    "017",
    "0b1010",
    "123L",
    "0xFFFFFFFFFFFFFFFFL",
    "2147483647",
    "1.5",
    ".25",
    "1e9",
    "6.02e+23",
    "1.5f",
    "2d",
    "0x1.8p3",
    "1.",
    "'a'",
    "'\\n'",
    "'\\''",
    "'\\u0041'",
    "'\\177'",
    "\"s\"",
    "\"a\\tb\\\"c\\\\\"",
    "\"\\u00e9\\s\"",
    "\"\"",
    "true",
    "false",
    "null",
];
const TEXT_BLOCKS: [&str; 3] = [
    "\"\"\"\n        text\n        \"\"\"",
    "\"\"\"\n        a \"quoted\" \\\n        b\n        \"\"\"",
    "\"\"\"   \n        \"\"\"",
];
const BINARY: [&str; 18] =
    ["+", "-", "*", "/", "%", "<<", ">>", ">>>", "<", ">", "<=", ">=", "==", "!=", "&", "|", "^", "&&"];
const ASSIGN: [&str; 12] = ["=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>="];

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

    /// An operator. Operators that start with `>` are written as adjacent `>` and `=`
    /// tokens, which layout must not separate.
    fn operator(&mut self, op: &str) {
        if let Some(rest) = op.strip_prefix('>') {
            self.word(">");
            for c in rest.chars() {
                self.out.push(Tok::Glued(c.to_string()));
            }
        } else {
            self.word(op);
        }
    }

    fn name(&mut self) {
        let name = *self.rng.pick(&NAMES);
        self.word(name);
    }

    fn type_name(&mut self) {
        let name = *self.rng.pick(&TYPE_NAMES);
        self.word(name);
    }

    /// Whether to nest further; deep nesting gets rare quickly.
    fn deeper(&mut self) -> bool {
        self.depth < 4 && self.rng.chance(2, 3 + u64::from(self.depth) * 2)
    }

    fn nested(&mut self, f: impl FnOnce(&mut Self)) {
        self.depth += 1;
        f(self);
        self.depth -= 1;
    }

    fn comma_separated(&mut self, count: u64, mut f: impl FnMut(&mut Self)) {
        for index in 0..count {
            if index > 0 {
                self.word(",");
            }
            f(self);
        }
    }

    fn import(&mut self) {
        match self.rng.below(4) {
            0 => self.words(&["import", "java", ".", "util", ".", "List", ";"]),
            1 => self.words(&["import", "java", ".", "util", ".", "*", ";"]),
            2 => self.words(&["import", "static", "java", ".", "lang", ".", "Math", ".", "max", ";"]),
            _ => self.words(&["import", "module", "java", ".", "base", ";"]),
        }
    }

    fn module(&mut self) {
        if self.rng.chance(1, 2) {
            self.annotation();
        }
        if self.rng.chance(1, 3) {
            self.word("open");
        }
        self.words(&["module", "com", ".", "example", "{"]);
        for _ in 0..self.rng.below(5) {
            match self.rng.below(5) {
                0 => {
                    self.word("requires");
                    if self.rng.chance(1, 2) {
                        self.word("transitive");
                    }
                    if self.rng.chance(1, 3) {
                        self.word("static");
                    }
                    self.words(&["java", ".", "sql", ";"]);
                }
                1 => self.words(&["exports", "com", ".", "example", ".", "api", ";"]),
                2 => self.words(&[
                    "opens", "com", ".", "example", ".", "impl", "to", "a", ".", "b", ",", "c", ";",
                ]),
                3 => self.words(&["uses", "com", ".", "example", ".", "Service", ";"]),
                _ => self.words(&[
                    "provides", "x", ".", "S", "with", "x", ".", "Impl", ",", "x", ".", "Other", ";",
                ]),
            }
        }
        self.word("}");
    }

    fn annotation(&mut self) {
        self.word("@");
        match self.rng.below(5) {
            0 => self.word("Override"),
            1 => self.words(&["SuppressWarnings", "(", "\"unchecked\"", ")"]),
            2 => self.words(&["A", "(", "x", "=", "1", ",", "y", "=", "{", "\"a\"", ",", "\"b\"", "}", ")"]),
            3 => self.words(&["java", ".", "lang", ".", "Deprecated", "(", ")"]),
            _ => self.words(&["B", "(", "@", "C", ")"]),
        }
    }

    /// Modifiers of a member or type; `allowed` lists the keywords to choose from.
    fn modifiers(&mut self, allowed: &[&str]) {
        if self.rng.chance(1, 4) {
            self.annotation();
        }
        let mut used = Vec::new();
        for _ in 0..self.rng.below(3) {
            let modifier = *self.rng.pick(allowed);
            if !used.contains(&modifier) {
                used.push(modifier);
                self.word(modifier);
            }
        }
    }

    /// A type: primitive or reference, with type arguments and dimensions.
    fn ty(&mut self) {
        if self.rng.chance(1, 12) {
            self.words(&["@", "NonNull"]);
        }
        if self.rng.chance(1, 4) {
            let primitive = *self.rng.pick(&PRIMITIVES);
            self.word(primitive);
        } else {
            self.reference_type();
        }
        if self.rng.chance(1, 6) {
            self.words(&["[", "]"]);
            if self.rng.chance(1, 3) {
                self.words(&["[", "]"]);
            }
        }
    }

    fn reference_type(&mut self) {
        match self.rng.below(6) {
            0 => self.words(&["java", ".", "util", ".", "List"]),
            1 => self.words(&["Map", ".", "Entry"]),
            _ => self.type_name(),
        }
        if self.deeper() && self.rng.chance(1, 2) {
            self.nested(Self::type_args);
        }
    }

    fn type_args(&mut self) {
        self.word("<");
        let count = 1 + self.rng.below(2);
        self.comma_separated(count, |g| match g.rng.below(5) {
            0 => g.word("?"),
            1 => {
                g.word("?");
                g.pick_word(&["extends", "super"]);
                g.reference_type();
            }
            _ => g.reference_type(),
        });
        self.word(">");
    }

    fn type_params(&mut self) {
        self.word("<");
        let count = 1 + self.rng.below(2);
        self.comma_separated(count, |g| {
            let name = *g.rng.pick(&["T", "U", "E"]);
            g.word(name);
            if g.rng.chance(1, 3) {
                g.word("extends");
                g.reference_type();
                if g.rng.chance(1, 3) {
                    g.words(&["&", "Comparable", "<", "T", ">"]);
                }
            }
        });
        self.word(">");
    }

    /// A class, interface, enum, record or annotation interface.
    fn type_decl(&mut self, place: Place) {
        let top = place != Place::Member;
        let mut kind = self.rng.below(10);
        if (place == Place::Local || !self.deeper()) && kind == 9 {
            kind = 0;
        }
        let name = *self.rng.pick(&["Foo", "Bar", "Node", "Shape", "Main"]);
        match kind {
            0..=3 => self.class_decl(place, name),
            4 | 5 => {
                self.modifiers(if top {
                    &["abstract", "strictfp"]
                } else {
                    &["public", "static", "private"]
                });
                self.words(&["interface", name]);
                if self.rng.chance(1, 4) {
                    self.type_params();
                }
                if self.rng.chance(1, 3) {
                    self.word("extends");
                    self.reference_type();
                }
                self.class_body(name, Body::Interface);
            }
            6 => {
                self.modifiers(if top { &["strictfp"] } else { &["public", "static"] });
                self.words(&["enum", name]);
                if self.rng.chance(1, 3) {
                    self.word("implements");
                    self.reference_type();
                }
                self.enum_body(name);
            }
            7 | 8 => {
                self.modifiers(if top { &["final", "strictfp"] } else { &["public", "static", "final"] });
                self.words(&["record", name]);
                if self.rng.chance(1, 4) {
                    self.type_params();
                }
                self.word("(");
                let count = self.rng.below(3);
                self.comma_separated(count, |g| {
                    if g.rng.chance(1, 5) {
                        g.annotation();
                    }
                    g.ty();
                    g.name();
                });
                self.word(")");
                if self.rng.chance(1, 3) {
                    self.word("implements");
                    self.reference_type();
                }
                self.class_body(name, Body::Record);
            }
            _ => {
                self.words(&["@", "interface", name, "{"]);
                for _ in 0..self.rng.below(3) {
                    self.ty();
                    self.name();
                    self.words(&["(", ")"]);
                    if self.rng.chance(1, 2) {
                        self.word("default");
                        if self.rng.chance(1, 2) {
                            self.words(&["{", "1", ",", "2", "}"]);
                        } else {
                            self.literal();
                        }
                    }
                    self.word(";");
                }
                self.word("}");
            }
        }
    }

    fn class_decl(&mut self, place: Place, name: &str) {
        let local = place == Place::Local;
        let sealed = !local && self.rng.chance(1, 6);
        self.modifiers(if place == Place::Member {
            &["public", "private", "static", "final", "abstract", "protected"]
        } else {
            &["final", "abstract", "strictfp"]
        });
        if sealed {
            self.word("sealed");
        } else if !local && self.rng.chance(1, 10) {
            self.word("non");
            self.out.push(Tok::Glued("-".to_owned()));
            self.out.push(Tok::Glued("sealed".to_owned()));
        }
        self.words(&["class", name]);
        if self.rng.chance(1, 4) {
            self.type_params();
        }
        if self.rng.chance(1, 3) {
            self.word("extends");
            self.reference_type();
        }
        if self.rng.chance(1, 3) {
            self.word("implements");
            let count = 1 + self.rng.below(2);
            self.comma_separated(count, Self::reference_type);
        }
        if sealed {
            self.words(&["permits", "A", ",", "B"]);
        }
        self.class_body(name, Body::Class);
    }

    fn class_body(&mut self, name: &str, body: Body) {
        self.word("{");
        if body == Body::Record && self.rng.chance(1, 3) {
            self.words(&["public", name, "{"]);
            self.block_statements();
            self.word("}");
        }
        for _ in 0..self.rng.below(5) {
            self.member(name, body);
        }
        self.word("}");
    }

    fn enum_body(&mut self, name: &str) {
        self.word("{");
        let count = self.rng.below(4);
        let constants = ["RED", "GREEN", "BLUE", "ON"];
        for index in 0..count {
            if index > 0 {
                self.word(",");
            }
            if self.rng.chance(1, 6) {
                self.annotation();
            }
            self.word(constants[usize::try_from(index).unwrap()]);
            if self.rng.chance(1, 3) {
                self.word("(");
                self.expr();
                self.word(")");
            }
            if self.deeper() && self.rng.chance(1, 4) {
                self.nested(|g| g.class_body("", Body::Class));
            }
        }
        if count > 0 && self.rng.chance(1, 4) {
            self.word(",");
        }
        if self.rng.chance(1, 2) {
            self.word(";");
            for _ in 0..self.rng.below(3) {
                self.member(name, Body::Enum);
            }
        }
        self.word("}");
    }

    /// A member of a type body.
    fn member(&mut self, class: &str, body: Body) {
        let choice = self.rng.below(12);
        match choice {
            0 | 1 if body != Body::Interface => {
                // A field; records have only static ones.
                self.modifiers(&["private", "final", "transient", "volatile"]);
                if body == Body::Record || self.rng.chance(1, 3) {
                    self.word("static");
                }
                self.ty();
                self.declarators(false);
                self.word(";");
            }
            0 | 1 => {
                self.ty();
                self.name();
                self.word("=");
                self.expr();
                self.word(";");
            }
            2..=5 => {
                let modifiers: &[&str] = match body {
                    Body::Interface => &["public", "static", "private"],
                    _ => &["public", "private", "protected", "static", "final", "synchronized"],
                };
                self.modifiers(modifiers);
                let default = body == Body::Interface && self.rng.chance(1, 3);
                if default {
                    self.word("default");
                }
                if self.rng.chance(1, 5) {
                    self.type_params();
                }
                if self.rng.chance(1, 3) {
                    self.word("void");
                } else {
                    self.ty();
                }
                self.name();
                self.params();
                if self.rng.chance(1, 5) {
                    self.words(&["throws", "Exception"]);
                }
                if body == Body::Interface && !default && self.rng.chance(1, 2) {
                    self.word(";");
                } else {
                    self.block();
                }
            }
            6 if !matches!(body, Body::Interface) && !class.is_empty() => {
                self.modifiers(&["public", "private", "protected"]);
                self.word(class);
                self.params();
                self.word("{");
                if body == Body::Class && self.rng.chance(1, 2) {
                    // Statements before an explicit constructor call are allowed.
                    if self.rng.chance(1, 2) {
                        self.statement();
                    }
                    self.pick_word(&["super", "this"]);
                    self.words(&["(", ")", ";"]);
                }
                self.block_statements();
                self.word("}");
            }
            7 if matches!(body, Body::Class | Body::Enum) => {
                if self.rng.chance(1, 2) {
                    self.word("static");
                }
                self.block();
            }
            8 if self.deeper() => self.nested(|g| g.type_decl(Place::Member)),
            9 => self.word(";"),
            _ => {
                self.modifiers(&["public", "private", "final"]);
                if body == Body::Interface || self.rng.chance(1, 3) {
                    self.word("static");
                }
                self.word("void");
                self.name();
                self.params();
                self.block();
            }
        }
    }

    /// A method or field of a compact source file.
    fn top_level_member(&mut self) {
        if self.rng.chance(1, 2) {
            self.modifiers(&["static", "final", "private"]);
            self.ty();
            // One variable: JDK 25 does not take more at the top level, as later JDKs do.
            self.name();
            if self.rng.chance(1, 2) {
                self.word("=");
                self.expr();
            }
            self.word(";");
        } else {
            self.modifiers(&["static", "private"]);
            if self.rng.chance(1, 2) {
                self.word("void");
            } else {
                self.ty();
            }
            self.pick_word(&["helper", "compute", "f"]);
            self.params();
            self.block();
        }
    }

    fn params(&mut self) {
        self.word("(");
        let count = self.rng.below(3);
        self.comma_separated(count, |g| {
            if g.rng.chance(1, 5) {
                g.word("final");
            }
            g.ty();
            g.name();
        });
        if self.rng.chance(1, 8) {
            if count > 0 {
                self.word(",");
            }
            self.words(&["String", "...", "rest"]);
        }
        self.word(")");
    }

    /// Variables after a type, with initializers; with `local`, also `_`.
    fn declarators(&mut self, local: bool) {
        let count = 1 + self.rng.below(2);
        self.comma_separated(count, |g| {
            if local && g.rng.chance(1, 8) {
                g.words(&["_", "="]);
                g.expr();
                return;
            }
            g.name();
            if g.rng.chance(1, 10) {
                g.words(&["[", "]", "=", "{", "1", ",", "2", "}"]);
            } else if g.rng.chance(1, 2) {
                g.word("=");
                g.expr();
            }
        });
    }

    fn block(&mut self) {
        self.word("{");
        self.block_statements();
        self.word("}");
    }

    fn block_statements(&mut self) {
        if !self.deeper() {
            return;
        }
        let count = self.rng.below(4);
        self.nested(|g| {
            for _ in 0..count {
                g.statement();
            }
        });
    }

    fn statement(&mut self) {
        match self.rng.below(24) {
            0 | 1 => {
                if self.rng.chance(1, 5) {
                    self.word("final");
                }
                if self.rng.chance(1, 4) {
                    self.word("var");
                    self.name();
                    self.word("=");
                    self.expr();
                } else {
                    self.ty();
                    self.declarators(true);
                }
                self.word(";");
            }
            5 => {
                self.words(&["if", "("]);
                self.condition();
                self.word(")");
                self.body();
                if self.rng.chance(1, 2) {
                    self.word("else");
                    if self.rng.chance(1, 3) {
                        self.words(&["if", "(", "b", ")"]);
                    }
                    self.body();
                }
            }
            6..=9 => self.loop_statement_of_any_kind(),
            10 => self.switch_statement(),
            11 => self.try_statement(),
            12 => {
                self.word("return");
                if self.rng.chance(1, 2) {
                    self.expr();
                }
                self.word(";");
            }
            13 => {
                self.word("throw");
                self.words(&["new", "RuntimeException", "("]);
                if self.rng.chance(1, 2) {
                    self.expr();
                }
                self.words(&[")", ";"]);
            }
            14 if self.scope.looping => {
                self.pick_word(&["break", "continue"]);
                self.word(";");
            }
            15 => {
                self.words(&["assert"]);
                self.condition();
                if self.rng.chance(1, 2) {
                    self.word(":");
                    self.expr();
                }
                self.word(";");
            }
            16 => {
                self.words(&["synchronized", "("]);
                self.expr();
                self.word(")");
                self.block();
            }
            17 => {
                self.words(&["outer", ":"]);
                self.loop_statement();
            }
            18 if self.deeper() => {
                // A local class, record, enum or interface.
                self.nested(|g| g.type_decl(Place::Local));
            }
            19 => self.word(";"),
            20 if self.scope.switch_expression => {
                self.word("yield");
                self.expr();
                self.word(";");
            }
            21 => self.block(),
            _ => self.expression_statement(),
        }
    }

    fn loop_statement_of_any_kind(&mut self) {
        match self.rng.below(4) {
            0 => {
                self.words(&["while", "("]);
                self.condition();
                self.word(")");
                self.loop_body();
            }
            1 => {
                self.word("do");
                self.loop_body();
                self.words(&["while", "("]);
                self.condition();
                self.words(&[")", ";"]);
            }
            2 => {
                self.words(&["for", "("]);
                match self.rng.below(4) {
                    0 | 1 => self.words(&["int", "i", "=", "0", ",", "j", "=", "1"]),
                    2 => self.words(&["i", "=", "0", ",", "j", "=", "1"]),
                    _ => {}
                }
                self.word(";");
                if self.rng.chance(2, 3) {
                    self.condition();
                }
                self.word(";");
                if self.rng.chance(2, 3) {
                    self.words(&["i", "++", ",", "--", "j"]);
                }
                self.word(")");
                self.loop_body();
            }
            _ => {
                self.words(&["for", "("]);
                if self.rng.chance(1, 3) {
                    self.word("var");
                } else {
                    self.ty();
                }
                self.name();
                self.word(":");
                self.expr();
                self.word(")");
                self.loop_body();
            }
        }
    }

    /// The body of `if`, `else` or a loop: a block or a single statement that declares
    /// nothing.
    fn body(&mut self) {
        if self.rng.chance(2, 3) {
            self.block();
        } else {
            self.expression_statement();
        }
    }

    fn loop_body(&mut self) {
        let saved = self.scope;
        self.scope.looping = true;
        self.body();
        self.scope = saved;
    }

    fn loop_statement(&mut self) {
        self.words(&["while", "(", "true", ")"]);
        self.loop_body();
    }

    fn expression_statement(&mut self) {
        match self.rng.below(6) {
            0 | 1 => {
                self.assignable();
                let op = *self.rng.pick(&ASSIGN);
                self.operator(op);
                self.expr();
            }
            2 => {
                self.assignable();
                self.pick_word(&["++", "--"]);
            }
            3 => {
                self.pick_word(&["++", "--"]);
                self.assignable();
            }
            4 => self.call(),
            _ => {
                self.words(&["new", "Foo", "("]);
                self.args();
                self.word(")");
            }
        }
        self.word(";");
    }

    /// An expression that can be assigned to.
    fn assignable(&mut self) {
        match self.rng.below(4) {
            0 => {
                self.words(&["this", "."]);
                self.name();
            }
            1 => {
                self.name();
                self.word("[");
                self.expr();
                self.word("]");
            }
            _ => self.name(),
        }
    }

    fn call(&mut self) {
        match self.rng.below(5) {
            0 => {
                self.name();
                self.word(".");
            }
            1 => self.words(&["this", ".", "<", "String", ">"]),
            2 => self.words(&["super", "."]),
            3 => self.words(&["java", ".", "util", ".", "Objects", "."]),
            _ => {}
        }
        self.pick_word(&["f", "run", "apply", "of"]);
        self.word("(");
        self.args();
        self.word(")");
    }

    fn args(&mut self) {
        let count = self.rng.below(3);
        self.comma_separated(count, |g| {
            if g.rng.chance(1, 5) {
                g.lambda();
            } else {
                g.expr();
            }
        });
    }

    fn condition(&mut self) {
        match self.rng.below(4) {
            0 => {
                self.name();
                self.words(&["instanceof", "String", "s"]);
                if self.rng.chance(1, 2) {
                    self.words(&["&&", "!", "s", ".", "isEmpty", "(", ")"]);
                }
            }
            1 => {
                self.name();
                self.words(&["instanceof", "Point", "(", "int", "px", ",", "var", "py", ")"]);
            }
            _ => self.expr(),
        }
    }

    fn switch_statement(&mut self) {
        self.words(&["switch", "("]);
        self.expr();
        self.words(&[")", "{"]);
        let rules = self.rng.chance(1, 2);
        for _ in 0..self.rng.below(4) {
            self.case_label(rules);
            if rules {
                self.word("->");
                match self.rng.below(3) {
                    0 => self.block(),
                    1 => self.words(&["throw", "new", "Error", "(", ")", ";"]),
                    _ => self.expression_statement(),
                }
            } else {
                self.word(":");
                self.block_statements();
            }
        }
        self.word("}");
    }

    fn case_label(&mut self, patterns_ok: bool) {
        if self.rng.chance(1, 5) {
            self.word("default");
            return;
        }
        self.word("case");
        match self.rng.below(if patterns_ok { 6 } else { 3 }) {
            0 => self.literal_constant(),
            1 => self.words(&["1", ",", "2", ",", "3"]),
            2 => self.words(&["RED", ",", "GREEN"]),
            3 => self.words(&["null", ",", "default"]),
            4 => {
                self.words(&["Integer", "i"]);
                if self.rng.chance(1, 2) {
                    self.words(&["when", "i", ">", "0"]);
                }
            }
            _ => self.words(&["Point", "(", "var", "px", ",", "_", ")"]),
        }
    }

    fn literal_constant(&mut self) {
        let constant = *self.rng.pick(&["0", "'c'", "\"s\"", "A", "B", "1", "-1"]);
        self.word(constant);
    }

    fn try_statement(&mut self) {
        self.word("try");
        let resources = self.rng.chance(1, 2);
        if resources {
            self.word("(");
            if self.rng.chance(1, 2) {
                self.words(&["var", "in", "=", "open", "(", ")"]);
            } else {
                self.words(&["Reader", "r", "=", "open", "(", ")", ";", "out"]);
            }
            self.word(")");
        }
        self.block();
        let catches = self.rng.below(3);
        for _ in 0..catches {
            self.words(&["catch", "("]);
            if self.rng.chance(1, 3) {
                self.words(&["IOException", "|", "RuntimeException"]);
            } else {
                self.word("Exception");
            }
            self.pick_word(&["e", "_"]);
            self.word(")");
            self.block();
        }
        if catches == 0 && !resources || self.rng.chance(1, 3) {
            self.word("finally");
            self.block();
        }
    }

    fn literal(&mut self) {
        if self.rng.chance(1, 20) {
            let text = *self.rng.pick(&TEXT_BLOCKS);
            self.word(text);
        } else {
            let literal = *self.rng.pick(&LITERALS);
            self.word(literal);
        }
    }

    fn expr(&mut self) {
        if !self.deeper() {
            self.primary_leaf();
            return;
        }
        self.nested(|g| match g.rng.below(16) {
            0..=2 => {
                g.unary();
                let op = *g.rng.pick(&BINARY);
                g.operator(op);
                g.unary();
            }
            3 => {
                g.unary();
                g.word("?");
                g.expr();
                g.word(":");
                g.expr();
            }
            4 => {
                g.word("(");
                g.pick_word(&["int", "Object", "String", "long"]);
                g.word(")");
                g.unary();
            }
            5 => {
                g.words(&[
                    "(",
                    "Runnable",
                    "&",
                    "java",
                    ".",
                    "io",
                    ".",
                    "Serializable",
                    ")",
                    "(",
                    ")",
                    "->",
                    "{",
                    "}",
                ]);
            }
            6 => {
                g.word("(");
                g.expr();
                g.word(")");
            }
            7 => g.switch_expression(),
            8 => g.creation(),
            9 => g.method_reference(),
            10 => g.call(),
            11 => {
                g.name();
                g.words(&["instanceof", "String"]);
            }
            12 => {
                g.unary();
                g.pick_word(&["+", "*", "||"]);
                g.expr();
            }
            _ => g.unary(),
        });
    }

    fn unary(&mut self) {
        match self.rng.below(8) {
            0 => {
                self.pick_word(&["!", "~", "-", "+"]);
                self.primary_leaf();
            }
            1 => {
                self.primary_leaf_name();
                self.pick_word(&["++", "--"]);
            }
            _ => self.primary_leaf(),
        }
    }

    fn primary_leaf_name(&mut self) {
        self.name();
    }

    fn primary_leaf(&mut self) {
        match self.rng.below(12) {
            0..=3 => self.literal(),
            4 => self.word("this"),
            5 => {
                self.name();
                self.word(".");
                self.name();
            }
            6 => {
                self.name();
                self.word("[");
                self.literal_constant();
                self.word("]");
            }
            7 => {
                self.pick_word(&["int", "String", "Foo"]);
                self.words(&["[", "]", ".", "class"]);
            }
            8 => self.words(&["Foo", ".", "this", ".", "x"]),
            9 => self.words(&["a", ".", "b", "(", ")", ".", "c"]),
            _ => self.name(),
        }
    }

    fn lambda(&mut self) {
        match self.rng.below(5) {
            0 => {
                self.name();
                self.word("->");
            }
            1 => self.words(&["(", ")", "->"]),
            2 => self.words(&["(", "x", ",", "y", ")", "->"]),
            3 => self.words(&["(", "int", "x", ",", "String", "y", ")", "->"]),
            _ => self.words(&["(", "var", "x", ",", "var", "_", ")", "->"]),
        }
        if self.deeper() && self.rng.chance(1, 2) {
            self.nested(Self::block);
        } else {
            self.expr();
        }
    }

    fn method_reference(&mut self) {
        match self.rng.below(6) {
            0 => self.words(&["String", "::", "valueOf"]),
            1 => self.words(&["java", ".", "util", ".", "ArrayList", "<", "String", ">", "::", "new"]),
            2 => self.words(&["int", "[", "]", "::", "new"]),
            3 => self.words(&["super", "::", "toString"]),
            4 => self.words(&["this", "::", "<", "T", ">", "run"]),
            _ => self.words(&["List", "<", "Map", "<", "K", ",", "V", ">", ">", "::", "size"]),
        }
    }

    fn creation(&mut self) {
        self.word("new");
        match self.rng.below(5) {
            0 => {
                self.words(&["int", "["]);
                self.expr();
                self.words(&["]", "[", "]"]);
            }
            1 => self.words(&["String", "[", "]", "{", "\"a\"", ",", "}"]),
            2 => {
                self.words(&["java", ".", "util", ".", "HashMap", "<", ">", "("]);
                self.args();
                self.word(")");
            }
            3 if self.deeper() => {
                self.words(&["Object", "(", ")"]);
                self.nested(|g| g.class_body("", Body::Class));
            }
            _ => {
                self.words(&["Foo", "<", "String", ">", "("]);
                self.args();
                self.word(")");
            }
        }
    }

    fn switch_expression(&mut self) {
        let saved = self.scope;
        self.words(&["switch", "("]);
        self.expr();
        self.words(&[")", "{"]);
        let rules = self.rng.chance(2, 3);
        self.scope.switch_expression = true;
        for _ in 0..=self.rng.below(3) {
            self.case_label(rules);
            if rules {
                self.word("->");
                match self.rng.below(3) {
                    0 => {
                        self.word("{");
                        self.block_statements();
                        self.words(&["yield", "1", ";", "}"]);
                    }
                    1 => self.words(&["throw", "new", "Error", "(", ")", ";"]),
                    _ => {
                        self.expr();
                        self.word(";");
                    }
                }
            } else {
                self.word(":");
                self.block_statements();
                self.words(&["yield", "2", ";"]);
            }
        }
        self.word("}");
        self.scope = saved;
    }
}

/// Where a type is declared.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Top,
    Member,
    /// In a block, where a declaration cannot start with an access modifier or `static`.
    Local,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Body {
    Class,
    Interface,
    Enum,
    Record,
}
