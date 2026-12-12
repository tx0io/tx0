use std::sync::Arc;

use tx0_testkit::{Gen, check};

use crate::summary::{ExportKind, MemberKind, NewMember, RefKind, SuperKind, TypeKind, flag};
use crate::{Builder, Family, NONE, Outcome, Project, ProjectFile, Resolved, Summary};

fn java(module: &str, build: impl FnOnce(&mut Builder)) -> Summary {
    let mut b = Builder::new(Family::Java, module, "");
    build(&mut b);
    b.finish()
}

fn file(path: &str, summary: Summary) -> ProjectFile {
    ProjectFile { path: path.into(), summary: Arc::new(summary) }
}

fn class(b: &mut Builder, name: &str, outer: u32, supers: &[(&str, SuperKind)]) -> u32 {
    let a = b.anchor(0, 1, name);
    let t = b.type_decl(name, outer, TypeKind::Class, flag::PUBLIC, a);
    for (s, k) in supers {
        b.supertype(t, s, *k);
    }
    t
}

fn method(b: &mut Builder, ty: u32, name: &str, params: &[&str]) {
    let a = b.anchor(0, 1, name);
    b.member(
        ty,
        &NewMember {
            name,
            kind: MemberKind::Method,
            flags: flag::PUBLIC,
            ty: "void",
            params: params.iter().map(|p| (*p).to_owned()).collect(),
            anchor: a,
            generic: "",
        },
    );
}

fn random_summary(g: &mut Gen) -> Summary {
    let names = ["a", "B", "c.D", "", "élan", "x.y.Z", "default", "*"];
    let mut b = Builder::new(Family::Java, g.pick(&names), "line one\nline two\n");
    for _ in 0..g.int_in(0usize..=4) {
        let anchor = b.anchor(g.int_in(0u32..=20), g.int_in(0u32..=20), g.pick(&names));
        let outer = if b.type_count() > 0 && g.bool() { 0 } else { NONE };
        let t = b.type_decl(g.pick(&names), outer, TypeKind::Interface, g.int(), anchor);
        for _ in 0..g.int_in(0usize..=2) {
            b.supertype(t, g.pick(&names), SuperKind::Implements);
        }
        for _ in 0..g.int_in(0usize..=3) {
            let params = g.vec(0..=2, |g| (*g.pick(&names)).to_owned());
            b.member(
                t,
                &NewMember {
                    name: g.pick(&names),
                    kind: MemberKind::Field,
                    flags: g.int(),
                    ty: "",
                    params,
                    anchor,
                    generic: "",
                },
            );
        }
    }
    for _ in 0..g.int_in(0usize..=3) {
        b.import(g.pick(&names), g.pick(&names), g.pick(&names), g.int(), 0);
        b.export(g.pick(&names), g.pick(&names), g.pick(&names), ExportKind::Reexport, g.int(), 0);
        b.reference(RefKind::Call, NONE, g.pick(&names), g.pick(&names), g.int(), 0);
        let interface = g.vec(0..=6, Gen::int::<u8>);
        let local = g.vec(0..=3, Gen::int::<u8>);
        b.flow(g.pick(&names), &interface, &local);
    }
    b.finish()
}

#[test]
fn summaries_survive_encoding() {
    check("summaries_survive_encoding", 300, |g| {
        let s = random_summary(g);
        let bytes = s.encode();
        assert_eq!(Summary::decode(&bytes).as_ref(), Some(&s));
        assert_eq!(Summary::print_of(&bytes), Some(s.print()));
        // Damaged bytes decode to nothing or to something, but never panic.
        let cut = g.index(bytes.len());
        let _ = Summary::decode(&bytes[..cut]);
        let mut flipped = bytes.clone();
        let at = g.index(flipped.len());
        flipped[at] ^= 0x5a;
        let _ = Summary::decode(&flipped);
    });
}

#[test]
fn positions_do_not_change_fingerprints() {
    let before = java("p", |b| {
        let t = class(b, "A", NONE, &[]);
        method(b, t, "run", &[]);
    });
    let mut builder = Builder::new(Family::Java, "p", "\n\n\nmoved down\n");
    let class_anchor = builder.anchor(30, 31, "A");
    let ty = builder.type_decl("A", NONE, TypeKind::Class, flag::PUBLIC, class_anchor);
    let method_anchor = builder.anchor(40, 43, "run");
    builder.member(
        ty,
        &NewMember {
            name: "run",
            kind: MemberKind::Method,
            flags: flag::PUBLIC,
            ty: "void",
            params: vec![],
            anchor: method_anchor,
            generic: "",
        },
    );
    let after = builder.finish();
    assert_eq!(before.interface_print(), after.interface_print());
    assert_eq!(before.print(), after.print());
    assert_ne!(before.anchors, after.anchors);
}

