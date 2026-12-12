//! What rules and language packs implement, and what they are given to work with.
//!
//! A [`LanguagePack`] knows how to parse files of one language and which rules it brings. A
//! [`Rule`] looks at one file through a [`Context`] and reports what it finds. Everything
//! that makes a finding trustworthy over time is done here rather than in each rule: the
//! identity that survives edits, the order of findings, and the suppressions written in
//! comments.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::rc::Rc;
use std::sync::OnceLock;

pub mod backtracking;
pub mod comments;
mod dispatch;
mod names;
mod symbols;
pub mod testing;
mod text_filter;
pub mod vendored;

pub use comments::CommentSyntax;
pub use dispatch::{Plan, Triggers};
pub use names::NameIndex;
pub use symbols::SymbolPath;
pub use text_filter::TextFilter;

use tx0_config::{Effective, Level, ParamValue, RuleInfo};
use tx0_diagnostics::suppress::{self, Comment, Date, Directive, Problem};
use tx0_diagnostics::{
    Applicability, Edit, Finding, Fix, IdentityParts, Label, LineIndex, Severity, Span, identity,
};
use tx0_fingerprint::Fingerprint;
use tx0_project::{ProjectRule, Summary};
use tx0_syntax::{Language, NodeId, SyntaxKind, SyntaxNode, SyntaxTree, TriviaClass};

/// A check that looks at one file at a time.
pub trait Rule: Send + Sync {
    fn info(&self) -> &RuleInfo;

    /// Reports findings through `cx`. A rule must depend only on what `cx` gives it, so
    /// that its findings can be cached by the fingerprints of its inputs.
    fn check(&self, cx: &mut Context<'_>);

    /// A rule that needs the declarations of other files runs in a second phase, after the
    /// summaries of all files exist, and gives itself here; its `check` then does nothing.
    /// See [`tx0_project`].
    fn project(&self) -> Option<&dyn ProjectRule> {
        None
    }

    /// What has to be in a file for the rule to find anything in it. A rule is not run on
    /// files without it, so that a file pays only for the rules that can find something in
    /// it. By default a rule runs on every file.
    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS
    }

    /// The project file whose fact the rule reads through [`Context::project`], if any.
    fn project_file(&self) -> Option<ProjectFile> {
        None
    }

    /// Whether the rule reads the flow records of summaries. Summaries record the flows of
    /// their functions only in a check where such a rule is enabled, since finding them
    /// costs a lowering and an analysis of every function.
    fn reads_flows(&self) -> bool {
        false
    }

    /// The rule as its own type, for rules of a family that recognize each other among the
    /// rules of an analysis, as with [`Context::skip_later`]. A rule that wraps another
    /// gives the inner one's.
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }
}

/// A file in the directory of the checked file, or in one above it, whose content changes
/// what a rule finds, such as Go's `go.mod`, which says for which language version a
/// package is written. The checker finds the nearest such file and gives the rule the fact
/// read from it. Only the fact is part of the cache key, so other edits of the file do not
/// make the files below it be checked again.
#[derive(Clone, Copy, Debug)]
pub struct ProjectFile {
    /// The names the file may have, such as `go.mod`, or `pom.xml` and `build.gradle` for
    /// a build file. The nearest directory with any of them counts, and in it the first name
    /// that is there. For a project file that inherits, a name that ends in `/` is a
    /// directory, whose source files are read together as one file, and a name such as
    /// `*.csproj` stands for the files of the directory with that ending, read together.
    pub names: &'static [&'static str],
    /// Reads the fact the rule needs from the content of the file.
    pub fact: fn(&str) -> String,
    /// Whether a file whose fact is empty leaves the question open. The files of all names
    /// in a directory are read together; if their fact is empty, the fact is read from them
    /// followed by the files of the directory above, and so on up to the root, so that the
    /// nearest settings come first. Without it the nearest file decides alone. A build file
    /// of a module that takes its settings, or the value of a property, from a parent build
    /// file inherits them. A fact that ends in `?` is tentative: the files above are read
    /// with it as for an empty one, and if none of them settles it, it counts without the
    /// `?`.
    pub inherit: bool,
}

/// The paths a file imports, as written in it, such as `net/http` for Go.
pub type Imports = fn(&SyntaxTree) -> Vec<Vec<u8>>;

/// Extracts the summary of a file for the second phase. It is given a context like a rule's,
/// so that it can share the facts the rules of the first phase computed for the file, such
/// as what its names refer to; it must not report anything.
pub type Summarize = fn(&Context<'_>) -> Summary;

/// Parsing and the rules of one language.
pub struct LanguagePack {
    pub language: &'static Language,
    /// File name extensions, without the dot. An entry that starts with an uppercase letter
    /// is also a file name, which the pack takes alone, in any case, or followed by a dot and
    /// anything, such as `Dockerfile` for `Dockerfile`, `dockerfile` and `Dockerfile.prod`.
    /// The entry [`FIRST_LINE`] also takes files whose name has no extension, that no other
    /// pack handles and whose text the pack [`recognizes`](LanguagePack::recognizes), as
    /// scripts that name their interpreter in a first line `#!`.
    pub extensions: &'static [&'static str],
    pub parse: fn(&[u8]) -> SyntaxTree,
    /// The path of the symbol that encloses a node, such as `Server.ServeHTTP`. It is part of
    /// a finding's identity, so it should not change when unrelated code changes.
    pub symbol: fn(SyntaxNode<'_>) -> String,
    /// The same symbol as a path of names, when `symbol` is [`SymbolPath::of`] of it: the
    /// findings of a file then share the walks up the tree to their symbols.
    pub symbol_path: Option<SymbolPath>,
    /// How the language writes comments, for reading and writing suppressions.
    pub comments: CommentSyntax,
    /// Paths the language's own tools leave alone, such as Go's `testdata` directories.
    pub skips: fn(&str) -> bool,
    /// Whether a path holds tests by the conventions of the language, such as Go's
    /// `_test.go` files. Rules that do not apply to tests ask [`Context::in_test_file`].
    pub tests: fn(&str) -> bool,
    /// Whether a file says it was generated. Its findings could not be fixed where they are,
    /// so generated files are not checked.
    pub generated: fn(&str) -> bool,
    /// The paths a file imports, for rules whose [`Triggers`] name imports, or `None` if the
    /// pack cannot tell, in which case such rules run on every file.
    pub imports: Option<Imports>,
    pub rules: Rules,
    /// Extracts what the file declares for the rules of the second phase, if the pack has
    /// any.
    pub summarize: Option<Summarize>,
    /// Whether the text of a file is evidently in the pack's language, for files whose
    /// extension the pack shares with others, as C and C++ share `.h`. Such a file goes to
    /// the pack that recognizes its text; only when none does, to the pack with the most
    /// files of its own in the tree. For a pack with the extension [`FIRST_LINE`], it is
    /// also asked about files without an extension, and given only their start.
    pub recognizes: Option<fn(&[u8]) -> bool>,
    /// Whether a file holds the syntax of a template language, such as Helm's `{{ }}`, which
    /// keeps the rules that read the structure of the file from running on it. Such files
    /// are named in a note, since their silence does not mean they were checked.
    pub templated: Option<fn(&SyntaxTree) -> bool>,
}

/// The rules of a pack or overlay. Most runs check files of a few languages, so the rules
/// of a pack can be made the first time they are asked for rather than when the pack is.
pub struct Rules {
    make: fn() -> Vec<Box<dyn Rule>>,
    made: OnceLock<Vec<Box<dyn Rule>>>,
}

impl Rules {
    /// Rules that `make` makes the first time they are asked for.
    #[must_use]
    pub const fn lazy(make: fn() -> Vec<Box<dyn Rule>>) -> Self {
        Self { make, made: OnceLock::new() }
    }

    /// Whether the rules have been made.
    #[must_use]
    pub fn are_made(&self) -> bool {
        self.made.get().is_some()
    }
}

impl From<Vec<Box<dyn Rule>>> for Rules {
    fn from(rules: Vec<Box<dyn Rule>>) -> Self {
        Self { make: Vec::new, made: OnceLock::from(rules) }
    }
}

impl std::ops::Deref for Rules {
    type Target = [Box<dyn Rule>];

    fn deref(&self) -> &[Box<dyn Rule>] {
        self.made.get_or_init(self.make)
    }
}

impl<'a> IntoIterator for &'a Rules {
    type Item = &'a Box<dyn Rule>;
    type IntoIter = std::slice::Iter<'a, Box<dyn Rule>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl std::fmt::Debug for Rules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.made.get() {
            Some(rules) => write!(f, "{} rules", rules.len()),
            None => f.write_str("rules not made yet"),
        }
    }
}

