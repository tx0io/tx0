//! Random valid PHP programs.
//!
//! A program is a list of top-level items, each a list of tokens. Rendering joins the
//! tokens with random layout: spaces, line breaks and comments, never nothing, so that two
//! tokens are never read as one. After `->` and `?->` only whitespace follows, as PHP
//! reads a keyword after a comment there as the keyword, not as a member name. A raw piece, such as a string with interpolation, a
//! heredoc or inline HTML with its tags, is written as it is.
//!
//! Every program is valid for PHP's parser: operands that are themselves operations are
//! parenthesized, since PHP rejects chained comparisons and unparenthesized nested
//! ternaries, and statements appear only where they are allowed.

use tx0_testkit::Rng;

#[derive(Clone, Debug)]
pub(crate) enum Tok {
    Text(String),
    Raw(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Program {
    pub(crate) items: Vec<Vec<Tok>>,
}

const NAMES: [&str; 8] = ["alpha", "beta", "gamma", "delta", "item", "value", "count", "data"];
const CLASSES: [&str; 6] = ["Widget", "Repo", "Node", "Config", "App\\Model\\User", "\\Exception"];
const TYPES: [&str; 9] =
    ["int", "string", "?array", "bool", "float", "mixed", "Widget", "int|string", "?\\Countable"];
const BINARY: [&str; 26] = [
    "+", "-", "*", "/", "%", "**", ".", "==", "!=", "===", "!==", "<", "<=", ">", ">=", "<=>", "&&", "||",
    "and", "or", "xor", "&", "|", "^", "<<", "??",
];
const ASSIGN: [&str; 8] = ["=", "+=", "-=", ".=", "??=", "*=", "|=", "**="];

impl Program {
    pub(crate) fn random(seed: u64) -> Self {
        let mut g = Gen { rng: Rng::new(seed), out: Vec::new(), depth: 0, loops: 0 };
        let count = 1 + g.rng.index(6);
        let mut items = Vec::new();
        for _ in 0..count {
            g.item();
            items.push(std::mem::take(&mut g.out));
        }
        Self { items }
    }

    /// The program as text, laid out at random by `seed`.
    pub(crate) fn render(&self, seed: u64) -> String {
        let mut rng = Rng::new(seed ^ 0x9e37_79b9_7f4a_7c15);
        let mut text = String::from("<?php\n");
        for item in &self.items {
            for tok in item {
                let s = match tok {
                    Tok::Text(s) | Tok::Raw(s) => s,
                };
                text.push_str(s);
                let layout = rng.below(12);
                let layout = if matches!(s.as_str(), "->" | "?->") && (2..=4).contains(&layout) {
                    layout + 3
                } else {
                    layout
                };
                text.push_str(match layout {
                    0 => "\n",
                    1 => "\n    ",
                    2 => " /* note */ ",
                    3 => " // note\n",
                    4 => " # note\n",
                    5 => "  ",
                    6 => "\t",
                    _ => " ",
                });
            }
            text.push('\n');
        }
        text
    }
}

struct Gen {
    rng: Rng,
    out: Vec<Tok>,
    depth: u32,
    loops: u32,
}

impl Gen {
    fn t(&mut self, text: &str) {
        self.out.push(Tok::Text(text.to_owned()));
    }

    fn pick_t(&mut self, options: &[&str]) {
        let text = *self.rng.pick(options);
        self.t(text);
    }

    fn raw(&mut self, text: String) {
        self.out.push(Tok::Raw(text));
    }

    fn name(&mut self) -> &'static str {
        self.rng.pick(&NAMES)
    }

    fn var(&mut self) {
        let name = format!("${}", self.name());
        self.t(&name);
    }

    fn deep(&self) -> bool {
        self.depth > 3
    }

    fn item(&mut self) {
        match self.rng.below(9) {
            0 | 1 => self.function(),
            2 | 3 => self.class(),
            4 => self.interface(),
            5 => self.enumeration(),
            6 => {
                self.t("const");
                self.t("LIMIT");
                self.t("=");
                self.expr();
                self.t(";");
            }
            7 => {
                self.t("use");
                let class = *self.rng.pick(&["App\\Model\\User", "Psr\\Log\\LoggerInterface", "Foo"]);
                self.t(class);
                if self.rng.chance(1, 2) {
                    self.t("as");
                    self.t("Alias");
                }
                self.t(";");
            }
            _ => self.stmt(),
        }
    }

    fn attributes(&mut self) {
        if self.rng.chance(1, 4) {
            self.t("#[");
            self.t("Route");
            if self.rng.chance(1, 2) {
                self.t("(");
                self.t("'/path'");
                self.t(",");
                self.t("methods:");
                self.t("['GET']");
                self.t(")");
            }
            self.t("]");
        }
    }

    fn function(&mut self) {
        self.attributes();
        self.t("function");
        let name = format!("make_{}", self.name());
        self.t(&name);
        self.params(false);
        self.return_type();
        self.block();
    }

    fn params(&mut self, promote: bool) {
        self.t("(");
        let count = self.rng.index(4);
        for i in 0..count {
            if i > 0 {
                self.t(",");
            }
            if promote && self.rng.chance(1, 2) {
                self.pick_t(&["public", "private readonly", "protected"]);
            }
            if self.rng.chance(2, 3) {
                let ty = *self.rng.pick(&TYPES);
                self.t(ty);
            }
            if self.rng.chance(1, 6) {
                self.t("&");
            }
            let name = format!("$p{i}");
            self.t(&name);
            if self.rng.chance(1, 3) {
                self.t("=");
                self.literal();
            }
        }
        self.t(")");
    }

    fn return_type(&mut self) {
        if self.rng.chance(1, 2) {
            self.t(":");
            let ty = *self.rng.pick(&["void", "int", "?string", "static", "array|false", "never", "self"]);
            self.t(ty);
        }
    }

    fn block(&mut self) {
        self.t("{");
        self.depth += 1;
        let count = if self.deep() { 0 } else { self.rng.index(4) };
        for _ in 0..count {
            self.stmt();
        }
        self.depth -= 1;
        self.t("}");
    }

    fn class(&mut self) {
        self.attributes();
        let modifier = *self.rng.pick(&["", "final", "abstract", "readonly", "final readonly"]);
        if !modifier.is_empty() {
            self.t(modifier);
        }
        self.t("class");
        self.t("Thing");
        if self.rng.chance(1, 3) {
            self.t("extends");
            self.t("Base");
        }
        if self.rng.chance(1, 3) {
            self.t("implements");
            self.t("Countable");
            self.t(",");
            self.t("\\JsonSerializable");
        }
        self.t("{");
        let count = self.rng.index(5);
        for _ in 0..count {
            self.member();
        }
        self.t("}");
    }

    fn member(&mut self) {
        match self.rng.below(5) {
            0 => {
                self.t("use");
                self.t("Loggable");
                self.t(";");
            }
            1 => {
                self.pick_t(&["public", "private", "protected static", "public readonly"]);
                let ty = *self.rng.pick(&TYPES);
                self.t(ty);
                self.var();
                if self.rng.chance(1, 2) {
                    self.t("=");
                    self.literal();
                }
                self.t(";");
            }
            2 => {
                self.pick_t(&["const", "public const", "final public const int"]);
                self.t("MAX");
                self.t("=");
                self.literal();
                self.t(";");
            }
            3 => {
                self.t("public");
                self.t("function");
                self.t("__construct");
                self.params(true);
                self.block();
            }
            _ => {
                self.attributes();
                self.pick_t(&["public", "private", "protected", "public static", "final public"]);
                self.t("function");
                let name = *self.rng.pick(&["run", "list", "get", "new", "handle"]);
                self.t(name);
                self.params(false);
                self.return_type();
                self.block();
            }
        }
    }

    fn interface(&mut self) {
        self.t("interface");
        self.t("Shape");
        if self.rng.chance(1, 2) {
            self.t("extends");
            self.t("Countable");
        }
        self.t("{");
        for _ in 0..self.rng.index(3) {
            self.t("public");
            self.t("function");
            self.t("area");
            self.params(false);
            self.return_type();
            self.t(";");
        }
        self.t("}");
    }

    fn enumeration(&mut self) {
        self.t("enum");
        self.t("Suit");
        let backed = self.rng.chance(1, 2);
        if backed {
            self.t(":");
            self.t("string");
        }
        self.t("{");
        for case in ["Hearts", "Spades"] {
            self.t("case");
            self.t(case);
            if backed {
                self.t("=");
                let value = format!("'{}'", case.to_lowercase());
                self.t(&value);
            }
            self.t(";");
        }
        if self.rng.chance(1, 2) {
            self.t("public");
            self.t("function");
            self.t("label");
            self.t("(");
            self.t(")");
            self.t(":");
            self.t("string");
            self.t("{");
            self.t("return");
            self.t("match");
            self.t("(");
            self.t("$this");
            self.t(")");
            self.t("{");
            self.t("self::Hearts");
            self.t("=>");
            self.t("'H'");
            self.t(",");
            self.t("default");
            self.t("=>");
            self.t("'?'");
            self.t("}");
            self.t(";");
            self.t("}");
        }
        self.t("}");
    }

    fn body(&mut self, alternative: Option<&str>) {
        match alternative {
            Some(end) => {
                self.t(":");
                self.depth += 1;
                if !self.deep() {
                    for _ in 0..self.rng.index(3) {
                        self.stmt();
                    }
                }
                self.depth -= 1;
                if end.is_empty() {
                    // An `if` without `else` as the last statement would take the
                    // `else` that follows.
                    self.t(";");
                } else {
                    self.t(end);
                    self.t(";");
                }
            }
            None => self.block(),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn stmt(&mut self) {
        let choice = if self.deep() { self.rng.below(3) } else { self.rng.below(17) };
        match choice {
            0 => {
                self.t("echo");
                self.expr();
                if self.rng.chance(1, 3) {
                    self.t(",");
                    self.expr();
                }
                self.t(";");
            }
            1 => {
                self.var();
                let op = *self.rng.pick(&ASSIGN);
                self.t(op);
                self.expr();
                self.t(";");
            }
            2 => {
                self.call();
                self.t(";");
            }
            3 => {
                let alternative = self.rng.chance(1, 3);
                self.t("if");
                self.t("(");
                self.expr();
                self.t(")");
                self.body(alternative.then_some(""));
                if self.rng.chance(1, 2) {
                    self.t("elseif");
                    self.t("(");
                    self.expr();
                    self.t(")");
                    self.body(alternative.then_some(""));
                }
                if self.rng.chance(1, 2) {
                    self.t("else");
                    self.body(alternative.then_some(""));
                }
                if alternative {
                    self.t("endif");
                    self.t(";");
                }
            }
            4 => {
                let alternative = self.rng.chance(1, 3);
                self.t("foreach");
                self.t("(");
                self.expr_atom();
                self.t("as");
                if self.rng.chance(1, 2) {
                    self.t("$k");
                    self.t("=>");
                }
                if self.rng.chance(1, 4) {
                    self.t("&");
                }
                self.t("$v");
                self.t(")");
                self.loops += 1;
                self.body(alternative.then_some("endforeach"));
                self.loops -= 1;
            }
            5 => {
                self.t("for");
                self.t("(");
                self.t("$i");
                self.t("=");
                self.t("0");
                self.t(";");
                self.t("$i");
                self.t("<");
                self.t("10");
                self.t(";");
                self.t("$i++");
                self.t(")");
                self.loops += 1;
                let alternative = self.rng.chance(1, 4);
                self.body(alternative.then_some("endfor"));
                self.loops -= 1;
            }
            6 => {
                self.t("while");
                self.t("(");
                self.expr();
                self.t(")");
                self.loops += 1;
                let alternative = self.rng.chance(1, 4);
                self.body(alternative.then_some("endwhile"));
                self.loops -= 1;
            }
            7 => {
                self.t("do");
                self.loops += 1;
                self.block();
                self.loops -= 1;
                self.t("while");
                self.t("(");
                self.expr();
                self.t(")");
                self.t(";");
            }
            8 => {
                self.t("switch");
                self.t("(");
                self.var();
                self.t(")");
                self.t("{");
                self.loops += 1;
                for _ in 0..self.rng.index(3) {
                    self.t("case");
                    self.literal();
                    self.t(":");
                    self.depth += 1;
                    self.stmt();
                    self.depth -= 1;
                    self.t("break");
                    self.t(";");
                }
                if self.rng.chance(1, 2) {
                    self.t("default");
                    self.t(":");
                }
                self.loops -= 1;
                self.t("}");
            }
            9 => {
                self.t("try");
                self.block();
                self.t("catch");
                self.t("(");
                self.t("\\RuntimeException");
                if self.rng.chance(1, 2) {
                    self.t("|");
                    self.t("LogicException");
                }
                if self.rng.chance(2, 3) {
                    self.t("$e");
                }
                self.t(")");
                self.block();
                if self.rng.chance(1, 2) {
                    self.t("finally");
                    self.block();
                }
            }
            10 => {
                self.t("return");
                if self.rng.chance(2, 3) {
                    self.expr();
                }
                self.t(";");
            }
            11 if self.loops > 0 => {
                self.pick_t(&["break", "continue"]);
                self.t(";");
            }
            11 => {
                self.t("global");
                self.var();
                self.t(";");
            }
            12 => {
                self.t("static");
                self.var();
                self.t("=");
                self.literal();
                self.t(";");
            }
            // Inline HTML with its tags is two statements, which at the top level would
            // be two items.
            13 if self.depth > 0 => {
                let html = *self.rng.pick(&["<div class=\"x\">", "\n<p>text</p>\n", "<?xml?>", " "]);
                self.raw(format!("?>{html}<?php\n"));
            }
            14 => {
                self.t("unset");
                self.t("(");
                self.var();
                self.t(")");
                self.t(";");
            }
            15 => {
                self.t("throw");
                self.t("new");
                self.t("\\RuntimeException");
                self.t("(");
                self.string();
                self.t(")");
                self.t(";");
            }
            _ => self.block(),
        }
    }

    fn call(&mut self) {
        match self.rng.below(4) {
            0 => {
                let name = format!("make_{}", self.name());
                self.t(&name);
            }
            1 => {
                self.var();
                self.pick_t(&["->", "?->"]);
                let method = *self.rng.pick(&["run", "list", "get", "new", "class"]);
                self.t(method);
            }
            2 => {
                let class = *self.rng.pick(&CLASSES);
                self.t(class);
                self.t("::");
                self.t("create");
            }
            _ => {
                self.pick_t(&["parent", "static", "self"]);
                self.t("::");
                self.t("handle");
            }
        }
        self.args();
    }

    fn args(&mut self) {
        self.t("(");
        if self.rng.chance(1, 8) {
            self.t("...");
            self.t(")");
            return;
        }
        let count = if self.deep() { 0 } else { self.rng.index(4) };
        let mut named = false;
        for i in 0..count {
            if i > 0 {
                self.t(",");
            }
            if named || self.rng.chance(1, 5) {
                named = true;
                let label = format!("{}:", self.rng.pick(&["key", "array", "class", "default"]));
                self.t(&label);
            } else if self.rng.chance(1, 8) {
                self.t("...");
            }
            self.expr();
        }
        if count > 0 && self.rng.chance(1, 4) {
            self.t(",");
        }
        self.t(")");
    }

    fn literal(&mut self) {
        match self.rng.below(8) {
            0 => self.t("42"),
            1 => self.t("0x1F"),
            2 => self.t("1_000.5e3"),
            3 => self.t("'single'"),
            4 => self.t("\"double\""),
            5 => self.pick_t(&["true", "FALSE", "null"]),
            6 => self.t("[]"),
            _ => self.t("-1"),
        }
    }

    fn string(&mut self) {
        match self.rng.below(6) {
            0 => self.raw("\"plain $alpha and {$beta->gamma} and ${delta}\"".to_owned()),
            1 => self.raw(
                "\"key $data[key] index $data[0] neg $data[-1] var $data[$item] prop $item->value\""
                    .to_owned(),
            ),
            2 => self.raw("<<<EOT\n  Hello $alpha\n  {$beta['x']} done\n  EOT".to_owned()),
            3 => self.raw("<<<'NOW'\nraw $text {$x}\nNOW".to_owned()),
            4 => self.raw("`ls {$alpha}`".to_owned()),
            _ => self.raw("<<<\"SQL\"\nSELECT * FROM t WHERE id = {$id}\nSQL".to_owned()),
        }
    }

    fn expr_atom(&mut self) {
        match self.rng.below(5) {
            0 => self.var(),
            1 => self.literal(),
            2 => {
                self.var();
                self.t("->");
                self.t("items");
            }
            3 => {
                self.t("$this");
                self.t("->");
                self.t("data");
                self.t("[");
                self.t("'k'");
                self.t("]");
            }
            _ => self.call(),
        }
    }

    /// An operand: anything that is not itself an unparenthesized operation.
    fn operand(&mut self) {
        if self.deep() || self.rng.chance(1, 2) {
            self.expr_atom();
        } else {
            self.t("(");
            self.expr();
            self.t(")");
        }
    }

    #[allow(clippy::too_many_lines)]
    fn expr(&mut self) {
        self.depth += 1;
        let choice = if self.deep() { 0 } else { self.rng.below(22) };
        match choice {
            0..=3 => self.expr_atom(),
            4..=6 => {
                self.operand();
                let op = *self.rng.pick(&BINARY);
                self.t(op);
                self.operand();
            }
            7 => {
                self.pick_t(&["!", "-", "~", "@", "(int)", "( string )", "(bool)"]);
                self.operand();
            }
            8 => {
                self.operand();
                self.t("?");
                if self.rng.chance(2, 3) {
                    self.operand();
                }
                self.t(":");
                self.operand();
            }
            9 => {
                self.t("[");
                for i in 0..self.rng.index(4) {
                    if i > 0 {
                        self.t(",");
                    }
                    if self.rng.chance(1, 2) {
                        self.string_key();
                        self.t("=>");
                    }
                    self.expr();
                }
                self.t("]");
            }
            10 => {
                self.pick_t(&["static fn", "fn"]);
                self.params(false);
                self.t("=>");
                self.expr();
            }
            11 => {
                self.t("function");
                self.params(false);
                if self.rng.chance(1, 2) {
                    self.t("use");
                    self.t("(");
                    self.t("&$alpha");
                    self.t(",");
                    self.t("$beta");
                    self.t(")");
                }
                self.return_type();
                self.block();
            }
            12 => {
                self.t("match");
                self.t("(");
                self.expr();
                self.t(")");
                self.t("{");
                self.literal();
                self.t(",");
                self.literal();
                self.t("=>");
                self.expr();
                self.t(",");
                self.t("default");
                self.t("=>");
                self.expr();
                self.t("}");
            }
            13 => {
                self.t("new");
                match self.rng.below(4) {
                    0 => {
                        let class = *self.rng.pick(&CLASSES);
                        self.t(class);
                        self.args();
                    }
                    1 => self.t("static"),
                    2 => {
                        self.t("class");
                        self.args();
                        self.t("{");
                        self.t("public");
                        self.t("$x");
                        self.t(";");
                        self.t("}");
                    }
                    _ => {
                        self.var();
                        self.t("->");
                        self.t("type");
                        self.args();
                    }
                }
            }
            14 => {
                self.var();
                self.t("instanceof");
                let class = *self.rng.pick(&CLASSES);
                self.t(class);
            }
            15 => self.string(),
            16 => {
                self.t("isset");
                self.t("(");
                self.var();
                self.t("[");
                self.t("'a'");
                self.t("]");
                self.t(",");
                self.var();
                self.t(")");
            }
            17 => {
                self.t("empty");
                self.t("(");
                self.var();
                self.t(")");
            }
            18 => {
                let class = *self.rng.pick(&CLASSES);
                self.t(class);
                self.t("::");
                self.pick_t(&["class", "MAX", "$instance", "LIST"]);
            }
            19 => {
                self.var();
                self.pick_t(&["++", "--"]);
            }
            20 => {
                self.t("[");
                self.var();
                self.t(",");
                self.t(",");
                self.var();
                self.t("]");
                self.t("=");
                self.operand();
            }
            _ => {
                self.t("$alpha");
                self.t("=");
                self.t("&");
                self.var();
            }
        }
        self.depth -= 1;
    }

    fn string_key(&mut self) {
        let key = format!("'{}'", self.name());
        self.t(&key);
    }
}