#[test]
fn type_names_resolve_by_scope_imports_and_package() {
    let base = java("lib", |b| {
        let t = class(b, "Base", NONE, &[]);
        class(b, "Inner", t, &[]);
    });
    let user = java("app", |b| {
        b.import("lib.Base", "Base", "Base", 0, 0);
        b.import("java.util", "*", "*", flag::ON_DEMAND, 0);
        let t = class(b, "User", NONE, &[("Base", SuperKind::Extends)]);
        class(b, "Nested", t, &[("Inner", SuperKind::Extends)]);
    });
    let sibling = java("app", |b| {
        class(b, "Sibling", NONE, &[("User", SuperKind::Extends), ("Cloneable", SuperKind::Implements)]);
    });
    let project = Project::new(
        Family::Java,
        vec![file("app/User.java", user), file("lib/Base.java", base), file("app/Sibling.java", sibling)],
    );
    let user = project.file_of("app/User.java").unwrap();
    let base = project.file_of("lib/Base.java").unwrap();
    let sibling = project.file_of("app/Sibling.java").unwrap();
    let user_t = crate::TypeId { file: user, decl: 0 };
    let base_t = crate::TypeId { file: base, decl: 0 };
    assert_eq!(project.supertypes(user_t), &[Resolved::Type(base_t)]);
    // `Inner` is a member type `User` inherits from `Base`.
    let nested = crate::TypeId { file: user, decl: 1 };
    assert_eq!(project.supertypes(nested), &[Resolved::Type(crate::TypeId { file: base, decl: 1 })]);
    let sib = crate::TypeId { file: sibling, decl: 0 };
    assert_eq!(
        project.supertypes(sib),
        &[Resolved::Type(user_t), Resolved::External("java.lang.Cloneable".into())]
    );
    assert_eq!(project.subtypes(base_t), &[user_t]);
    assert_eq!(project.resolve(user, NONE, "List"), Resolved::Unknown);
    assert_eq!(project.resolve(user, NONE, "java.util.List"), Resolved::External("java.util.List".into()));
    assert_eq!(
        project.resolve(user, NONE, "lib.Base.Inner"),
        Resolved::Type(crate::TypeId { file: base, decl: 1 })
    );
}

#[test]
fn duplicate_types_resolve_only_within_one_source_root() {
    let copy = || {
        java("p", |b| {
            class(b, "Dup", NONE, &[]);
        })
    };
    let user = || {
        java("p", |b| {
            class(b, "User", NONE, &[("Dup", SuperKind::Extends)]);
        })
    };
    let project = Project::new(
        Family::Java,
        vec![
            file("one/p/Dup.java", copy()),
            file("two/p/Dup.java", copy()),
            file("one/p/User.java", user()),
            file("three/p/User.java", user()),
        ],
    );
    let near = project.file_of("one/p/User.java").unwrap();
    let far = project.file_of("three/p/User.java").unwrap();
    let dup = project.file_of("one/p/Dup.java").unwrap();
    assert_eq!(
        project.supertypes(crate::TypeId { file: near, decl: 0 }),
        &[Resolved::Type(crate::TypeId { file: dup, decl: 0 })]
    );
    assert_eq!(project.supertypes(crate::TypeId { file: far, decl: 0 }), &[Resolved::Unknown]);
}

#[test]
fn a_private_member_type_hides_what_its_class_inherits() {
    let map = java("lib", |b| {
        let t = b.type_decl("Map", NONE, TypeKind::Interface, flag::PUBLIC, 0);
        b.type_decl("Entry", t, TypeKind::Interface, flag::PUBLIC, 0);
    });
    let weak = java("lib", |b| {
        let t = class(b, "Weak", NONE, &[("Map", SuperKind::Implements)]);
        b.type_decl("Entry", t, TypeKind::Class, flag::PRIVATE | flag::STATIC, 0);
    });
    let outer = java("app", |b| {
        let t = class(b, "Outer", NONE, &[]);
        class(b, "Entry", t, &[]);
        class(b, "Inner", t, &[("lib.Weak", SuperKind::Extends)]);
    });
    let project = Project::new(
        Family::Java,
        vec![file("lib/Map.java", map), file("lib/Weak.java", weak), file("app/Outer.java", outer)],
    );
    let app = project.file_of("app/Outer.java").unwrap();
    assert_eq!(project.resolve(app, 2, "Entry"), Resolved::Type(crate::TypeId { file: app, decl: 1 }));
}