impl std::fmt::Debug for LanguagePack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LanguagePack")
            .field("language", &self.language.name)
            .field("rules", &self.rules.len())
            .finish_non_exhaustive()
    }
}

/// The entry of [`LanguagePack::extensions`] that takes files without an extension by their
/// first line (see [`LanguagePack::takes_by_first_line`]).
pub const FIRST_LINE: &str = "#!";

/// How much of the start of a file [`LanguagePack::recognizes`] is given for a file without
/// an extension: enough for its first line `#!`.
pub const FIRST_LINE_BYTES: usize = 256;

impl LanguagePack {
    /// Whether the pack may take the file at `path`, which no pack handles by its name, by
    /// its first line: its name has no extension, the pack has the extension [`FIRST_LINE`]
    /// and a way to recognize its text, and does not leave the path alone.
    #[must_use]
    pub fn takes_by_first_line(&self, path: &str) -> bool {
        let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
        !name.contains('.')
            && !name.is_empty()
            && self.recognizes.is_some()
            && self.extensions.contains(&FIRST_LINE)
            && !(self.skips)(path)
            && !vendored::documentation_output(path)
    }

    #[must_use]
    pub fn handles(&self, path: &str) -> bool {
        let by_extension = path.rsplit_once('.').is_some_and(|(_, ext)| self.extensions.contains(&ext));
        (by_extension || self.handles_name(path))
            && !(self.skips)(path)
            && !vendored::documentation_output(path)
    }

    /// Whether the file name of `path` is one of the extensions that are file names.
    fn handles_name(&self, path: &str) -> bool {
        let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
        self.extensions.iter().filter(|e| e.starts_with(|c: char| c.is_ascii_uppercase())).any(|e| {
            name.eq_ignore_ascii_case(e) || name.strip_prefix(e).is_some_and(|rest| rest.starts_with('.'))
        })
    }
}

/// Rules that look at files whatever their language, such as the ones that find credentials
/// written into any text file.
///
/// An overlay runs on every file it handles besides the file's language pack, if any. On a
/// file of a language pack its rules run in the same analysis as the pack's: on the text
/// already read and the tree already parsed, with the pack's comments for suppressions, and
/// under one cache entry. Files no language pack handles are read with the overlay's
/// `plain` pack, whose tree gives positions and suppression comments.
pub struct Overlay {
    /// The name of the overlay, part of the cache key of every file it checks.
    pub name: &'static str,
    /// Raised when the overlay changes what its rules see, which the versions of the rules
    /// do not cover.
    pub version: u32,
    /// Whether the overlay checks the file at a path. Binary files and files that hold
    /// nothing anyone wrote, such as lock files, are best left out here: a file only an
    /// overlay handles is read for it alone.
    pub handles: fn(&str) -> bool,
    /// The largest file, in bytes, that the overlay reads when no language pack does, such
    /// as data files and generated documents that no one writes by hand.
    pub largest: u64,
    /// Reads the files no language pack handles. Its own rules are not run.
    pub plain: LanguagePack,
    pub rules: Rules,
}

impl std::fmt::Debug for Overlay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Overlay")
            .field("name", &self.name)
            .field("rules", &self.rules.len())
            .finish_non_exhaustive()
    }
}

/// What a pack knows of the files of a tree beyond their text, such as the translation unit
/// a C file is compiled in, with its headers and flags. One is made for each check of a tree
/// and shared by the threads that check its files.
pub trait Environment: Send + Sync {
    /// Whether [`Environment::view`] may give a view of the file, so that the text of files it
    /// does not cover is read only when the cache does not hold their analysis.
    fn covers(&self, path: &str) -> bool;

    /// The view of a file that its rules are given besides its text, or `None` if they see
    /// only the text. The view's fingerprint becomes part of the file's cache key, so it must
    /// cover everything the view was made from other than the text.
    fn view(&self, path: &str, text: &str) -> Option<View>;

    /// What a person reading the details of a check should know about the environment, such
    /// as headers that came with tx0 because the machine has none. Read after the check.
    fn notes(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Makes the [`Environment`] of a tree from its root, or `None` if the tree has nothing
/// for the pack to use.
pub type EnvironmentFor = fn(&Path) -> Option<Box<dyn Environment>>;

/// What an [`Environment`] adds to the analysis of one file.
pub struct View {
    /// Everything the view depends on besides the file's text.
    pub fingerprint: Fingerprint,
    /// What the rules get from [`Context::view`]; only the pack that made it knows its type.
    pub data: Box<dyn Any + Send>,
}

impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View").field("fingerprint", &self.fingerprint).finish_non_exhaustive()
    }
}

