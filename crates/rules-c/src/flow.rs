//! The bodies the path-sensitive rules look at, and how they report.
//!
//! A file with a translation-unit view is lowered from its expanded tree, where macros are
//! gone; findings are mapped back to the file through the view. Any other file is lowered
//! as written. [`Flow::of`] gives the bodies of whichever applies, lowered once for all
//! rules of the file.

use std::rc::Rc;

use tx0_ir::{Body, BodyFlags, Span};
use tx0_rule::{Context, Report};
use tx0_syntax::{SyntaxNode, SyntaxTree};

use crate::lower::{ExpandedBodies, Lowered, Options};
use crate::paths::{Event, Paths};
use crate::scope::Scopes;
use crate::unit::{Expanded, covering, expanded};

/// The lowered bodies of a file and the tree they come from.
pub(crate) struct Flow<'a> {
    written: Option<Rc<Lowered>>,
    lowered: Option<Rc<ExpandedBodies>>,
    expanded: Option<Expanded<'a>>,
}

impl<'a> Flow<'a> {
    pub(crate) fn of(cx: &Context<'a>) -> Self {
        match expanded(cx) {
            Some(view) => {
                let noreturn = view.view.noreturn.clone();
                let tree = view.tree();
                let lowered = cx.shared(|_| {
                    let options = Options { expanded: true, noreturn };
                    ExpandedBodies(Lowered::with_scopes(tree, &Scopes::new(tree), &options))
                });
                Self { written: None, lowered: Some(lowered), expanded: Some(view) }
            }
            None => Self { written: Some(Lowered::of(cx)), lowered: None, expanded: None },
        }
    }

    fn lowered(&self) -> &Lowered {
        match (&self.written, &self.lowered) {
            (Some(written), _) => written,
            (None, Some(expanded)) => &expanded.0,
            (None, None) => unreachable!("a flow has bodies"),
        }
    }

