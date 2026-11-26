//! Name resolution on generated programs, against a model of Go's scopes.
//!
//! The generator writes functions with nested blocks, statements with init clauses,
//! function literals, type switches and declarations of every local kind, all drawing on
//! a few names so that they shadow each other, and the builtin `len` among them. While it
//! writes, it keeps the stack of blocks the way the specification describes it and notes
//! what every name it writes must resolve to.

use tx0_go::kind::{NAME, TYPE_NAME};
use tx0_go_rules::scope::{Scopes, Target};
use tx0_testkit::{Gen, check};

const NAMES: [&str; 4] = ["a", "b", "c", "len"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expect {
    /// The declaration with this number.
    Decl(usize),
    Builtin,
    Unknown,
}

#[derive(Default)]
struct Program {
    text: String,
    /// The offset of the declaring identifier of each declaration.
    decls: Vec<usize>,
    /// The offset of every name written, and what it must resolve to.
    uses: Vec<(usize, Expect)>,
    blocks: Vec<Vec<(&'static str, usize)>>,
}

impl Program {
    fn write(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn lookup(&self, name: &str) -> Expect {
        let found = self.blocks.iter().rev().flat_map(|b| b.iter().rev()).find(|(n, _)| *n == name);
        match found {
            Some(&(_, decl)) => Expect::Decl(decl),
            None if name == "len" => Expect::Builtin,
            None => Expect::Unknown,
        }
    }

    /// Writes a name that refers to whatever is visible.
    fn reference(&mut self, g: &mut Gen) {
        let name = *g.pick(&NAMES);
        let expect = self.lookup(name);
        self.uses.push((self.text.len(), expect));
        self.write(name);
    }

    /// Writes the identifier of a new declaration, which is not yet visible.
    fn declaration(&mut self, name: &'static str) -> usize {
        self.decls.push(self.text.len());
        self.write(name);
        self.decls.len() - 1
    }

    /// Writes a declaration that is also a `NAME` node, as on the left of `:=`.
    fn declaring_name(&mut self, name: &'static str) -> usize {
        self.uses.push((self.text.len(), Expect::Decl(self.decls.len())));
        self.declaration(name)
    }

    fn bind(&mut self, name: &'static str, decl: usize) {
        self.blocks.last_mut().expect("a block").push((name, decl));
    }

    fn open(&mut self) {
        self.blocks.push(Vec::new());
    }

    fn close(&mut self) {
        self.blocks.pop();
    }

    /// `a, b := b, len`: names already declared in the block are reused.
    fn short_var_decl(&mut self, g: &mut Gen) {
        let mut names: Vec<&'static str> = g.vec(1..=3, |g| *g.pick(&NAMES));
        names.sort_unstable();
        names.dedup();
        let mut declared = Vec::new();
        for (i, name) in names.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            let same_block = self.blocks.last().expect("a block").iter().rev().find(|(n, _)| n == name);
            match same_block {
                Some(&(_, decl)) => {
                    self.uses.push((self.text.len(), Expect::Decl(decl)));
                    self.write(name);
                }
                None => declared.push((*name, self.declaring_name(name))),
            }
        }
        self.write(" := ");
        for i in 0..names.len() {
            if i > 0 {
                self.write(", ");
            }
            self.reference(g);
        }
        for (name, decl) in declared {
            self.bind(name, decl);
        }
    }

    fn call(&mut self, g: &mut Gen) {
        self.write("use(");
        self.reference(g);
        self.write(")");
    }

    fn body(&mut self, g: &mut Gen) {
        for _ in 0..g.below(4) {
            // An unindented `func` would start the next top-level declaration.
            self.write("\t");
            self.statement(g);
            self.write("\n");
        }
    }

    fn block(&mut self, g: &mut Gen) {
        self.write("{\n");
        self.open();
        g.nested(|g| self.body(g));
        self.close();
        self.write("}");
    }

    fn statement(&mut self, g: &mut Gen) {
        let compound = g.branch();
        match (compound, g.below(5)) {
            (false, 0) => self.call(g),
            (false, 1) => self.short_var_decl(g),
            (false, 2) => {
                let name = *g.pick(&NAMES);
                self.write(if g.bool() { "var " } else { "const " });
                let decl = self.declaration(name);
                self.write(" = ");
                self.reference(g);
                self.bind(name, decl);
            }
            (false, 3) => {
                let name = *g.pick(&NAMES);
                self.write("type ");
                let decl = self.declaration(name);
                self.bind(name, decl);
                self.write(" []");
                self.reference(g);
            }
            (false, _) => {
                self.write("_ = ");
                self.reference(g);
            }
            (true, 0) => self.block(g),
            (true, 1) => {
                self.write("if ");
                self.open();
                if g.bool() {
                    self.short_var_decl(g);
                    self.write("; ");
                }
                self.call(g);
                self.write(" ");
                self.block(g);
                if g.bool() {
                    self.write(" else ");
                    self.block(g);
                }
                self.close();
            }
            (true, 2) => {
                self.write("for ");
                self.open();
                if g.bool() {
                    self.short_var_decl(g);
                    self.write("; ");
                    self.call(g);
                    self.write("; ");
                    self.call(g);
                } else {
                    let name = *g.pick(&NAMES);
                    let decl = self.declaring_name(name);
                    self.write(" := range ");
                    self.reference(g);
                    self.bind(name, decl);
                }
                self.write(" ");
                self.block(g);
                self.close();
            }
            (true, 3) => {
                let name = *g.pick(&NAMES);
                self.write("func(");
                let decl = self.declaration(name);
                self.write(" int) {\n");
                self.open();
                self.bind(name, decl);
                g.nested(|g| self.body(g));
                self.close();
                self.write("}(");
                self.reference(g);
                self.write(")");
            }
            (true, _) => self.switch(g),
        }
    }

    fn switch(&mut self, g: &mut Gen) {
        self.write("switch ");
        self.open();
        let symbol = if g.bool() {
            let name = *g.pick(&NAMES);
            let decl = self.declaring_name(name);
            self.write(" := ");
            self.reference(g);
            self.write(".(type) {\n");
            Some((name, decl))
        } else {
            if g.bool() {
                self.short_var_decl(g);
                self.write("; ");
            }
            self.reference(g);
            self.write(" {\n");
            None
        };
        for i in 0..g.below(3) {
            match (symbol, i) {
                (_, 0) => self.write("default:\n"),
                (Some(_), _) => self.write("case int:\n"),
                (None, _) => {
                    self.write("case ");
                    self.reference(g);
                    self.write(":\n");
                }
            }
            self.open();
            if let Some((name, decl)) = symbol {
                self.bind(name, decl);
            }
            g.nested(|g| self.body(g));
            self.close();
        }
        self.write("}");
        self.close();
    }

    fn random(g: &mut Gen) -> Self {
        let mut p = Program { blocks: vec![Vec::new()], ..Program::default() };
        p.write("package p\n\n");
        // Package-level variables are visible everywhere, so they are bound first and
        // written at the end.
        let globals: Vec<(&'static str, usize)> = NAMES[..3]
            .iter()
            .filter(|_| g.bool())
            .map(|&name| {
                p.decls.push(usize::MAX);
                (name, p.decls.len() - 1)
            })
            .collect();
        for &(name, decl) in &globals {
            p.bind(name, decl);
        }
        for f in 0..g.int_in(1..=3u8) {
            let (param, result) = (*g.pick(&NAMES[..2]), *g.pick(&NAMES[2..]));
            p.write(&format!("func f{f}("));
            let param_decl = p.declaration(param);
            p.write(" int) (");
            let result_decl = p.declaration(result);
            p.write(" int) {\n");
            // Parameters and results share the block of the body.
            p.open();
            p.bind(param, param_decl);
            p.bind(result, result_decl);
            p.body(g);
            p.close();
            p.write("return\n}\n\n");
        }
        for (name, decl) in globals {
            p.write("var ");
            p.decls[decl] = p.text.len();
            p.write(name);
            p.write(" = 0\n");
        }
        p
    }
}

#[test]
fn names_resolve_as_the_model_says() {
    check("names_resolve_as_the_model_says", 2_000, |g| {
        let program = Program::random(g);
        let text = &program.text;
        let tree = tx0_go::parse(text.as_bytes());
        assert!(tree.errors().is_empty(), "{:?}\n{text}", tree.errors());
        let scopes = Scopes::new(&tree);
        for &(offset, expect) in &program.uses {
            let ident = tree.token_at_offset(u32::try_from(offset).expect("small"));
            let parent = ident.parent();
            let found = match parent.kind() {
                k if k == NAME => scopes.resolve(parent),
                k if k == TYPE_NAME => scopes.resolve_type_name(parent),
                _ => panic!("no name at {offset}\n{text}"),
            };
            let found = match found {
                Target::Decl(decl) => format!("{}", decl.name.text_range().start),
                Target::Builtin(name) => name.to_owned(),
                other => format!("{other:?}"),
            };
            let expected = match expect {
                Expect::Decl(decl) => format!("{}", program.decls[decl]),
                Expect::Builtin => "len".to_owned(),
                Expect::Unknown => format!("{:?}", Target::Unknown),
            };
            assert_eq!(found, expected, "`{}` at {offset}\n{text}", String::from_utf8_lossy(ident.text()));
        }
    });
}

/// Damaged programs, with a piece cut out or repeated, still resolve, and every name that
/// resolves to a declaration resolves to one of the same name.
#[test]
fn damaged_programs_resolve() {
    check("damaged_programs_resolve", 1_000, |g| {
        let mut text = Program::random(g).text.into_bytes();
        let start = g.index(text.len());
        let end = start + g.index(text.len() - start + 1);
        if g.bool() {
            text.drain(start..end);
        } else {
            let piece = text[start..end].to_vec();
            text.splice(start..start, piece);
        }
        let tree = tx0_go::parse(&text);
        let scopes = Scopes::new(&tree);
        for name in tree.root().descendants().filter(|n| n.kind() == NAME) {
            if let Target::Decl(decl) = scopes.resolve(name) {
                assert_eq!(decl.name.text(), name.text(), "{}", String::from_utf8_lossy(&text));
            }
        }
    });
}