/// What a rule sees while it checks one file.
pub struct Context<'a> {
    path: &'a str,
    text: &'a str,
    tree: &'a SyntaxTree,
    pack: &'a LanguagePack,
    rule: &'a RuleInfo,
    severity: Severity,
    params: &'a BTreeMap<String, ParamValue>,
    findings: Vec<Finding>,
    /// Findings so far by the rule, symbol and normalized snippet of their identity.
    occurrences: BTreeMap<Fingerprint, u32>,
    /// Findings not kept past [`MAX_FINDINGS_PER_RULE`].
    dropped: usize,
    facts: &'a Facts,
    /// The rules of this analysis of the file.
    rules: &'a [(&'a dyn Rule, &'a Effective)],
    /// The position of the running rule in `rules`.
    at: usize,
    project: Option<&'a str>,
    view: Option<&'a (dyn Any + Send)>,
    /// Whether a summary made with this context records flows.
    flows: bool,
}

/// Facts about one file that several rules need, such as what its names refer to. Each is
/// computed by the first rule that asks for it and shared with the others.
#[derive(Default)]
struct Facts {
    computed: RefCell<Vec<(TypeId, Rc<dyn Any>)>>,
    /// The position of the fact asked for last. Rules in a row often ask for the same one,
    /// such as the hundreds of rules of an overlay that share one scan of the file.
    last: Cell<usize>,
    /// The positions of the rules that are not to run on the file, one bit each; empty
    /// while no rule skipped any.
    skipped: RefCell<Vec<u64>>,
}

impl Facts {
    fn is_skipped(&self, at: usize) -> bool {
        self.skipped.borrow().get(at / 64).is_some_and(|w| w & (1 << (at % 64)) != 0)
    }
}

/// The facts of another tree of a file, see [`Context::findings_on`], with the address of
/// the tree they belong to.
struct OtherTree {
    tree: usize,
    facts: Facts,
}

impl Facts {
    fn get_or_make<'t, T: 'static>(
        &self,
        tree: &'t SyntaxTree,
        make: impl FnOnce(&'t SyntaxTree) -> T,
    ) -> Rc<T> {
        let id = TypeId::of::<T>();
        let known = {
            let computed = self.computed.borrow();
            let last = self.last.get();
            let at = if computed.get(last).is_some_and(|(t, _)| *t == id) {
                Some(last)
            } else {
                computed.iter().position(|(t, _)| *t == id)
            };
            at.map(|at| {
                self.last.set(at);
                Rc::clone(&computed[at].1)
            })
        };
        // Facts are stored under their own type, so the cast succeeds.
        if let Some(fact) = known.and_then(|f| f.downcast::<T>().ok()) {
            return fact;
        }
        let fact = Rc::new(make(tree));
        let mut computed = self.computed.borrow_mut();
        computed.push((id, Rc::clone(&fact) as Rc<dyn Any>));
        self.last.set(computed.len() - 1);
        fact
    }
}

impl std::fmt::Debug for Context<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("path", &self.path)
            .field("rule", &self.rule.id)
            .finish_non_exhaustive()
    }
}