#[test]
fn the_unnamed_package_is_one_per_source_root() {
    let helper = || {
        java("", |b| {
            class(b, "Helper", NONE, &[]);
        })
    };
    let user = java("", |b| {
        class(b, "User", NONE, &[("Helper", SuperKind::Extends)]);
    });
    let project = Project::new(
        Family::Java,
        vec![file("a/Helper.java", helper()), file("b/Helper.java", helper()), file("b/User.java", user)],
    );
    let user = project.file_of("b/User.java").unwrap();
    let helper = project.file_of("b/Helper.java").unwrap();
    assert_eq!(
        project.supertypes(crate::TypeId { file: user, decl: 0 }),
        &[Resolved::Type(crate::TypeId { file: helper, decl: 0 })]
    );
}

fn ecma(path: &str, build: impl FnOnce(&mut Builder)) -> ProjectFile {
    let mut b = Builder::new(Family::Ecma, path, "");
    build(&mut b);
    file(path, b.finish())
}

#[test]
fn modules_resolve_export_and_cycle() {
    let project = Project::new(
        Family::Ecma,
        vec![
            ecma("src/a.ts", |b| {
                b.import("./b.js", "b", "b", 0, 0);
                b.export("a", "a", "", ExportKind::Local, 0, 0);
            }),
            ecma("src/b.ts", |b| {
                b.import("./c", "*", "c", 0, 0);
                b.export("", "", "./c", ExportKind::ReexportAll, 0, 0);
                b.export("b", "b", "", ExportKind::Local, 0, 0);
            }),
            ecma("src/c/index.ts", |b| {
                b.import("../a", "a", "a", 0, 0);
                b.export("c", "c", "", ExportKind::Local, 0, 0);
                b.export("default", "x", "", ExportKind::Local, 0, 0);
            }),
            ecma("src/d.js", |b| {
                b.import("./a", "a", "a", flag::TYPE_ONLY, 0);
                b.import("lib/d", "*", "d", 0, 0);
            }),
        ],
    );
    let a = project.file_of("src/a.ts").unwrap();
    let b = project.file_of("src/b.ts").unwrap();
    let c = project.file_of("src/c/index.ts").unwrap();
    let d = project.file_of("src/d.js").unwrap();
    assert_eq!(project.import_targets(a, 0), &[b]);
    assert_eq!(project.import_targets(b, 0), &[c]);
    let exports = project.exports(b);
    assert!(!exports.open);
    assert_eq!(exports.names.iter().map(|n| &**n).collect::<Vec<_>>(), ["b", "c"]);
    // A script without exports may assign them to `module.exports`.
    assert!(project.exports(d).open);
    assert_eq!(project.cycle(a), Some(&[a, b, c][..]));
    assert_eq!(project.cycle(d), None);
    assert_eq!(project.import_path(b, a), Some(vec![b, c, a]));
    assert!(project.possibly_aliased(d));
    assert!(!project.possibly_aliased(a));
}

#[test]
fn outcomes_survive_encoding() {
    let outcome = Outcome {
        deps: vec![(
            crate::DepKey {
                kind: crate::DepKind::Supers,
                path: "a/B.java".into(),
                index: 3,
                name: "x".into(),
            },
            tx0_fingerprint::Fingerprint::of_bytes("t", b"x"),
        )],
        findings: vec![crate::Pending {
            rule: "tx0/java:r".into(),
            anchor: 7,
            message: "m".into(),
            notes: vec!["n".into(), "ö".into()],
            labels: vec![(3, "here".into())],
            by_code: true,
        }],
        work: 1 << 40,
    };
    assert_eq!(Outcome::decode(&outcome.encode()), Some(outcome));
    assert_eq!(Outcome::decode(b"tx0o"), None);
    assert_eq!(Outcome::decode(b"tx0x"), None);
}

#[test]
fn flow_records_are_found_by_key_and_their_interface_is_a_dependency() {
    let with = |interface: &[u8], local: &[u8]| {
        let mut b = Builder::new(Family::Go, "p", "");
        b.flow("a|F", interface, local);
        b.finish()
    };
    let caller = with(&[], &[]);
    let project = |callee: Summary| {
        Project::new(Family::Go, vec![file("a/f.go", callee), file("b/g.go", caller.clone())])
    };
    let before = project(with(&[1, 2], &[3]));
    assert_eq!(before.flows("a|F"), &[(0, 0), (1, 0)]);
    let key =
        crate::DepKey { kind: crate::DepKind::Flows, path: "b/g.go".into(), index: 0, name: "a|F".into() };
    let print = |p: &Project| crate::rule::dep_print(p, &key);
    // A new local part keeps the dependency, a new interface changes it.
    assert_eq!(print(&before), print(&project(with(&[1, 2], &[9]))));
    assert_ne!(print(&before), print(&project(with(&[1, 3], &[3]))));
    assert_ne!(before.summary(0).print(), project(with(&[1, 2], &[9])).summary(0).print());
}

