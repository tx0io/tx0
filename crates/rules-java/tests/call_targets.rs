//! Call targets of Java bodies across the files of a small project.

use std::sync::Arc;

use tx0_ir::{Body, Callee, Inst, Terminator};
use tx0_java_rules::calls::{JavaFile, JavaView, func_key, targets};
use tx0_java_rules::lower::Lowered;
use tx0_project::calls::Targets;
use tx0_project::rule::with_context;
use tx0_project::{DepKey, DepKind, Family, Project, ProjectFile};

fn project(files: &[(&str, &str)]) -> Project {
    let pack = tx0_java_rules::pack();
    let summaries = files
        .iter()
        .map(|(path, text)| ProjectFile {
            path: (*path).into(),
            summary: Arc::new(tx0_rule::summarize(&pack, path, text, true).expect("a summary")),
        })
        .collect();
    Project::new(Family::Java, summaries)
}

fn callee(body: &Body, site: u32) -> String {
    let mut found = String::new();
    let mut visit = |call: &tx0_ir::Call<tx0_ir::Pooled>| {
        if call.site == site {
            found = match call.callee {
                Callee::Static(s) => body.symbol(s).to_owned(),
                Callee::Virtual { selector, .. } => format!(".{}", body.symbol(selector)),
                Callee::Value(_) => "value".to_owned(),
                Callee::Unknown(_) => "unknown".to_owned(),
            };
        }
    };
    for id in body.block_ids() {
        for inst in body.insts_of(id) {
            if let Inst::Call(call) = inst {
                visit(call);
            }
        }
        if let Terminator::Call { call, .. } = &body.block(id).term {
            visit(call);
        }
    }
    found
}

/// The targets of every call of the body `func` (as the lowering names it) in `path`.
fn site_lines(
    project: &Project,
    files: &[(&str, &str)],
    path: &str,
    func: &str,
) -> (Vec<String>, Vec<DepKey>) {
    let text = files.iter().find(|(p, _)| *p == path).expect("the file").1;
    let tree = tx0_java::parse(text.as_bytes());
    let file = JavaFile::new(&tree);
    let index = project.file_of(path).expect("in the project");
    let lowered = Lowered::new(&tree);
    let Some(body) = lowered.bodies.iter().map(|b| &b.body).find(|b| &*b.func.path == func) else {
        let names: Vec<_> = lowered.bodies.iter().map(|b| b.body.func.path.to_string()).collect();
        panic!("no body {func} among {names:?}");
    };
    let _ = func_key(body);
    let (sites, deps) = with_context(project, index, |cx| targets(body, &mut JavaView { cx, file: &file }));
    let lines = sites
        .iter()
        .map(|s| {
            let to = match &s.targets {
                Targets::Unknown => "?".to_owned(),
                Targets::Known(keys) => {
                    keys.iter().map(|k| format!("{}:{}", k.package, k.path)).collect::<Vec<_>>().join(" ")
                }
            };
            format!("{} -> {to}", callee(body, s.site))
        })
        .collect();
    (lines, deps.into_iter().map(|(k, _)| k).collect())
}

const SHAPE: &str = "package geo;

public interface Shape {
    double area();
    default String label() { return \"shape\"; }
}
";

const SHAPES: &str = "package geo;

import java.util.List;

public class Shapes {
    public static class Circle implements Shape {
        public double area() { return 3.0; }
        public String label() { return \"circle\"; }
    }

    public static final class Square implements Shape {
        public double area() { return 1.0; }
    }

    /** Never created: not a candidate. */
    public static class Ghost implements Shape {
        public double area() { return 0.0; }
    }

    public static class Box<T> {
        private T item;
        public T get() { return item; }
    }

    public static Circle circle() { return new Circle(); }
    static Square square() { return new Square(); }
    static <T> Box<T> box() { return new Box<>(); }
}
";

const OPS: &str = "package geo;

public interface Op {
    int apply(int x);
}
";

const MAIN: &str = "package app;

import geo.Op;
import geo.Shape;
import geo.Shapes;
import geo.Shapes.Box;
import geo.Shapes.Circle;

public class Main {
    private int count;

    void run(Shape s, Box<Circle> box, Op op) {
        s.area();
        s.label();
        Circle c = Shapes.circle();
        c.area();
        box.get().area();
        helper();
        tick();
        Shape anon = new Shape() {
            public double area() { return helper(); }
        };
        anon.area();
        Op inc = x -> x + 1;
        inc.apply(2);
        op.apply(3);
        String t = \"x\";
        t.length();
    }

    private int helper() { return count; }

    void tick() { count++; }
}
";

const SUB: &str = "package app;

public class Sub extends Main {
    @Override
    void tick() {}

    static Main make() { return new Sub(); }
}
";

fn files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("src/geo/Shape.java", SHAPE),
        ("src/geo/Shapes.java", SHAPES),
        ("src/geo/Op.java", OPS),
        ("src/app/Main.java", MAIN),
        ("src/app/Sub.java", SUB),
    ]
}

#[test]
fn interfaces_generics_anonymous_classes_and_lambdas() {
    let files = files();
    let project = project(&files);
    let (lines, _) = site_lines(&project, &files, "src/app/Main.java", "Main.run(Shape,Box<Circle>,Op)");
    assert_eq!(
        lines,
        [
            ".area -> app:Main.run(Shape,Box,Op).1.area() geo:Shapes.Circle.area() geo:Shapes.Square.area()",
            // The anonymous class and Square inherit the default method.
            ".label -> geo:Shape.label() geo:Shapes.Circle.label()",
            "Shapes.circle -> geo:Shapes.circle()",
            ".area -> geo:Shapes.Circle.area()",
            ".get -> geo:Shapes.Box.get()",
            ".area -> geo:Shapes.Circle.area()",
            "helper -> app:Main.helper()",
            // No file creates a Main, only a Sub.
            "tick -> app:Sub.tick()",
            "Shape.<init> -> ",
            ".area -> app:Main.run(Shape,Box,Op).1.area()",
            ".apply -> app:Main.run(Shape,Box,Op).lambda1",
            ".apply -> app:Main.run(Shape,Box,Op).lambda1",
            ".length -> java.lang:String.length()",
        ]
    );
}

#[test]
fn creating_a_class_invalidates_only_sites_whose_hierarchy_contains_it() {
    let files = files();
    let before = project(&files);
    let func = "Main.run(Shape,Box<Circle>,Op)";
    let (_, deps) = site_lines(&before, &files, "src/app/Main.java", func);
    let created: Vec<&str> = deps.iter().filter(|d| d.kind == DepKind::Created).map(|d| &*d.name).collect();
    assert!(created.contains(&"geo.Shapes.Ghost"), "{created:?}");

    let mut after_files = files.clone();
    after_files.push((
        "src/geo/Haunt.java",
        "package geo;\n\nclass Haunt {\n    Shape make() { return new Shapes.Ghost(); }\n}\n",
    ));
    let after = project(&after_files);
    let changed = |deps: &[DepKey]| deps.iter().any(|d| before.dep_print(d) != after.dep_print(d));
    assert!(changed(&deps), "a site whose hierarchy contains Ghost is recomputed");
    let (lines, _) = site_lines(&after, &after_files, "src/app/Main.java", func);
    assert!(lines[0].contains("geo:Shapes.Ghost.area()"), "{}", lines[0]);

    // `tick` and `helper` see only Main and Sub.
    let (_, deps) = site_lines(&before, &files, "src/app/Sub.java", "Sub.make()");
    assert!(!changed(&deps), "{deps:?}");
}