impl<'a> Context<'a> {
    #[must_use]
    pub fn path(&self) -> &'a str {
        self.path
    }

    #[must_use]
    pub fn text(&self) -> &'a str {
        self.text
    }

    #[must_use]
    pub fn tree(&self) -> &'a SyntaxTree {
        self.tree
    }

    /// The fact of the rule's [`ProjectFile`] for the checked file, or `None` when the rule
    /// declares none or no such file is found.
    #[must_use]
    pub fn project(&self) -> Option<&'a str> {
        self.project
    }

    /// What the pack's [`Environment`] knows of the file besides its text, if anything.
    #[must_use]
    pub fn view(&self) -> Option<&'a (dyn Any + Send)> {
        self.view
    }

    /// Whether the checked file holds tests, by the conventions of its language.
    #[must_use]
    pub fn in_test_file(&self) -> bool {
        (self.pack.tests)(self.path)
    }

    /// The symbol around a node, as the pack names it for findings.
    #[must_use]
    pub fn symbol(&self, node: SyntaxNode<'_>) -> String {
        match &self.pack.symbol_path {
            Some(path) if std::ptr::eq(node.tree(), self.tree) => {
                self.shared(|_| symbols::Symbols::default()).of(path, node)
            }
            _ => (self.pack.symbol)(node),
        }
    }

    /// The source text of a node.
    #[must_use]
    pub fn text_of(&self, node: SyntaxNode<'_>) -> &'a str {
        let range = node.text_range();
        self.text.get(range.start as usize..range.end as usize).unwrap_or("")
    }

    /// The source text of a node on one line, each run of whitespace made one space, as
    /// messages quote code.
    #[must_use]
    pub fn one_line(&self, node: SyntaxNode<'_>) -> String {
        self.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The nodes of any of `kinds`, in text order.
    #[must_use]
    pub fn nodes_of_kinds(&self, kinds: &[SyntaxKind]) -> Vec<SyntaxNode<'a>> {
        let mut nodes: Vec<SyntaxNode<'a>> = kinds.iter().flat_map(|&k| self.nodes_of(k)).collect();
        if kinds.len() > 1 {
            nodes.sort_unstable_by_key(|n| n.id().0);
        }
        nodes
    }

    /// The nodes of one kind, in text order. The first call in a file sorts all nodes by kind
    /// once; after that, a rule pays only for the nodes it asks for, however many rules there
    /// are and however large the file is.
    #[must_use]
    pub fn nodes_of(&self, kind: SyntaxKind) -> NodesOf<'a> {
        let index = self.shared(KindIndex::new);
        let (start, end) = index.range(kind);
        NodesOf { tree: self.tree, index, next: start, end }
    }

    /// Whether the text of the file contains `needle`, the usual first test of a rule that
    /// skips files which do not mention what it looks for. One [`TextFilter`] of the file
    /// answers most such questions without a scan of the text.
    #[must_use]
    pub fn text_has(&self, needle: &str) -> bool {
        let text = self.text;
        self.shared(|_| TextFilter::new(text.as_bytes())).contains(text, needle)
    }

    /// The rules that run in this analysis of the file, for rules that share work among
    /// them through [`Context::shared`] and need do only the part of it that runs.
    pub fn running(&self) -> impl Iterator<Item = &'a RuleInfo> + use<'a> {
        self.rules.iter().filter(|(_, e)| e.level != Level::Off).map(|(r, _)| r.info())
    }

    /// Whether the summary of the file records the flows of its functions: some rule that
    /// reads them is enabled in this check (see [`Rule::reads_flows`]).
    #[must_use]
    pub fn wants_flows(&self) -> bool {
        self.flows
    }

    /// The rules of this analysis of the file, with their configuration.
    #[must_use]
    pub fn rules(&self) -> &'a [(&'a dyn Rule, &'a Effective)] {
        self.rules
    }

    /// The running rule and the rules after it in this analysis of the file. The rules
    /// before it have run already.
    #[must_use]
    pub fn rules_from_here(&self) -> &'a [(&'a dyn Rule, &'a Effective)] {
        &self.rules[self.at.min(self.rules.len())..]
    }

    /// Spares the rules after this one for which `skip` says yes their run on this file,
    /// for a family of rules whose first member finds out what the others would find. A
    /// skipped rule must have found nothing.
    pub fn skip_later(&self, skip: impl Fn(&dyn Rule) -> bool) {
        let mut skipped = self.facts.skipped.borrow_mut();
        for (at, (rule, _)) in self.rules.iter().enumerate().skip(self.at + 1) {
            if skip(*rule) {
                if skipped.len() <= at / 64 {
                    skipped.resize(self.rules.len().div_ceil(64), 0);
                }
                skipped[at / 64] |= 1 << (at % 64);
            }
        }
    }

    /// A fact about the file, computed by `make` the first time any rule asks for a fact of
    /// this type. `make` must depend only on the tree, on the [`Context::view`] and on the
    /// rules that are [`Context::running`].
    pub fn shared<T: 'static>(&self, make: impl FnOnce(&'a SyntaxTree) -> T) -> Rc<T> {
        self.facts.get_or_make(self.tree, make)
    }

    /// An integer parameter of the rule, as configured or by default.
    ///
    /// # Panics
    ///
    /// If the rule declares no integer parameter of that name, which is a bug in the rule.
    #[must_use]
    pub fn integer(&self, name: &str) -> i64 {
        match self.params.get(name) {
            Some(ParamValue::Integer(n)) => *n,
            _ => panic!("rule {} has no integer parameter `{name}`", self.rule.id),
        }
    }

    /// A string parameter of the rule, as configured or by default.
    ///
    /// # Panics
    ///
    /// If the rule declares no string parameter of that name, which is a bug in the rule.
    #[must_use]
    pub fn string(&self, name: &str) -> &'a str {
        match self.params.get(name) {
            Some(ParamValue::String(s)) => s,
            _ => panic!("rule {} has no string parameter `{name}`", self.rule.id),
        }
    }

    /// A list parameter of the rule, as configured or by default.
    ///
    /// # Panics
    ///
    /// If the rule declares no list parameter of that name, which is a bug in the rule.
    #[must_use]
    pub fn list(&self, name: &str) -> &'a [String] {
        match self.params.get(name) {
            Some(ParamValue::List(items)) => items,
            _ => panic!("rule {} has no list parameter `{name}`", self.rule.id),
        }
    }

    /// Starts a finding at a node. It is added when [`Report::emit`] is called.
    pub fn report(&mut self, node: SyntaxNode<'_>, message: impl Into<String>) -> Report<'_, 'a> {
        let range = node.text_range();
        let symbol = self.symbol(node);
        self.report_span(Span::new(range.start, range.end), symbol, message)
    }

    /// Runs `check` on another tree of the same file, such as the file's text after macro
    /// expansion, and returns what it found there. Rules that run on the same other tree
    /// share its facts, as rules on the file share the file's; the first tree a file is
    /// given this way is the one whose facts are kept. The findings' spans and labels are of
    /// the other text: the caller places each in the file, or drops it, and reports it with
    /// [`Context::report_span`].
    pub fn findings_on(
        &self,
        text: &str,
        tree: &SyntaxTree,
        check: impl FnOnce(&mut Context<'_>),
    ) -> Vec<Finding> {
        let facts =
            self.shared(|_| OtherTree { tree: std::ptr::from_ref(tree) as usize, facts: Facts::default() });
        let fresh;
        let facts = if facts.tree == std::ptr::from_ref(tree) as usize {
            &facts.facts
        } else {
            fresh = Facts::default();
            &fresh
        };
        let mut cx = Context {
            path: self.path,
            text,
            tree,
            pack: self.pack,
            rule: self.rule,
            severity: self.severity,
            params: self.params,
            findings: Vec::new(),
            occurrences: BTreeMap::new(),
            dropped: 0,
            facts,
            rules: self.rules,
            at: self.at,
            project: self.project,
            view: None,
            flows: self.flows,
        };
        check(&mut cx);
        cx.findings
    }

    /// Starts a finding at a span, with the enclosing symbol given by the caller.
    pub fn report_span(&mut self, span: Span, symbol: String, message: impl Into<String>) -> Report<'_, 'a> {
        Report {
            cx: self,
            span,
            symbol,
            message: message.into(),
            labels: Vec::new(),
            notes: Vec::new(),
            fix: None,
            identity_text: None,
        }
    }
}

/// A finding being built.
#[must_use = "a report is added only by `emit`"]
pub struct Report<'c, 'a> {
    cx: &'c mut Context<'a>,
    span: Span,
    symbol: String,
    message: String,
    labels: Vec<Label>,
    notes: Vec<String>,
    fix: Option<Fix>,
    identity_text: Option<String>,
}

impl std::fmt::Debug for Report<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Report")
            .field("span", &self.span)
            .field("message", &self.message)
            .finish_non_exhaustive()
    }
}