struct Fails;

impl crate::ProjectRule for Fails {
    fn check_project(&self, cx: &mut crate::ProjectContext<'_>) {
        cx.report(0, "found before the failure").emit();
        panic!("the rule fails");
    }
}

struct Finds;

impl crate::ProjectRule for Finds {
    fn check_project(&self, cx: &mut crate::ProjectContext<'_>) {
        cx.report(0, "found").emit();
    }
}

#[test]
fn a_rule_that_fails_loses_only_its_own_findings() {
    use tx0_config::{Level, RuleInfo, Tier};
    let summary = java("p", |b| {
        class(b, "A", NONE, &[]);
    });
    let project = Project::new(Family::Java, vec![file("A.java", summary.clone())]);
    let fails = RuleInfo::new("java", "fails", Tier::Default, Level::Warning, &[], "");
    let finds = RuleInfo::new("java", "finds", Tier::Default, Level::Warning, &[], "");
    let params = std::collections::BTreeMap::new();
    let rules: Vec<crate::Configured<'_>> = vec![(&Fails, &fails, &params), (&Finds, &finds, &params)];
    let outcome = crate::check_file(&project, 0, &rules);
    let rules: Vec<&str> = outcome.findings.iter().map(|f| f.rule.as_str()).collect();
    assert_eq!(rules, ["tx0/core:internal", "tx0/java:finds"]);
    let message = &outcome.findings[0].message;
    assert!(
        message.starts_with("tx0/java:fails failed on this file") && message.contains("(the rule fails)"),
        "{message}"
    );
    let rendered = crate::render(&summary, "A.java", &outcome, |_| Some(tx0_diagnostics::Severity::Warning));
    assert_eq!(rendered.len(), 2);
    assert_eq!(rendered[0].0.span, tx0_diagnostics::Span::new(0, 0));
}

/// Flow findings outside any symbol, as on a PHP page, with the same rule and message in
/// two files: the code at the anchor tells their identities apart. A finding inside a
/// symbol, or of a rule that does not ask for it, keeps the identity of the rule, the
/// symbol and the message.
#[test]
fn findings_outside_symbols_differ_by_their_code() {
    use crate::summary::Builder;
    const RULE: &str = "tx0/php:request-value-in-page";
    const MESSAGE: &str = "input reaches an HTML response through `echo`";
    let page = |text: &str, at: &str, symbol: &str, by_code: bool| {
        let mut b = Builder::new(Family::Php, "", text);
        let start = u32::try_from(text.find(at).expect("anchor text")).expect("small");
        let end = start + u32::try_from(at.len()).expect("small");
        let anchor = b.anchor(start, end, symbol);
        let summary = b.finish();
        let outcome = crate::Outcome {
            findings: vec![crate::Pending {
                rule: RULE.into(),
                anchor,
                message: MESSAGE.into(),
                notes: Vec::new(),
                labels: Vec::new(),
                by_code,
            }],
            ..crate::Outcome::default()
        };
        let rendered =
            crate::render(&summary, "a.php", &outcome, |_| Some(tx0_diagnostics::Severity::Warning));
        rendered[0].0.identity
    };
    let a = page("<?php\nshow($_GET['a']);\n", "show($_GET['a'])", "", true);
    let b = page("<?php\n$x = $_POST['n'];\nshow(trim($x));\n", "show(trim($x))", "", true);
    assert_ne!(a, b);
    // The same code elsewhere, indented otherwise, keeps its identity.
    assert_eq!(a, page("<?php\n\nif (true) {\n    show($_GET['a']);\n}\n", "show($_GET['a'])", "", true));
    // Inside a symbol, or for a rule that does not count the code, nothing changes.
    let before = tx0_diagnostics::identity(RULE, "f", MESSAGE, 0);
    let inside = page("<?php\nfunction f() { show($_GET['a']); }\n", "show($_GET['a'])", "f", true);
    assert_eq!(inside, before);
    let plain = page("<?php\nshow($_GET['a']);\n", "show($_GET['a'])", "", false);
    assert_eq!(plain, tx0_diagnostics::identity(RULE, "", MESSAGE, 0));
    assert_eq!(plain, page("<?php\nshow(trim($x));\n", "show(trim($x))", "", false));
}
