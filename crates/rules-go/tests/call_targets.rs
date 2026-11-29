//! Call targets of Go bodies across the files of a small project.

use std::sync::Arc;

use tx0_go_rules::calls::{GoFile, GoView, func_key, targets};
use tx0_go_rules::lower::Lowered;
use tx0_ir::{Body, Callee, Inst, Terminator};
use tx0_project::calls::Targets;
use tx0_project::rule::with_context;
use tx0_project::{DepKey, DepKind, Family, Project, ProjectFile};

fn project(files: &[(&str, &str)]) -> Project {
    let pack = tx0_go_rules::pack();
    let summaries = files
        .iter()
        .map(|(path, text)| ProjectFile {
            path: (*path).into(),
            summary: Arc::new(tx0_rule::summarize(&pack, path, text, true).expect("a summary")),
        })
        .collect();
    Project::new(Family::Go, summaries)
}

/// How a call site reads in the expectations: the callee as the body names it.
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

/// The targets of every call of the function `func` in `path`, one line per call, and what
/// the targets read.
fn site_lines(
    project: &Project,
    files: &[(&str, &str)],
    path: &str,
    func: &str,
) -> (Vec<String>, Vec<DepKey>) {
    let text = files.iter().find(|(p, _)| *p == path).expect("the file").1;
    let tree = tx0_go::parse(text.as_bytes());
    let file = GoFile::new(&tree, path);
    let index = project.file_of(path).expect("in the project");
    let lowered = Lowered::new(&tree);
    let body = &lowered.bodies.iter().find(|b| &*b.body.func.path == func).expect("the function").body;
    assert_eq!(func_key(path, body).package.as_ref(), path.rsplit_once('/').map_or("", |(d, _)| d));
    let (sites, deps) = with_context(project, index, |cx| targets(body, &mut GoView { cx, file: &file }));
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

const SHAPES: &str = r"package shapes

type Shape interface {
	Area() float64
	Name() string
}

type Named interface{ Name() string }

type Base struct{ name string }

func (b Base) Name() string { return b.name }

type Circle struct {
	Base
	r float64
}

func (c *Circle) Area() float64 { return 3 * c.r * c.r }

type Square struct {
	Base
	s float64
}

func (s Square) Area() float64 { return s.s * s.s }

// Never created anywhere: not a candidate.
type Ghost struct{ Base }

func (Ghost) Area() float64 { return 0 }

func NewCircle(r float64) *Circle { return &Circle{r: r} }

var Default Shape
";

const SQUARES: &str = r"package shapes

func Unit() Square { return Square{s: 1} }
";

const MAIN: &str = r#"package main

import (
	"fmt"

	"example.com/m/shapes"
)

type Wrapper struct {
	inner shapes.Shape
	c     *shapes.Circle
}

func Total[S shapes.Shape](x S) float64 {
	return x.Area()
}

func run(s shapes.Shape, w Wrapper, n shapes.Named) {
	s.Area()
	var c *shapes.Circle = shapes.NewCircle(2)
	c.Area()
	c.Name()
	w.inner.Area()
	w.c.Name()
	n.Name()
	shapes.Unit().Area()
	f := func() { c.Area() }
	f()
	fmt.Println(s)
	_ = shapes.Shape(c)
	shapes.Default.Name()
}
"#;

fn shapes_files() -> Vec<(&'static str, &'static str)> {
    vec![("shapes/shapes.go", SHAPES), ("shapes/squares.go", SQUARES), ("cmd/main.go", MAIN)]
}

#[test]
fn interfaces_embedding_and_generics() {
    let files = shapes_files();
    let project = project(&files);
    let (lines, _) = site_lines(&project, &files, "cmd/main.go", "run");
    assert_eq!(
        lines,
        [
            ".Area -> shapes:Circle.Area shapes:Square.Area",
            "example.com/m/shapes.NewCircle -> shapes:NewCircle",
            ".Area -> shapes:Circle.Area",
            ".Name -> shapes:Base.Name",
            ".Area -> shapes:Circle.Area shapes:Square.Area",
            ".Name -> shapes:Base.Name",
            ".Name -> shapes:Base.Name",
            "example.com/m/shapes.Unit -> shapes:Unit",
            ".Area -> shapes:Square.Area",
            "value -> cmd:run.func1",
            "fmt.Println -> fmt:Println",
            "example.com/m/shapes.Shape -> ",
            ".Name -> shapes:Base.Name",
        ]
    );
    let (lines, _) = site_lines(&project, &files, "cmd/main.go", "Total");
    assert_eq!(lines, [".Area -> shapes:Circle.Area shapes:Square.Area"]);
    let (lines, _) = site_lines(&project, &files, "cmd/main.go", "run.func1");
    assert_eq!(lines, [".Area -> shapes:Circle.Area"]);
}

#[test]
fn creating_a_type_invalidates_only_sites_that_could_reach_it() {
    let files = shapes_files();
    let before = project(&files);
    let (_, deps) = site_lines(&before, &files, "cmd/main.go", "run");
    let created: Vec<&str> = deps.iter().filter(|d| d.kind == DepKind::Created).map(|d| &*d.name).collect();
    assert!(created.contains(&"shapes|Ghost"), "Ghost is a candidate of Shape.Area: {created:?}");

    // A new file creates a Ghost.
    let mut after_files = files.clone();
    after_files.push(("shapes/ghost.go", "package shapes\n\nvar g = Ghost{}\n"));
    let after = project(&after_files);
    let changed = |deps: &[DepKey]| deps.iter().any(|d| before.dep_print(d) != after.dep_print(d));
    assert!(changed(&deps), "a site whose candidates include Ghost is recomputed");
    let (lines_after, _) = site_lines(&after, &after_files, "cmd/main.go", "run");
    assert_eq!(lines_after[0], ".Area -> shapes:Circle.Area shapes:Ghost.Area shapes:Square.Area");

    // A body whose calls never had Ghost as a candidate keeps its targets.
    let (_, deps) = site_lines(&before, &files, "cmd/main.go", "run.func1");
    assert!(!changed(&deps), "a site that cannot reach Ghost is not recomputed: {deps:?}");
}