impl Report<'_, '_> {
    pub fn label(mut self, node: SyntaxNode<'_>, message: impl Into<String>) -> Self {
        let range = node.text_range();
        self.labels.push(Label { span: Span::new(range.start, range.end), message: message.into() });
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn fix(
        mut self,
        applicability: Applicability,
        description: impl Into<String>,
        edits: Vec<Edit>,
    ) -> Self {
        self.fix = Some(Fix { description: description.into(), applicability, edits });
        self
    }

    /// Takes `text` in place of the reported code for the finding's identity. A rule whose
    /// span covers a secret gives a text without it, since an identity is printed and a hash
    /// of a short secret can be reversed by trying candidates.
    pub fn identity_text(mut self, text: impl Into<String>) -> Self {
        self.identity_text = Some(text.into());
        self
    }

    pub fn emit(self) {
        let cx = self.cx;
        if cx.findings.len() >= MAX_FINDINGS_PER_RULE {
            cx.dropped += 1;
            return;
        }
        let snippet = match &self.identity_text {
            Some(text) => text.as_str(),
            None => cx.text.get(self.span.start as usize..self.span.end as usize).unwrap_or(""),
        };
        let parts = IdentityParts::new(&cx.rule.id, &self.symbol, snippet);
        let occurrence = cx.occurrences.entry(parts.key()).or_insert(0);
        let id = parts.identity(*occurrence);
        *occurrence += 1;
        cx.findings.push(Finding {
            rule: cx.rule.id.clone(),
            severity: cx.severity,
            path: cx.path.to_owned(),
            span: self.span,
            message: self.message,
            labels: self.labels,
            notes: self.notes,
            fix: self.fix,
            identity: id,
        });
    }
}

/// What the rules found in one file, before suppressions are applied. This is what can be
/// cached: it depends only on the file, the pack and the rules, not on the date.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Analysis {
    pub findings: Vec<Finding>,
    /// The zero-based line of each finding.
    pub lines: Vec<u32>,
    /// For findings inside a token over several lines, the index of the finding and the
    /// line the token starts on, by index: a suppression of that line covers them too.
    pub starts: Vec<(u32, u32)>,
    pub directives: Vec<Directive>,
    /// Suppression comments that could not be read, or give no reason.
    pub problems: Vec<Problem>,
    pub syntax_errors: usize,
    /// The line and columns of every offset the findings, the suppression comments and their
    /// problems point at, sorted by offset. Kept with the analysis, so that reporting a cached
    /// analysis needs no text.
    pub positions: Vec<(u32, tx0_diagnostics::Position)>,
    /// The file was not checked because most of it could not be parsed: the percent of its
    /// lines that hold syntax errors (see [`unparsable`]).
    pub unparsable: Option<u8>,
    /// The file was not checked because it is a minified script or style sheet (see
    /// [`vendored::minified`]).
    pub minified: bool,
    /// The file holds template syntax, and the rules that read its structure did not run
    /// (see [`LanguagePack::templated`]).
    pub templated: bool,
}

/// The analysis of a file that is left out whole for what it holds, before it is parsed:
/// minified output, which is said, or a generated file, which is not.
fn left_out(pack: &LanguagePack, path: &str, text: &str) -> Option<Analysis> {
    if vendored::minified(path, text) {
        return Some(Analysis { minified: true, ..Analysis::default() });
    }
    (pack.generated)(text).then(Analysis::default)
}

/// Lines of a file with syntax errors, in percent of its lines that hold anything, above
/// which the file is taken to be in another language or no language at all, such as a log
/// with the extension of a script, and is not checked: rules on a parse that is mostly
/// errors find only noise. `TX0_UNPARSABLE_PERCENT` overrides it.
pub const UNPARSABLE_PERCENT: u8 = 50;

fn unparsable_percent() -> u8 {
    static LIMIT: OnceLock<u8> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        std::env::var("TX0_UNPARSABLE_PERCENT")
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok())
            .filter(|p| *p <= 100)
            .unwrap_or(UNPARSABLE_PERCENT)
    })
}

