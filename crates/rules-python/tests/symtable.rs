//! Name resolution compared with `CPython`'s compiler on real code. Ignored by default; run
//! it with a directory of Python sources, such as the standard library:
//!
//! ```text
//! TX0_PY_CORPUS=/usr/lib/python3.14 cargo test --release --test symtable -- --ignored --nocapture
//! ```
//!
//! For every function, lambda and class, the `symtable` module of `python3` 3.14 or later
//! lists the names that are local to it and those it takes from an enclosing function.
//! The same two sets are computed from [`Scopes`]: the variables of the scope, with those
//! of the comprehensions inside it, which `CPython` inlines, and the names used in it or in
//! a scope nested in it that refer to a variable of an enclosing function. Files `CPython`
//! cannot compile are skipped, and so are files with `from __future__ import annotations`,
//! whose annotations `CPython` does not compile, and files with names that the resolver
//! knowingly takes as written: identifiers outside ASCII, which Python normalizes, and
//! private names spelled in their mangled form.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tx0_python::kind::{
    ANN_ASSIGN_STMT, ARG_LIST, BLOCK, CLASS_DEF, FUNCTION_DEF, GENERATOR_EXPR, IDENT, L_PAREN, LAMBDA_EXPR,
    NAME,
};
use tx0_python_rules::scope::{Scope, ScopeKind, Scopes, Target, Variable};
use tx0_syntax::{SyntaxToken, SyntaxTree};
use tx0_testkit::TempDir;

/// Prints, for each file, one line per function, lambda and class: the file's index, the
/// kind, the line, and the local and free names, sorted.
const ORACLE: &str = r#"
import re, symtable, sys, warnings
warnings.simplefilter("ignore")
if sys.version_info < (3, 14):
    sys.exit(3)
# Names that are written as their mangled form, which this resolver does not unify.
MANGLED = re.compile(rb"\b_[A-Za-z][A-Za-z0-9]*__[A-Za-z]")
def walk(table, rows):
    kind = table.get_type()
    if kind in ("function", "class"):
        names = [s for s in table.get_symbols() if s.get_name()[0] != "." and s.get_name() != "__type_params__"]
        local = sorted(s.get_name() for s in names if s.is_local())
        free = sorted(s.get_name() for s in names if s.is_free() and s.get_name() != "__class__")
        rows.append((kind, table.get_lineno(), local, free))
    for child in table.get_children():
        walk(child, rows)
for index, path in enumerate(open(sys.argv[1], encoding="utf-8").read().splitlines()):
    rows = []
    try:
        source = open(path, "rb").read()
        if b"from __future__ import annotations" in source or MANGLED.search(source):
            raise ValueError
        walk(symtable.symtable(source, path, "exec"), rows)
        if any(not name.isascii() for row in rows for name in row[2] + row[3]):
            raise ValueError
    except (SyntaxError, ValueError, UnicodeDecodeError, RecursionError):
        print(f"{index}\tskip")
        continue
    for kind, line, local, free in rows:
        print(f"{index}\t{kind}\t{line}\t{','.join(local)}\t{','.join(free)}")
"#;

fn python_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() && !path.is_symlink() {
            python_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "py") && path.is_file() {
            out.push(path);
        }
    }
}

/// Whether a scope has a table of its own: list, set and dict comprehensions are inlined
/// into the scope around them, generator expressions are not.
fn has_table(scope: Scope<'_>) -> bool {
    scope.kind != ScopeKind::Comprehension || scope.node.kind() == GENERATOR_EXPR
}

/// The nearest scope that has a table.
fn effective<'a>(scopes: &Scopes<'a>, mut scope: Scope<'a>) -> Scope<'a> {
    while !has_table(scope) {
        scope = scopes.parent(scope).expect("a comprehension is inside a scope");
    }
    scope
}

/// Whether `outer` is `inner` or encloses it.
fn encloses(scopes: &Scopes<'_>, outer: Scope<'_>, inner: Scope<'_>) -> bool {
    std::iter::successors(Some(inner), |s| scopes.parent(*s)).any(|s| s == outer)
}

/// A name as the compiler sees it: a private name, such as `__x`, inside a class is
/// prefixed with the class name.
fn mangled(scopes: &Scopes<'_>, scope: Scope<'_>, name: &[u8]) -> String {
    let text = String::from_utf8_lossy(name).into_owned();
    if !text.starts_with("__") || text.ends_with("__") {
        return text;
    }
    let class =
        std::iter::successors(Some(scope), |s| scopes.parent(*s)).find(|s| s.kind == ScopeKind::Class);
    let Some(class) = class.and_then(|c| c.node.child_token(IDENT)) else { return text };
    let class = String::from_utf8_lossy(class.text()).trim_start_matches('_').to_owned();
    if class.is_empty() { text } else { format!("_{class}{text}") }
}

/// Whether an identifier is in the annotation of an assignment inside a function.
fn local_annotation(scopes: &Scopes<'_>, ident: SyntaxToken<'_>) -> bool {
    ident.parent().ancestors().any(|a| {
        a.kind() == ANN_ASSIGN_STMT
            && a.children().nth(1).is_some_and(|annotation| annotation.token_ids().contains(&ident.id().0))
            && !matches!(scopes.scope_of(a).kind, ScopeKind::Module | ScopeKind::Class)
    })
}