    /// The bodies that every analysis may look at: those without constructs the lowering
    /// did not understand.
    pub(crate) fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.lowered().bodies.iter().map(|b| &b.body).filter(|b| !b.flags.contains(BodyFlags::OPAQUE))
    }

    /// The bodies of [`Flow::bodies`] with the `FUNCTION_DEF` node of each in
    /// [`Flow::tree`].
    pub(crate) fn lowered_bodies(&self) -> impl Iterator<Item = (tx0_syntax::NodeId, &Body)> {
        self.lowered()
            .bodies
            .iter()
            .filter(|b| !b.body.flags.contains(BodyFlags::OPAQUE))
            .map(|b| (b.node, &b.body))
    }

    /// Every body with its `FUNCTION_DEF` node, those with constructs the lowering did not
    /// understand included.
    pub(crate) fn all_lowered_bodies(&self) -> impl Iterator<Item = (tx0_syntax::NodeId, &Body)> {
        self.lowered().bodies.iter().map(|b| (b.node, &b.body))
    }

    /// The tree the bodies were lowered from.
    pub(crate) fn tree<'s>(&'s self, cx: &Context<'a>) -> &'s SyntaxTree
    where
        'a: 's,
    {
        match &self.expanded {
            Some(view) => view.tree(),
            None => cx.tree(),
        }
    }

    /// Whether the bodies come from the expanded tree.
    pub(crate) fn is_expanded(&self) -> bool {
        self.expanded.is_some()
    }

    /// The node of the tree of the bodies that a span of a body covers.
    pub(crate) fn node<'s>(&'s self, cx: &Context<'a>, span: Span) -> Option<SyntaxNode<'s>>
    where
        'a: 's,
    {
        covering(self.tree(cx).root(), span.start, span.end)
    }

    /// The place in the file of a span of a body, with the symbol around it, or `None`
    /// if the span is not in the file.
    pub(crate) fn file_span(&self, cx: &Context<'a>, span: Span) -> Option<(Span, String)> {
        let (start, end) = match &self.expanded {
            Some(view) => {
                let (start, end, _) = view.origin_of(span.start, span.end)?;
                (start, end)
            }
            None => (span.start, span.end),
        };
        let node = covering(cx.tree().root(), start, end)?;
        Some((Span { start, end }, crate::symbol(node)))
    }

    /// Starts a finding at a span of a body, in the file.
    pub(crate) fn report<'c>(
        &self,
        cx: &'c mut Context<'a>,
        span: Span,
        message: impl Into<String>,
    ) -> Option<Report<'c, 'a>> {
        if let Some(view) = &self.expanded {
            view.report_range(cx, span.start, span.end, message)
        } else {
            let node = covering(cx.tree().root(), span.start, span.end)?;
            let symbol = crate::symbol(node);
            Some(cx.report_span(tx0_diagnostics::Span::new(span.start, span.end), symbol, message))
        }
    }

    /// What the path-sensitive rules report in the bodies of [`Flow::bodies`], found once
    /// for all rules of the file. Bodies whose analysis does not finish within its limits
    /// give nothing.
    pub(crate) fn events(&self, cx: &Context<'a>) -> Rc<Events> {
        cx.shared(|_| {
            let mut out = Vec::new();
            for body in self.bodies().filter(|b| crate::paths::worth_solving(b)) {
                if let Some(results) = Paths::solve(body) {
                    out.extend(Paths::from_parts(body, results).events(body));
                }
            }
            Events(out)
        })
    }

    /// Whether a span of a body is in the function `main`, whose allocations the end of the
    /// program releases.
    pub(crate) fn in_main(&self, cx: &Context<'a>, span: Span) -> bool {
        self.lowered().bodies.iter().any(|b| {
            &*b.body.func.path == "main" && b.body.span.start <= span.start && span.end <= b.body.span.end
        }) && crate::rules::has_extension(cx.path(), "c")
    }

    /// Whether the function around a span of a body, in the file as written, has a
    /// statement that may leave it in a way the syntax does not show: a name standing alone
    /// as a statement, as `Py_RETURN_NONE;` does, or a call of a function that neither the
    /// file nor the C library declares, which may be a macro that returns or jumps, or a
    /// function that does not return. Rules that judge paths by where they end leave such
    /// functions alone. With the translation-unit view, nothing is uncertain this way.
    pub(crate) fn uncertain(&self, cx: &Context<'a>, scopes: &Scopes<'_>, span: Span) -> bool {
        if self.is_expanded() {
            return false;
        }
        let Some(lowered) = self
            .lowered()
            .bodies
            .iter()
            .find(|b| b.body.span.start <= span.start && span.end <= b.body.span.end)
        else {
            return true;
        };
        cx.tree().node(lowered.node).descendants().any(|n| {
            if n.kind() == tx0_c::kind::EXPR_STMT {
                return n.first_child().is_some_and(|e| e.kind() == tx0_c::kind::NAME_REF);
            }
            crate::syntax::Call::of(n).is_some_and(|call| {
                let name = call.name();
                !crate::rules::known_function(scopes, name)
                    && !std::str::from_utf8(name).is_ok_and(crate::paths::models)
            })
        })
    }

    /// Reports a finding at a span of a body, with a label at another span if given, and a
    /// note.
    pub(crate) fn emit(
        &self,
        cx: &mut Context<'a>,
        span: Span,
        message: String,
        label: Option<(Span, &str)>,
        note: &str,
    ) {
        let file = cx.tree();
        let label = label.and_then(|(at, text)| Some((self.file_node(file, at)?, text)));
        let Some(mut report) = self.report(cx, span, message) else { return };
        if let Some((node, text)) = label {
            report = report.label(node, text);
        }
        if !note.is_empty() {
            report = report.note(note);
        }
        report.emit();
    }

    /// The node of the file's own tree at a span of a body, for labels.
    pub(crate) fn file_node(&self, file: &'a SyntaxTree, span: Span) -> Option<SyntaxNode<'a>> {
        match &self.expanded {
            Some(view) => {
                let node = covering(view.tree().root(), span.start, span.end)?;
                view.file_node(file, node)
            }
            None => covering(file.root(), span.start, span.end),
        }
    }
}

/// What the path-sensitive rules report in a file.
pub(crate) struct Events(pub(crate) Vec<Event>);