/// The percent of the lines of `text` that hold something and are touched by a node of
/// `tree` that the parser could not place (an error node), if it is above
/// [`UNPARSABLE_PERCENT`]. Errors the parser reports in code it did place, such as a legacy
/// octal literal, do not count: the code is still in the language.
#[must_use]
pub fn unparsable(tree: &SyntaxTree, text: &str) -> Option<u8> {
    if tree.errors().is_empty() {
        return None;
    }
    let bytes = text.as_bytes();
    let starts: Vec<u32> = std::iter::once(0)
        .chain(
            bytes
                .iter()
                .enumerate()
                .filter(|(_, b)| **b == b'\n')
                .map(|(i, _)| u32::try_from(i + 1).unwrap_or(u32::MAX)),
        )
        .collect();
    let line_of = |offset: u32| starts.partition_point(|&s| s <= offset).saturating_sub(1);
    let mut touched = vec![false; starts.len()];
    let mut mark = |start: u32, end: u32| {
        let (first, last) = (line_of(start), line_of(end.saturating_sub(1).max(start)));
        for t in &mut touched[first..=last] {
            *t = true;
        }
    };
    for node in tree.root().descendants().filter(|n| n.kind() == tx0_syntax::SyntaxKind::ERROR) {
        let range = node.text_range();
        mark(range.start, range.end);
    }
    let mut filled = 0usize;
    let mut erroneous = 0usize;
    for (i, &start) in starts.iter().enumerate() {
        let end = starts.get(i + 1).map_or(bytes.len(), |&s| s as usize);
        if bytes[start as usize..end].iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        filled += 1;
        erroneous += usize::from(touched[i]);
    }
    let percent = u8::try_from(erroneous * 100 / filled.max(1)).unwrap_or(100);
    (percent > unparsable_percent()).then_some(percent)
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileReport {
    pub findings: Vec<Finding>,
    pub suppressed: usize,
    /// Problems with suppression comments, already in the form of findings.
    pub problems: Vec<Finding>,
    /// The file has syntax errors; findings may be incomplete.
    pub syntax_errors: usize,
}

pub use tx0_diagnostics::INTERNAL_RULE;

/// Whether a path lies in a directory of tests or test data by its name: `test`, `tests`,
/// `testing`, `testdata`, `__tests__`, `fixture`, `fixtures` or `__fixtures__`. For
/// languages whose files are configuration rather than code, such as YAML or Terraform,
/// these hold the inputs of tests, often invalid on purpose.
#[must_use]
pub fn in_test_directory(path: &str) -> bool {
    let mut parts = path.split('/');
    parts.next_back();
    parts.any(|dir| {
        matches!(
            dir,
            "test" | "tests" | "testing" | "testdata" | "__tests__" | "fixture" | "fixtures" | "__fixtures__"
        )
    })
}

/// The finding that says `what` (such as ``rule `tx0/go:x` ``) failed on the file `path`,
/// with the message of the panic, so that a failure is reported rather than taking the
/// whole check down or passing unnoticed.
#[must_use]
pub fn failure(path: &str, what: &str, payload: &(dyn Any + Send)) -> Finding {
    let reason = tx0_diagnostics::panic_text(payload);
    Finding {
        rule: INTERNAL_RULE.to_owned(),
        severity: Severity::Warning,
        path: path.to_owned(),
        span: Span::new(0, 0),
        message: tx0_diagnostics::failure_message(what, &reason),
        labels: Vec::new(),
        notes: Vec::new(),
        fix: None,
        identity: identity(INTERNAL_RULE, what, "", 0),
    }
}

/// The most findings one rule keeps in one file. Generated files can hold millions of the
/// same mistake; past this, a rule's findings in the file are counted, and one finding says
/// how many were not reported.
pub const MAX_FINDINGS_PER_RULE: usize = 10_000;

/// The finding that says that `rule` found `dropped` more findings in the file than it
/// keeps.
fn too_many(path: &str, rule: &str, dropped: usize) -> Finding {
    let what = format!("rule `{rule}`");
    Finding {
        rule: INTERNAL_RULE.to_owned(),
        severity: Severity::Warning,
        path: path.to_owned(),
        span: Span::new(0, 0),
        message: format!(
            "{what} found more than {MAX_FINDINGS_PER_RULE} findings in this file; {dropped} more are not reported"
        ),
        labels: Vec::new(),
        notes: Vec::new(),
        fix: None,
        identity: identity(INTERNAL_RULE, &what, "too many findings", 0),
    }
}

/// The rule id under which problems with suppression comments are reported.
pub const SUPPRESSION_RULE: &str = "tx0/core:suppression";

/// Parses a file and runs the given rules on it, without project facts.
#[must_use]
pub fn analyze(pack: &LanguagePack, rules: &[(&dyn Rule, &Effective)], path: &str, text: &str) -> Analysis {
    analyze_in(pack, rules, path, text, &[])
}

/// Parses a file and runs the given rules on it. `projects` holds, in the order of the
/// rules, the fact of each rule's [`ProjectFile`] for this file; missing entries are
/// `None`.
#[must_use]
pub fn analyze_in(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
    projects: &[Option<String>],
) -> Analysis {
    analyze_with_view(pack, rules, path, text, projects, None)
}

/// [`analyze_in`] with the view an [`Environment`] gives of the file.
#[must_use]
pub fn analyze_with_view(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
    projects: &[Option<String>],
    view: Option<&View>,
) -> Analysis {
    analyze_planned(pack, rules, &Plan::new(rules), path, text, projects, view)
}

/// [`analyze_with_view`] with the [`Plan`] of the rules, made once for many files.
#[must_use]
pub fn analyze_planned(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    plan: &Plan,
    path: &str,
    text: &str,
    projects: &[Option<String>],
    view: Option<&View>,
) -> Analysis {
    if let Some(analysis) = left_out(pack, path, text) {
        return analysis;
    }
    let tree = (pack.parse)(text.as_bytes());
    analyze_tree(pack, rules, plan, path, text, &tree, projects, view, None).0
}

/// What [`analyze_measured`] gives for a file.
#[derive(Debug, Default)]
pub struct Analyzed {
    pub analysis: Analysis,
    /// The measures of the file, if asked for; generated files have none.
    pub measures: Option<tx0_metrics::FileMeasures>,
    /// The summary for the second phase, if asked for and the pack extracts summaries.
    pub summary: Option<Summary>,
}

/// [`analyze_with_view`], with, from the same syntax tree, the measures of the file if
/// `with_measures` and its summary for the second phase if `with_summary`, with the flows
/// of its functions if `flows`. Generated files have neither.
#[must_use]
#[allow(clippy::too_many_arguments, reason = "everything one analysis of a file depends on")]
pub fn analyze_measured(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
    projects: &[Option<String>],
    view: Option<&View>,
    with_measures: bool,
    with_summary: bool,
    flows: bool,
) -> Analyzed {
    analyze_planned_measured(
        pack,
        rules,
        &Plan::new(rules),
        path,
        text,
        projects,
        view,
        with_measures,
        with_summary,
        flows,
    )
}

/// [`analyze_measured`] with the [`Plan`] of the rules, made once for many files.
#[must_use]
#[allow(clippy::too_many_arguments, reason = "everything one analysis of a file depends on")]
pub fn analyze_planned_measured(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    plan: &Plan,
    path: &str,
    text: &str,
    projects: &[Option<String>],
    view: Option<&View>,
    with_measures: bool,
    with_summary: bool,
    flows: bool,
) -> Analyzed {
    if let Some(analysis) = left_out(pack, path, text) {
        return Analyzed { analysis, ..Analyzed::default() };
    }
    let tree = (pack.parse)(text.as_bytes());
    // A file that is mostly syntax errors is not measured either: it is not in the language.
    let measures = (with_measures && unparsable(&tree, text).is_none())
        .then(|| tx0_metrics::measure(&tree, &pack.symbol));
    let summary = with_summary.then_some(flows);
    let (analysis, summary) = analyze_tree(pack, rules, plan, path, text, &tree, projects, view, summary);
    Analyzed { analysis, measures, summary }
}

/// [`analyze`], and the summary of the file for the second phase from the same tree and the
/// facts the rules computed, with flows, if the pack extracts summaries. A generated file
/// has neither findings nor a summary.
#[must_use]
pub fn analyze_and_summarize(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
) -> (Analysis, Option<Summary>) {
    if let Some(analysis) = left_out(pack, path, text) {
        return (analysis, None);
    }
    let tree = (pack.parse)(text.as_bytes());
    analyze_tree(pack, rules, &Plan::new(rules), path, text, &tree, &[], None, Some(true))
}

/// Only the summary of a file, for when its analysis is cached and its summary is not; with
/// the flows of its functions if `flows`.
#[must_use]
pub fn summarize(pack: &LanguagePack, path: &str, text: &str, flows: bool) -> Option<Summary> {
    pack.summarize?;
    if left_out(pack, path, text).is_some() {
        return None;
    }
    let tree = (pack.parse)(text.as_bytes());
    let facts = Facts::default();
    summary_of(pack, path, text, &tree, &facts, flows)
}

fn summary_of(
    pack: &LanguagePack,
    path: &str,
    text: &str,
    tree: &SyntaxTree,
    facts: &Facts,
    flows: bool,
) -> Option<Summary> {
    static INFO: std::sync::OnceLock<RuleInfo> = std::sync::OnceLock::new();
    let summarize = pack.summarize?;
    let info = INFO.get_or_init(|| RuleInfo {
        id: "tx0/core:summary".to_owned(),
        tier: tx0_config::Tier::Strict,
        level: Level::Off,
        tags: Vec::new(),
        params: Vec::new(),
        summary: String::new(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    });
    let params = BTreeMap::new();
    let cx = Context {
        path,
        text,
        tree,
        pack,
        rule: info,
        severity: Severity::Note,
        params: &params,
        findings: Vec::new(),
        occurrences: BTreeMap::new(),
        dropped: 0,
        facts,
        rules: &[],
        at: 0,
        project: None,
        view: None,
        flows,
    };
    Some(summarize(&cx))
}

#[allow(clippy::too_many_arguments, reason = "everything one analysis of a file depends on")]
fn analyze_tree(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    plan: &Plan,
    path: &str,
    text: &str,
    tree: &SyntaxTree,
    projects: &[Option<String>],
    view: Option<&View>,
    summary: Option<bool>,
) -> (Analysis, Option<Summary>) {
    assert_eq!(plan.len(), rules.len(), "a plan is made for the rules it runs");
    if let Some(percent) = unparsable(tree, text) {
        let analysis =
            Analysis { syntax_errors: tree.errors().len(), unparsable: Some(percent), ..Analysis::default() };
        return (analysis, None);
    }
    let facts = Facts::default();
    let kinds = plan.waits_for_kinds().then(|| facts.get_or_make(tree, KindIndex::new));
    let mut findings = Vec::new();
    for at in plan.select(tree, text, kinds.as_deref(), pack.imports) {
        let i = at as usize;
        let (rule, effective) = rules[i];
        let Some(severity) = plan.severity(i) else { continue };
        if facts.is_skipped(i) || rule.project().is_some() {
            continue;
        }
        let mut cx = Context {
            path,
            text,
            tree,
            pack,
            rule: rule.info(),
            severity,
            params: &effective.params,
            findings: Vec::new(),
            occurrences: BTreeMap::new(),
            dropped: 0,
            facts: &facts,
            rules,
            at: i,
            project: projects.get(i).and_then(Option::as_deref),
            view: view.map(|v| v.data.as_ref()),
            flows: summary == Some(true),
        };
        // A rule that panics loses its findings in this file, not the check: the others
        // keep theirs, and the failure is reported where it happened.
        // A file over its budget of time is given up as a whole (see `tx0_budget`).
        tx0_budget::check();
        match panic::catch_unwind(AssertUnwindSafe(|| rule.check(&mut cx))) {
            Ok(()) => {
                findings.append(&mut cx.findings);
                if cx.dropped > 0 {
                    findings.push(too_many(path, &rule.info().id, cx.dropped));
                }
            }
            Err(payload) if tx0_budget::is_exceeded(&*payload) => panic::resume_unwind(payload),
            Err(payload) => findings.push(failure(path, &format!("rule `{}`", rule.info().id), &*payload)),
        }
    }
    tx0_diagnostics::sort_findings(&mut findings);

    let index = LineIndex::new(text);
    let token_count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
    let mut comments: Vec<Comment<'_>> = (0..token_count)
        .flat_map(|i| tree.token(tx0_syntax::TokenId(i)).leading_trivia())
        .filter(|piece| matches!(piece.class(), TriviaClass::Comment | TriviaClass::Directive))
        .filter_map(|piece| {
            let range = piece.text_range();
            let raw = text.get(range.start as usize..range.end as usize)?;
            Some(Comment { span: Span::new(range.start, range.end), text: pack.comments.body(raw) })
        })
        .collect();
    if template_comments(pack, text, &mut comments) {
        comments.sort_by_key(|c| c.span.start);
    }
    let (directives, problems) = suppress::directives(&comments, text, &index);
    let lines: Vec<u32> = findings.iter().map(|f| index.line_column(f.span.start).0).collect();
    let starts = starts(pack, tree, &index, &findings, &lines);
    let summary = summary.and_then(|flows| summary_of(pack, path, text, tree, &facts, flows));
    let positions = positions(text, &findings, &directives, &problems);
    (
        Analysis {
            findings,
            lines,
            starts,
            directives,
            problems,
            syntax_errors: tree.errors().len(),
            positions,
            unparsable: None,
            minified: false,
            templated: pack.templated.is_some_and(|templated| templated(tree)),
        },
        summary,
    )
}

/// Adds the comments of a template language on lines of their own, such as `{{/* ... */}}`
/// in a Helm chart, which the language itself does not see; whether there were any.
fn template_comments<'t>(pack: &LanguagePack, text: &'t str, comments: &mut Vec<Comment<'t>>) -> bool {
    let templates = pack.comments.templates;
    if templates.is_empty() || !templates.iter().any(|(open, _)| text.contains(open)) {
        return false;
    }
    let mut added = false;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let content = line.trim();
        if templates.iter().any(|(open, close)| content.starts_with(open) && content.ends_with(close)) {
            let start = at + (line.len() - line.trim_start().len());
            let span = Span::new(index_u32(start), index_u32(start + content.len()));
            comments.push(Comment { span, text: pack.comments.body(content) });
            added = true;
        }
        at += line.len();
    }
    added
}