/// The lines this test prints for one file, as the oracle does.
fn describe(index: usize, text: &[u8], tree: &SyntaxTree) -> Vec<String> {
    let scopes = Scopes::new(tree);
    let line = |offset: u32| text[..offset as usize].split(|&b| b == b'\n').count();
    // Every identifier with the scope it is used in and the variable it refers to, if any.
    // Annotations of assignments in functions are never evaluated, so they are left out.
    let uses: Vec<(Scope<'_>, Option<Variable<'_>>, SyntaxToken<'_>)> = tree
        .root()
        .tokens()
        .filter(|t| t.kind() == IDENT && t.text() != b"__class__" && !local_annotation(&scopes, *t))
        .filter_map(|t| match scopes.resolve_token(t) {
            Target::Variable(var) => Some((scopes.scope_of(t.parent()), Some(var), t)),
            _ if t.parent().kind() == NAME => Some((scopes.scope_of(t.parent()), None, t)),
            _ => None,
        })
        .collect();
    let mut owners: Vec<Scope<'_>> = Vec::new();
    for node in tree.root().descendants() {
        let body = match node.kind() {
            k if k == FUNCTION_DEF || k == CLASS_DEF => node.child(BLOCK),
            k if k == LAMBDA_EXPR => node.children().last(),
            k if k == GENERATOR_EXPR => node.first_child(),
            _ => None,
        };
        if let Some(body) = body {
            owners.push(scopes.scope_of(body));
        }
    }
    let mut lines = Vec::new();
    for owner in owners {
        // A comprehension's variable is local to the scope it is inlined into, unless that
        // scope uses the same name for something else.
        let elsewhere: BTreeSet<&[u8]> = uses
            .iter()
            .filter(|(at, var, t)| {
                *at == owner && t.parent().kind() == NAME && var.is_none_or(|v| v.scope != owner)
            })
            .map(|(_, _, t)| t.text())
            .collect();
        let local: BTreeSet<String> = scopes
            .variables()
            .filter(|v| effective(&scopes, v.scope) == owner)
            .filter(|v| v.scope == owner || !elsewhere.contains(v.name))
            .map(|v| mangled(&scopes, v.scope, v.name))
            .collect();
        let free: BTreeSet<String> = uses
            .iter()
            .filter_map(|(at, var, t)| {
                let var = (*var)?;
                let bound = effective(&scopes, var.scope);
                let enclosing =
                    encloses(&scopes, owner, *at) && bound != owner && encloses(&scopes, bound, owner);
                let function_like = !matches!(var.scope.kind, ScopeKind::Class | ScopeKind::Module);
                (enclosing && function_like).then(|| mangled(&scopes, *at, t.text()))
            })
            .filter(|name| owner.kind != ScopeKind::Class || !local.contains(name))
            .collect();
        let start = match owner.node.kind() {
            k if k == FUNCTION_DEF || k == CLASS_DEF => {
                owner.node.child_token(IDENT).expect("a definition has a name").text_range().start
            }
            // A generator expression that is the only argument of a call shares its
            // parentheses, where `CPython` says it starts.
            k if k == GENERATOR_EXPR => {
                let shared = owner.node.child_token(L_PAREN).is_none();
                let parent = owner.node.parent().filter(|p| shared && p.kind() == ARG_LIST);
                parent.unwrap_or(owner.node).text_range().start
            }
            _ => owner.node.text_range().start,
        };
        let kind = if owner.kind == ScopeKind::Class { "class" } else { "function" };
        let join = |names: &BTreeSet<String>| names.iter().cloned().collect::<Vec<_>>().join(",");
        lines.push(format!("{index}\t{kind}\t{}\t{}\t{}", line(start), join(&local), join(&free)));
    }
    lines
}

#[test]
#[ignore = "needs TX0_PY_CORPUS"]
fn agrees_with_symtable() {
    let root = std::env::var_os("TX0_PY_CORPUS").expect("TX0_PY_CORPUS names a directory");
    let mut files = Vec::new();
    python_files(Path::new(&root), &mut files);
    let scratch = TempDir::new();
    let list = scratch.path().join("files.txt");
    let names: Vec<String> = files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    fs::write(&list, names.join("\n")).expect("write the list of files");
    let output = Command::new("python3").arg("-I").arg("-c").arg(ORACLE).arg(&list).output();
    let Some(output) = output.ok().filter(|o| o.status.success()) else {
        println!("skipped: no python3 of version 3.14 or later");
        return;
    };
    let expected = String::from_utf8(output.stdout).expect("the oracle prints UTF-8");
    let mut by_file: Vec<Vec<&str>> = vec![Vec::new(); files.len()];
    for row in expected.lines() {
        let index: usize = row.split('\t').next().and_then(|i| i.parse().ok()).expect("a file index");
        by_file[index].push(row);
    }
    let (mut compared, mut skipped, mut problems) = (0, 0, Vec::new());
    for (index, path) in files.iter().enumerate() {
        if by_file[index].first().is_some_and(|row| row.ends_with("\tskip")) {
            skipped += 1;
            continue;
        }
        let text = fs::read(path).expect("read a source");
        let tree = tx0_python::parse(&text);
        let mut expected: Vec<String> = by_file[index].iter().map(|r| (*r).to_owned()).collect();
        let mut found = describe(index, &text, &tree);
        expected.sort();
        found.sort();
        compared += 1;
        for row in expected.iter().filter(|r| !found.contains(r)) {
            problems.push(format!("{}: CPython {row}", path.display()));
        }
        for row in found.iter().filter(|r| !expected.contains(r)) {
            problems.push(format!("{}: here    {row}", path.display()));
        }
    }
    println!("{compared} files compared, {skipped} skipped, {} differences", problems.len());
    assert!(problems.is_empty(), "{}", problems.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}
