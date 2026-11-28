//! Measuring one file from its syntax tree, in one walk over its tokens and one over its
//! nodes.

use tx0_syntax::{SyntaxNode, SyntaxTree, TriviaClass, WalkEvent};

use crate::spec::{
    ANONYMOUS_FUNCTION, BARE_PARAM, BOOLEAN_OPERATOR, CASE, DECISION, ELSE, IDENTIFIER, IF, LAYOUT,
    NAMED_FUNCTION, NAMES_FUNCTION, NESTING, NOT_DUPLICATED, NOT_PARAMS, PARAM, PARAM_GROUP, PARAM_LIST,
    Table, table,
};
use crate::{FileMeasures, FileMetrics, Function, TokenStream};

/// The value in a token stream that stands for code left out of duplication, such as
/// imports. It matches nothing, not even itself.
pub const SEPARATOR: u32 = 0;

/// Measures a file. `symbol` names the function a node belongs to, as the language pack
/// names symbols in findings.
#[must_use]
pub fn measure(tree: &SyntaxTree, symbol: &dyn Fn(SyntaxNode<'_>) -> String) -> FileMeasures {
    let table = table(tree.language());
    let lines = Lines::new(tree.text());
    let (flags, tokens) = scan_tokens(tree, &table, &lines);
    // How many lines of code come before each line, to count the code lines of a function.
    let mut code_before = Vec::with_capacity(flags.len() + 1);
    let mut code = 0u32;
    code_before.push(0);
    for f in &flags {
        code += u32::from(f & CODE != 0);
        code_before.push(code);
    }
    let comments = u32::try_from(flags.iter().filter(|f| **f & COMMENT != 0).count()).unwrap_or(u32::MAX);
    let mut walk = Walk {
        table: &table,
        lines: &lines,
        code_before: &code_before,
        symbol,
        file: Frame::default(),
        frames: Vec::new(),
        functions: Vec::new(),
        entered: Vec::new(),
    };
    walk.run(tree);
    FileMeasures {
        metrics: FileMetrics {
            lines: lines.count(),
            code,
            comments,
            complexity: walk.file.decisions + walk.functions.iter().map(|f| f.complexity).sum::<u32>(),
            nesting: walk.file.nesting + walk.functions.iter().map(|f| f.nesting).sum::<u32>(),
            functions: walk.functions,
        },
        tokens,
    }
}

const CODE: u8 = 1;
const COMMENT: u8 = 2;

/// Marks code and comment lines and builds the token stream for duplication.
fn scan_tokens(tree: &SyntaxTree, table: &Table, lines: &Lines) -> (Vec<u8>, TokenStream) {
    let mut flags = vec![0u8; lines.count() as usize];
    let mut mark = |from: u32, to: u32, flag: u8| {
        for line in from..=to {
            if let Some(slot) = flags.get_mut(line as usize - 1) {
                *slot |= flag;
            }
        }
    };
    // Token ranges of imports and similar declarations, which are not duplication.
    let excluded: Vec<(u32, u32)> = tree
        .root()
        .children()
        .filter(|n| table.get(n.kind()) & NOT_DUPLICATED != 0)
        .map(|n| (n.token_ids().start, n.token_ids().end))
        .collect();
    let mut excluded = excluded.into_iter().peekable();
    let language = tree.language();
    let mut stream = TokenStream::default();
    let count = tree.tokens().len();
    let mut cursor = LineCursor::default();
    for index in 0..count {
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(index).unwrap_or(u32::MAX)));
        for piece in token.leading_trivia() {
            if piece.class() == TriviaClass::Comment {
                let range = piece.text_range();
                if !range.is_empty() {
                    let from = cursor.line(lines, range.start);
                    let to = cursor.line(lines, range.end - 1);
                    mark(from, to, COMMENT);
                }
            }
        }
        if index + 1 == count {
            break; // EOF
        }
        let range = token.text_range();
        if range.is_empty() {
            continue;
        }
        let from = cursor.line(lines, range.start);
        let to = cursor.line(lines, range.end - 1);
        mark(from, to, CODE);
        let flags = table.get(token.kind());
        if flags & LAYOUT != 0 {
            continue;
        }
        let id = token.id().0;
        while excluded.peek().is_some_and(|(_, end)| *end <= id) {
            excluded.next();
        }
        if excluded.peek().is_some_and(|(start, _)| *start <= id) {
            if stream.hashes.last().is_some_and(|h| *h != SEPARATOR) {
                stream.hashes.push(SEPARATOR);
                stream.lines.push(from);
            }
            continue;
        }
        let kind = token.kind().raw().to_le_bytes();
        // Identifiers keep their names; literals and everything else count by kind.
        let hash = if flags & IDENTIFIER != 0 {
            fnv32(&[&kind, token.text()])
        } else if language.text_kinds.contains(token.kind()) {
            fnv32(&[&kind, b"literal"])
        } else {
            fnv32(&[&kind])
        };
        stream.hashes.push(if hash == SEPARATOR { 1 } else { hash });
        stream.lines.push(from);
    }
    (flags, stream)
}