fn index_u32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

/// For the findings that a suppression of an earlier line also covers (see
/// [`covering_line`]), the index of the finding and that line.
fn starts(
    pack: &LanguagePack,
    tree: &SyntaxTree,
    index: &LineIndex,
    findings: &[Finding],
    lines: &[u32],
) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for (i, (finding, &line)) in findings.iter().zip(lines).enumerate() {
        if let Some(first) = covering_line(pack, tree, index, finding.span.start, line) {
            out.push((u32::try_from(i).unwrap_or(u32::MAX), first));
        }
    }
    out
}

/// The earlier line whose suppressions also cover a finding at `offset` on `line`, where no
/// comment can stand on the finding's own line or the line above it: the first line of a
/// node of a kind the language's comments name in [`CommentSyntax::covers`], such as a start
/// tag over several lines, or else the first line of a token over several lines that holds
/// the finding, such as a raw string. Files of no language have none: their tokens are runs
/// of lines.
#[must_use]
pub fn covering_line(
    pack: &LanguagePack,
    tree: &SyntaxTree,
    index: &LineIndex,
    offset: u32,
    line: u32,
) -> Option<u32> {
    if pack.language.name == "text" || tree.tokens().is_empty() {
        return None;
    }
    let token = tree.token_at_offset(offset);
    if !pack.comments.covers.is_empty() {
        let node = token.parent();
        let covering = std::iter::once(node)
            .chain(node.ancestors())
            .find(|n| pack.comments.covers.contains(&pack.language.kind_name(n.kind())));
        if let Some(n) = covering {
            let first = index.line_column(n.text_range().start).0;
            return (first < line).then_some(first);
        }
    }
    let range = token.text_range();
    let first = index.line_column(range.start).0;
    (range.start < offset && first < line).then_some(first)
}

/// The positions in `text` of every offset the findings, directives and problems of a file
/// point at; empty when there are none.
fn positions(
    text: &str,
    findings: &[Finding],
    directives: &[Directive],
    problems: &[Problem],
) -> Vec<(u32, tx0_diagnostics::Position)> {
    let problem_span = |p: &Problem| match p {
        Problem::Malformed { span, .. }
        | Problem::MissingReason { span }
        | Problem::Expired { span, .. }
        | Problem::Unused { span } => *span,
    };
    let offsets: Vec<u32> = findings
        .iter()
        .flat_map(tx0_diagnostics::offsets_of)
        .chain(directives.iter().flat_map(|d| [d.span.start, d.span.end]))
        .chain(problems.iter().map(problem_span).flat_map(|s| [s.start, s.end]))
        .collect();
    if offsets.is_empty() {
        return Vec::new();
    }
    tx0_diagnostics::positions_of(text, &offsets)
}

