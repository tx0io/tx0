//! The translation-unit view of a C++ source file: the file as the compiler sees it, after
//! preprocessing.
//!
//! Where a tree has `compile_commands.json` or `compile_flags.txt`, and `TX0_CPP_UNITS=1`
//! asks for it (see [`environment`] for why it is not made otherwise), [`environment`] gives
//! each `.cc`, `.cpp`, `.cxx` and `.c++` file a second view: its translation unit,
//! preprocessed as C++ with the file's flags (see [`tx0_c_rules::unit`] for where the
//! flags and headers come from, including the libc++ and musl headers that come with tx0
//! for machines without a C++ standard library). Of the unit, the view keeps the tokens
//! that appear in the file itself after expansion, rendered as text; [`expanded`] parses
//! that text with the C++ parser into a second tree, once per file, and maps its nodes
//! back to the file, so that a rule that looks at the expanded tree reports at code in the
//! file, never in a header. A unit whose preprocessing fails is not viewed, and the file is
//! read as written.
//!
//! The path-sensitive rules lower the expanded tree (see [`crate::flow`]). Rules about
//! calls, expressions and declarations run on it whole through [`OnExpanded`]: there, the
//! macros of headers are expanded, the branches of conditional directives the
//! configuration does not take are gone, and code that a macro use or a directive kept
//! from being judged as written can be. Such a rule reports only code written in the file:
//! a finding whose code comes, even in part, from the body of a macro is dropped, since
//! the macro is where it would have to be changed. Labels are placed the same way, and
//! fixes are dropped, since they edit the expanded text.

use std::path::Path;
use std::rc::Rc;

use tx0_c_rules::UnitView;
use tx0_config::RuleInfo;
use tx0_rule::{Context, Environment, ProjectFile, Report, Rule};
use tx0_syntax::{SyntaxNode, SyntaxTree};

/// The environment of the C++ sources of a tree, if it says how they are compiled and
/// the view is asked for with `TX0_CPP_UNITS=1` in the environment.
///
/// Preprocessing a C++ unit reads its standard library's headers, tens of thousands of
/// lines, which costs about ten times what checking the file as written does; on the trees
/// measured so far the view added no finding at the default and recommended tiers. Until
/// it pays for itself, it is not made unless asked for.
#[must_use]
pub fn environment(root: &Path) -> Option<Box<dyn Environment>> {
    if std::env::var_os("TX0_CPP_UNITS").is_none_or(|v| v != "1") {
        return None;
    }
    tx0_c_rules::cpp_environment(root)
}

/// The tree parsed from the expanded text of a file.
#[derive(Debug)]
pub(crate) struct ExpandedTree {
    pub(crate) tree: SyntaxTree,
}

/// The expanded tree of a file and the map back to the file.
#[derive(Debug)]
pub(crate) struct Expanded<'a> {
    parsed: Rc<ExpandedTree>,
    pub(crate) view: &'a UnitView,
}

/// The expanded tree of the file a rule is checking, parsed once for all rules that ask,
/// or `None` if the file has no translation-unit view.
pub(crate) fn expanded<'a>(cx: &Context<'a>) -> Option<Expanded<'a>> {
    let view = UnitView::of(cx)?;
    let parsed = cx.shared(|_| ExpandedTree { tree: tx0_cpp::parse(view.text().as_bytes()) });
    Some(Expanded { parsed, view })
}

impl<'a> Expanded<'a> {
    pub(crate) fn tree(&self) -> &SyntaxTree {
        &self.parsed.tree
    }

    /// Where a node of the expanded tree stands in the file, and whether macro replacement
    /// put any of its tokens in place.
    pub(crate) fn origin(&self, node: SyntaxNode<'_>) -> Option<(u32, u32, bool)> {
        let range = node.text_range();
        self.view.origin_of(range.start, range.end)
    }

    /// Starts a finding at the place in the file of a byte range of the expanded text.
    pub(crate) fn report_range<'c>(
        &self,
        cx: &'c mut Context<'a>,
        start: u32,
        end: u32,
        message: impl Into<String>,
    ) -> Option<Report<'c, 'a>> {
        let (start, end, _) = self.view.origin_of(start, end)?;
        let around = covering(cx.tree().root(), start, end)?;
        let symbol = crate::symbol(around);
        Some(cx.report_span(tx0_diagnostics::Span::new(start, end), symbol, message))
    }

    /// The node of the file's tree around the place in the file of a node of the
    /// expanded tree.
    pub(crate) fn file_node<'t>(&self, file: &'t SyntaxTree, node: SyntaxNode<'_>) -> Option<SyntaxNode<'t>> {
        let (start, end, _) = self.origin(node)?;
        covering(file.root(), start, end)
    }
}

/// The smallest node that contains a byte range.
pub(crate) fn covering(root: SyntaxNode<'_>, start: u32, end: u32) -> Option<SyntaxNode<'_>> {
    tx0_c_rules::unit::covering(root, start, end)
}

/// A rule that checks the expanded tree where the file has a translation-unit view, and
/// the file as written where it has none. See the [module documentation](self).
pub(crate) struct OnExpanded<R>(pub(crate) R);

impl<R: Rule> Rule for OnExpanded<R> {
    fn info(&self) -> &RuleInfo {
        self.0.info()
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(view) = expanded(cx) else {
            self.0.check(cx);
            return;
        };
        let findings = cx.findings_on(view.view.text(), view.tree(), |sub| self.0.check(sub));
        let file = cx.tree();
        for finding in findings {
            if !view.view.written(finding.span.start, finding.span.end) {
                continue;
            }
            let Some((start, end, _)) = view.view.origin_of(finding.span.start, finding.span.end) else {
                continue;
            };
            let Some(around) = covering(file.root(), start, end) else { continue };
            let labels: Vec<_> = finding
                .labels
                .iter()
                .filter(|label| view.view.written(label.span.start, label.span.end))
                .filter_map(|label| {
                    let (start, end, _) = view.view.origin_of(label.span.start, label.span.end)?;
                    Some((covering(file.root(), start, end)?, label.message.clone()))
                })
                .collect();
            let mut report = cx.report_span(
                tx0_diagnostics::Span::new(start, end),
                crate::symbol(around),
                finding.message,
            );
            for (node, message) in labels {
                report = report.label(node, message);
            }
            for note in finding.notes {
                report = report.note(note);
            }
            report.emit();
        }
    }

    fn project_file(&self) -> Option<ProjectFile> {
        self.0.project_file()
    }
}