fn fnv32(parts: &[&[u8]]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for part in parts {
        for byte in *part {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
    }
    hash
}

/// Where lines start.
struct Lines {
    starts: Vec<u32>,
}

impl Lines {
    fn new(text: &[u8]) -> Self {
        let mut starts = vec![0];
        let mut from = 0;
        while let Some(i) = tx0_syntax::scan::find_byte(b'\n', text, from) {
            if i + 1 < text.len() {
                starts.push(u32::try_from(i + 1).unwrap_or(u32::MAX));
            }
            from = i + 1;
        }
        if text.is_empty() {
            starts.clear();
        }
        Self { starts }
    }

    fn count(&self) -> u32 {
        u32::try_from(self.starts.len()).unwrap_or(u32::MAX)
    }

    /// The 1-based line of an offset.
    fn line(&self, offset: u32) -> u32 {
        u32::try_from(self.starts.partition_point(|s| *s <= offset)).unwrap_or(u32::MAX).max(1)
    }
}

/// Lines of offsets that mostly increase, found without searching.
#[derive(Default)]
struct LineCursor {
    index: usize,
}

impl LineCursor {
    fn line(&mut self, lines: &Lines, offset: u32) -> u32 {
        let starts = &lines.starts;
        if starts.is_empty() {
            return 1;
        }
        if starts[self.index] > offset {
            return lines.line(offset);
        }
        while self.index + 1 < starts.len() && starts[self.index + 1] <= offset {
            self.index += 1;
        }
        u32::try_from(self.index + 1).unwrap_or(u32::MAX)
    }
}

/// The counts of the function being walked, or of the code outside functions.
#[derive(Default)]
struct Frame {
    /// Index in [`Walk::functions`], or `None` for the file.
    function: Option<usize>,
    decisions: u32,
    nesting: u32,
    depth: u32,
}

/// What entering a node did, to undo when leaving it.
const PUSHED_FUNCTION: u8 = 1;
const DEEPER: u8 = 2;

struct Walk<'a> {
    table: &'a Table,
    lines: &'a Lines,
    code_before: &'a [u32],
    symbol: &'a dyn Fn(SyntaxNode<'_>) -> String,
    file: Frame,
    frames: Vec<Frame>,
    functions: Vec<Function>,
    /// Per entered node: what to undo, and its flags.
    entered: Vec<(u8, u32)>,
}