/// Applies the suppressions of an analysis. `today` decides which have expired.
#[must_use]
pub fn finish(analysis: Analysis, path: &str, today: Date) -> FileReport {
    finish_where_run(analysis, path, today, &|_| true, &|_| None)
}

/// Says why a suppression that matches no finding names a rule: `None` for a rule that is
/// installed, and for one that is not, a note such as ``no rule `x` is installed; did you
/// mean `y`?``.
pub type UnknownRule<'a> = &'a (dyn Fn(&str) -> Option<String> + Sync);

/// Like [`finish`], for a check in which not every rule ran on the file: `ran` says whether
/// a rule pattern of a suppression names a rule that ran, or no known rule (see
/// [`suppress::apply_where_run`]). `unknown` looks up the rules a suppression names that
/// matched nothing, so that a misspelled one is pointed out.
#[must_use]
pub fn finish_where_run(
    analysis: Analysis,
    path: &str,
    today: Date,
    ran: &dyn Fn(&str) -> bool,
    unknown: UnknownRule<'_>,
) -> FileReport {
    let outcome = suppress::apply_where_run(
        analysis.findings,
        &analysis.lines,
        &analysis.starts,
        &analysis.directives,
        today,
        ran,
    );
    let mut problems = analysis.problems;
    problems.extend(outcome.problems);
    let note = |problem: &Problem| match problem {
        Problem::Unused { span } => analysis
            .directives
            .iter()
            .filter(|d| d.span == *span)
            .flat_map(|d| &d.rules)
            .filter(|rule| !rule.ends_with('*'))
            .find_map(|rule| unknown(rule)),
        _ => None,
    };
    let mut problems: Vec<Finding> = problems
        .iter()
        .map(|p| {
            let mut finding = problem_finding(path, p);
            if let Some(note) = note(p) {
                finding.message = format!("{}: {note}", finding.message);
            }
            finding
        })
        .collect();
    tx0_diagnostics::sort_findings(&mut problems);
    FileReport {
        findings: outcome.kept,
        suppressed: outcome.suppressed.len(),
        problems,
        syntax_errors: analysis.syntax_errors,
    }
}

/// [`analyze`] and [`finish`] in one step.
#[must_use]
pub fn check_file(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
    today: Date,
) -> FileReport {
    finish(analyze(pack, rules, path, text), path, today)
}

fn problem_finding(path: &str, problem: &Problem) -> Finding {
    let (span, message) = match problem {
        Problem::Malformed { span, message } => {
            (*span, format!("this suppression cannot be read: {message}"))
        }
        Problem::MissingReason { span } => (*span, "this suppression gives no reason".to_owned()),
        Problem::Expired { span, until } => (*span, format!("this suppression expired on {until}")),
        Problem::Unused { span } => (*span, "this suppression matches no finding".to_owned()),
    };
    Finding {
        rule: SUPPRESSION_RULE.to_owned(),
        severity: Severity::Warning,
        path: path.to_owned(),
        identity: identity(SUPPRESSION_RULE, "", &message, span.start),
        span,
        message,
        labels: Vec::new(),
        notes: Vec::new(),
        fix: None,
    }
}

/// An edit that replaces the text of a node.
#[must_use]
pub fn replace(node: SyntaxNode<'_>, replacement: impl Into<String>) -> Edit {
    let range = node.text_range();
    Edit { span: Span::new(range.start, range.end), replacement: replacement.into() }
}

/// An edit that removes the statement `node`: its whole line if nothing else is on it,
/// else the statement and the blanks that separate it from the rest of the line. A `//`
/// comment after it stays. `None` if code or a block comment follows on the same line.
#[must_use]
pub fn remove_statement(text: &str, node: SyntaxNode<'_>) -> Option<Edit> {
    let range = node.text_range();
    let (start, end) = (range.start as usize, range.end as usize);
    let line_start = text.get(..start)?.rfind('\n').map_or(0, |i| i + 1);
    let line_end = text.get(end..)?.find('\n').map_or(text.len(), |i| end + i);
    let before = &text[line_start..start];
    let after = &text[end..line_end];
    let span = match (before.trim().is_empty(), after.trim()) {
        (true, "") => (line_start, (line_end + 1).min(text.len())),
        (_, rest) if !rest.is_empty() && !rest.starts_with("//") => return None,
        (true, _) => (start, line_end - after.trim_start().len()),
        (false, _) => (line_start + before.trim_end().len(), end),
    };
    let span = Span::new(u32::try_from(span.0).ok()?, u32::try_from(span.1).ok()?);
    Some(Edit { span, replacement: String::new() })
}

/// The nodes of a tree grouped by kind, each group in text order: one counting sort over the
/// node array, kept as offsets into a single array of ids.
struct KindIndex {
    /// `starts[k]..starts[k + 1]` are the positions in `ids` of the nodes of kind `k`.
    pub(crate) starts: Vec<u32>,
    ids: Vec<u32>,
}

impl KindIndex {
    fn new(tree: &SyntaxTree) -> Self {
        let nodes = tree.nodes();
        let kinds = nodes.iter().map(|n| usize::from(n.kind.raw())).max().map_or(0, |k| k + 1);
        let mut starts = vec![0u32; kinds + 1];
        for node in nodes {
            starts[usize::from(node.kind.raw()) + 1] += 1;
        }
        for k in 1..starts.len() {
            starts[k] += starts[k - 1];
        }
        let mut fill = starts.clone();
        let mut ids = vec![0u32; nodes.len()];
        for (id, node) in (0u32..).zip(nodes) {
            let slot = &mut fill[usize::from(node.kind.raw())];
            ids[*slot as usize] = id;
            *slot += 1;
        }
        Self { starts, ids }
    }

    fn range(&self, kind: SyntaxKind) -> (usize, usize) {
        let k = usize::from(kind.raw());
        match (self.starts.get(k), self.starts.get(k + 1)) {
            (Some(&start), Some(&end)) => (start as usize, end as usize),
            _ => (0, 0),
        }
    }
}

/// The nodes of one kind in a file. See [`Context::nodes_of`].
pub struct NodesOf<'a> {
    tree: &'a SyntaxTree,
    index: Rc<KindIndex>,
    next: usize,
    end: usize,
}

impl std::fmt::Debug for NodesOf<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NodesOf").field("left", &(self.end - self.next)).finish()
    }
}

impl<'a> Iterator for NodesOf<'a> {
    type Item = SyntaxNode<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let id = *self.index.ids.get(self.next).filter(|_| self.next < self.end)?;
        self.next += 1;
        Some(self.tree.node(NodeId(id)))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.end - self.next;
        (left, Some(left))
    }
}

impl ExactSizeIterator for NodesOf<'_> {}