impl Walk<'_> {
    fn frame(&mut self) -> &mut Frame {
        self.frames.last_mut().unwrap_or(&mut self.file)
    }

    fn run(&mut self, tree: &SyntaxTree) {
        for event in tree.root().preorder() {
            match event {
                WalkEvent::Enter(node) => self.enter(node),
                WalkEvent::Token(token) => {
                    // A `||` that is the empty parameter list of a closure is no operator.
                    let parent = self.entered.last().map_or(0, |(_, f)| *f);
                    if self.table.get(token.kind()) & BOOLEAN_OPERATOR != 0
                        && parent & ANONYMOUS_FUNCTION == 0
                    {
                        let frame = self.frame();
                        frame.decisions += 1;
                        frame.nesting += 1;
                    }
                }
                WalkEvent::Leave(_) => self.leave(),
            }
        }
    }

    fn enter(&mut self, node: SyntaxNode<'_>) {
        let flags = self.table.get(node.kind());
        let parent = self.entered.last().map_or(0, |(_, f)| *f);
        let mut undo = 0;
        let anonymous = flags & ANONYMOUS_FUNCTION != 0;
        if flags & NAMED_FUNCTION != 0
            || (anonymous && (self.frames.is_empty() || parent & NAMES_FUNCTION != 0))
        {
            self.start_function(node);
            undo |= PUSHED_FUNCTION;
        } else if anonymous {
            // Counted in the function around it, one level deeper.
            self.frame().depth += 1;
            undo |= DEEPER;
        }
        if flags & (DECISION | NESTING) != 0 {
            let default = flags & CASE != 0
                && node.first_token().is_some_and(|t| matches!(t.text(), b"default" | b"_" | b"else"));
            let else_if = flags & IF != 0
                && parent & IF != 0
                && node
                    .first_token()
                    .and_then(tx0_syntax::SyntaxToken::prev_token)
                    .is_some_and(|t| self.table.get(t.kind()) & ELSE != 0);
            let frame = self.frame();
            if flags & DECISION != 0 && !default {
                frame.decisions += 1;
                // An `else if` continues the `if` it belongs to and weighs the same.
                frame.nesting += 1 + frame.depth - u32::from(else_if && frame.depth > 0);
            }
            if flags & NESTING != 0 && !else_if {
                frame.depth += 1;
                undo |= DEEPER;
            }
        }
        self.entered.push((undo, flags));
    }

    fn leave(&mut self) {
        let Some((undo, _)) = self.entered.pop() else { return };
        if undo & DEEPER != 0 {
            let frame = self.frame();
            frame.depth = frame.depth.saturating_sub(1);
        }
        if undo & PUSHED_FUNCTION != 0
            && let Some(frame) = self.frames.pop()
            && let Some(index) = frame.function
        {
            let function = &mut self.functions[index];
            function.complexity = 1 + frame.decisions;
            function.nesting = frame.nesting;
        }
    }

    fn start_function(&mut self, node: SyntaxNode<'_>) {
        let range = node.text_range();
        let line = self.lines.line(range.start);
        let end_line = self.lines.line(range.end.saturating_sub(1).max(range.start));
        let code = |line: u32| self.code_before.get(line as usize).copied().unwrap_or(0);
        let length = code(end_line).saturating_sub(code(line - 1));
        let mut name = (self.symbol)(node);
        if name.is_empty() {
            "(anonymous)".clone_into(&mut name);
        }
        self.functions.push(Function {
            name,
            line,
            end_line,
            length,
            params: params(node, self.table),
            complexity: 1,
            nesting: 0,
        });
        self.frames.push(Frame { function: Some(self.functions.len() - 1), ..Frame::default() });
    }
}

/// The number of parameters a function declares, as written.
fn params(function: SyntaxNode<'_>, table: &Table) -> u32 {
    let mut pending: Vec<SyntaxNode<'_>> = function.children().collect();
    pending.reverse();
    let mut list = None;
    while let Some(node) = pending.pop() {
        let flags = table.get(node.kind());
        if flags & PARAM_LIST != 0 {
            list = Some(node);
            break;
        }
        if flags & NOT_PARAMS != 0 || flags & (NAMED_FUNCTION | ANONYMOUS_FUNCTION) != 0 {
            continue;
        }
        let at = pending.len();
        pending.extend(node.children());
        pending[at..].reverse();
    }
    let Some(list) = list else {
        // Written without a list, as `x => x`.
        let bare = function.children().filter(|c| table.get(c.kind()) & BARE_PARAM != 0).count();
        return u32::try_from(bare).unwrap_or(u32::MAX);
    };
    let mut count = 0u32;
    for param in list.children() {
        let flags = table.get(param.kind());
        if flags & PARAM == 0 {
            continue;
        }
        if flags & PARAM_GROUP != 0 {
            let names = param.child_tokens().filter(|t| table.get(t.kind()) & IDENTIFIER != 0).count();
            count += u32::try_from(names.max(1)).unwrap_or(u32::MAX);
        } else if !matches!(param.text(), b"void" | b"*" | b"/") {
            count += 1;
        }
    }
    count
}
