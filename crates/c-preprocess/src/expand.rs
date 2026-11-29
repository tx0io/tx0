//! Macro replacement: Prosser's algorithm with hide sets.
//!
//! Every token carries a hide set, the names of the macros whose replacement produced it.
//! A name in its own hide set is not replaced again. Replacing an object-like macro adds
//! its name to the hide set of each token of the result; replacing a function-like macro
//! gives the result the intersection of the hide sets of the name and of the closing
//! parenthesis, plus the name. Arguments are replaced completely on their own before
//! substitution, except as operands of `#` and `##`, and the result is scanned again
//! together with the rest of the input.

use crate::intern::sym;
use crate::lex;
use crate::macros::{Builtin, Macro, NOT_PARAM, Shape};
use crate::map::ARGUMENT;
use crate::pp::{MAX_ARGUMENT_NESTING, Pp};
use crate::token::{DIRECTIVE, Kind, LINE_START, Loc, RUN, Run, SPACE, Token, spaced};
use crate::{Severity, Sym};

/// The arguments of one use of a function-like macro.
pub(crate) struct Args {
    raw: Vec<Vec<Token>>,
    /// Each argument replaced, with the padding after its last token.
    expanded: Vec<Option<(Vec<Token>, Run)>>,
    /// The variable arguments were left out entirely.
    absent: bool,
}

impl Args {
    fn none() -> Self {
        Self { raw: Vec::new(), expanded: Vec::new(), absent: false }
    }
}

/// The parts of `__VA_OPT__ ( ... )` starting at `i`: the first and past-the-last index of
/// its content, and the index after the closing parenthesis.
fn va_opt_bounds(body: &[Token], i: usize, end: usize) -> Option<(usize, usize, usize)> {
    if i + 1 >= end || body[i + 1].kind != Kind::LParen {
        return None;
    }
    let mut depth = 0;
    for (j, t) in body.iter().enumerate().take(end).skip(i + 1) {
        match t.kind {
            Kind::LParen => depth += 1,
            Kind::RParen => {
                depth -= 1;
                if depth == 0 {
                    return Some((i + 2, j, j + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// `"` and `\` escaped, in quotes.
pub(crate) fn quote(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 2);
    out.push(b'"');
    for &c in text {
        if c == b'"' || c == b'\\' {
            out.push(b'\\');
        }
        out.push(c);
    }
    out.push(b'"');
    out
}

/// The flags of the token a built-in macro gives: after the padding of the name and a
/// mark for it, in the name's place at the start of a line.
fn result_flags(name: Token) -> u8 {
    let run = Run::of(name.flags).then(Run::mark(name.flags & SPACE != 0));
    run.into_flags(name.flags & LINE_START)
}

/// A replacement with its padding moved onto the tokens after it, and without
/// placemarkers unless `placemarkers`. Padding after the last token is kept as one padding
/// token with `keep_last`.
fn fold_padding(mut tokens: Vec<Token>, keep_last: bool, placemarkers: bool) -> Vec<Token> {
    let mut run = Run::NONE;
    let mut last = None;
    let mut kept = 0;
    for k in 0..tokens.len() {
        let mut t = tokens[k];
        match t.kind {
            Kind::Placemarker if !placemarkers => {}
            Kind::Padding => {
                run = run.then(Run::of(t.flags));
                last = Some(t);
            }
            _ => {
                if run != Run::NONE {
                    t.flags = run.then(Run::of(t.flags)).into_flags(t.flags);
                    run = Run::NONE;
                }
                tokens[kept] = t;
                kept += 1;
            }
        }
    }
    tokens.truncate(kept);
    if let Some(last) = last.filter(|_| keep_last && run != Run::NONE) {
        tokens.push(Token { flags: run.into_flags(0), ..last });
    }
    tokens
}

/// `SOURCE_DATE_EPOCH` as GCC reads it: decimal digits after optional blanks, from 0 to
/// the last second of the year 9999.
fn parse_epoch(text: &str) -> Option<i64> {
    let digits = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let digits = digits.strip_prefix('+').unwrap_or(digits);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<i64>().ok().filter(|&s| s <= 253_402_300_799)
}

/// `__DATE__` and `__TIME__` of a time in seconds since 1970 in UTC: `Dec 22 1989`, with
/// the day padded by a space, and `12:34:56`.
fn format_epoch(seconds: i64) -> (String, String) {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (days, second) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Days to the civil date, counting from 1 March 0000 so that leap days come last.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let name = MONTHS[usize::try_from(month - 1).unwrap_or(0)];
    let date = format!("{name} {day:>2} {year}");
    let time = format!("{:02}:{:02}:{:02}", second / 3600, second / 60 % 60, second % 60);
    (date, time)
}

impl Pp<'_> {
    /// The next token after macro replacement.
    pub(crate) fn expand_next(&mut self) -> Token {
        let mut t = self.expand_inner();
        if t.kind != Kind::Eof && (self.carry != 0 || self.carry_run != Run::NONE) {
            t.flags |= self.carry;
            t.flags = self.carry_run.then(Run::of(t.flags)).into_flags(t.flags);
            self.carry = 0;
            self.carry_run = Run::NONE;
        }
        t
    }

    fn expand_inner(&mut self) -> Token {
        loop {
            if let Some(t) = self.ready.pop() {
                return t;
            }
            let t = self.next_raw();
            if t.kind == Kind::Hash && self.in_if {
                let value = self.assertion_operator(t);
                return self.number(value, t);
            }
            if t.kind != Kind::Ident {
                if t.kind == Kind::Placemarker {
                    continue;
                }
                return t;
            }
            if self.in_if && t.sym == sym::DEFINED {
                return self.defined_operator(t);
            }
            if t.sym == sym::PRAGMA_OP && !self.in_if {
                if self.pragma_operator(t) {
                    continue;
                }
                return t;
            }
            let Some(m) = self.lookup(t.sym) else { return t };
            if self.hides.contains(t.hide, t.sym) {
                return t;
            }
            match &m.shape {
                Shape::Builtin(builtin) => return self.builtin(*builtin, t),
                Shape::Object => {
                    let hide = self.hides.add(t.hide, t.sym);
                    let out = self.substitute(&m, &mut Args::none(), hide, t);
                    self.push_expansion(out, t);
                }
                Shape::Function { .. } => {
                    // Padding before the `(` is dropped; without a `(`, GCC keeps only the
                    // last.
                    self.peeking = true;
                    let mut padding = None;
                    let next = loop {
                        let next = self.next_any();
                        if next.kind != Kind::Padding {
                            break next;
                        }
                        padding = Some(next);
                    };
                    self.peeking = false;
                    if next.kind != Kind::LParen {
                        self.pending.push(next);
                        self.pending.extend(padding);
                        return t;
                    }
                    let Some((mut args, rparen)) = self.collect_args(&m, t) else { return t };
                    let hide = self.hides.intersect(t.hide, rparen.hide);
                    let hide = self.hides.add(hide, t.sym);
                    let out = self.substitute(&m, &mut args, hide, t);
                    self.push_expansion(out, t);
                }
            }
        }
    }

    /// Puts the result of a replacement back to be scanned again, after the padding the
    /// macro's name had and a mark for the name; its first token takes the name's place
    /// at the start of a line. A result without tokens leaves its padding, and a mark
    /// without a source, to the token after it.
    fn push_expansion(&mut self, mut out: Vec<Token>, name: Token) {
        let before = Run::of(name.flags).then(Run::mark(name.flags & SPACE != 0));
        match out.first_mut() {
            Some(first) if first.kind != Kind::Padding => {
                first.flags = (first.flags & !LINE_START) | (name.flags & LINE_START);
                first.flags = before.then(Run::of(first.flags)).into_flags(first.flags);
                self.pending.extend(out.into_iter().rev());
            }
            _ => {
                let inside = out.iter().fold(Run::NONE, |run, p| run.then(Run::of(p.flags)));
                self.carry |= name.flags & LINE_START;
                self.carry_run = self.carry_run.then(before).then(inside).then(Run::END);
            }
        }
    }

    /// Replaces a token list completely on its own, as the arguments of a macro and the
    /// expressions of directives are.
    pub(crate) fn expand_isolated(&mut self, tokens: Vec<Token>) -> Vec<Token> {
        self.expand_with_padding(tokens).0
    }

    /// Replaces a token list on its own, and gives the padding after its last token.
    fn expand_with_padding(&mut self, tokens: Vec<Token>) -> (Vec<Token>, Run) {
        if self.nesting >= MAX_ARGUMENT_NESTING {
            let loc = tokens.first().map_or(Loc(0), |t| t.loc);
            self.exhaust(
                loc,
                format!("macro arguments nested deeper than their budget of {MAX_ARGUMENT_NESTING} levels"),
            );
            return (Vec::new(), Run::NONE);
        }
        self.nesting += 1;
        let floor = self.pending.len();
        let saved_floor = self.floor.replace(floor);
        let saved_carry = std::mem::take(&mut self.carry);
        let saved_run = std::mem::replace(&mut self.carry_run, Run::NONE);
        let saved_ready = std::mem::take(&mut self.ready);
        self.pending.extend(tokens.into_iter().rev());
        let mut out = Vec::new();
        loop {
            let t = self.expand_next();
            if t.kind == Kind::Eof {
                break;
            }
            out.push(t);
        }
        self.pending.truncate(floor);
        self.floor = saved_floor;
        self.carry = saved_carry;
        let after = std::mem::replace(&mut self.carry_run, saved_run);
        self.ready = saved_ready;
        self.nesting -= 1;
        (out, after)
    }

    fn name_text(&self, sym: Sym) -> String {
        String::from_utf8_lossy(self.spelling(sym)).into_owned()
    }

    /// Reads the arguments of a function-like macro after its `(`. On an error, reports
    /// it and returns `None`, and the use is left as it is.
    fn collect_args(&mut self, m: &Macro, name: Token) -> Option<(Args, Token)> {
        let Shape::Function { params, variadic } = &m.shape else { return None };
        let (n, variadic) = (params.len(), *variadic);
        self.collecting += 1;
        let mut raw: Vec<Vec<Token>> = vec![Vec::new()];
        let mut depth = 0u32;
        // Padding inside an argument goes before its next token; before its first token and
        // after its last, it is dropped, as GCC does.
        let mut padding = Run::NONE;
        let rparen = loop {
            let mut t = self.next_any();
            match t.kind {
                Kind::Padding => {
                    if !raw.last().is_none_or(Vec::is_empty) {
                        padding = padding.then(Run::of(t.flags));
                    }
                    continue;
                }
                Kind::Eof => {
                    self.collecting -= 1;
                    let message =
                        format!("unterminated argument list invoking macro \"{}\"", self.name_text(m.name));
                    self.diagnose(name.loc, Severity::Error, message);
                    self.pending.push(t);
                    return None;
                }
                Kind::LParen => depth += 1,
                Kind::RParen => {
                    if depth == 0 {
                        break t;
                    }
                    depth -= 1;
                }
                Kind::Comma if depth == 0 && !(variadic && raw.len() == n) => {
                    raw.push(Vec::new());
                    padding = Run::NONE;
                    continue;
                }
                _ => {}
            }
            if t.flags & LINE_START != 0 {
                t.flags = (t.flags & !LINE_START) | SPACE;
            }
            let arg = raw.last_mut().expect("an argument");
            if arg.is_empty() {
                t.flags &= !RUN;
            } else if padding != Run::NONE {
                t.flags = padding.then(Run::of(t.flags)).into_flags(t.flags);
                padding = Run::NONE;
            }
            arg.push(t);
        };
        self.collecting -= 1;
        let given = raw.len();
        let mut absent = false;
        let problem = if n == 0 {
            if given == 1 && raw[0].is_empty() {
                raw.clear();
                None
            } else {
                Some(format!("passed {given} arguments, but takes just 0"))
            }
        } else if given == n {
            absent = variadic && n == 1 && self.gnu && raw[0].is_empty();
            None
        } else if variadic && given + 1 == n {
            raw.push(Vec::new());
            absent = true;
            None
        } else if given < n {
            Some(format!("requires {n} arguments, but only {given} given"))
        } else {
            Some(format!("passed {given} arguments, but takes just {n}"))
        };
        if let Some(problem) = problem {
            let message = format!("macro \"{}\" {problem}", self.name_text(m.name));
            self.diagnose(rparen.loc, Severity::Error, message);
            return None;
        }
        let expanded = vec![None; raw.len()];
        Some((Args { raw, expanded, absent }, rparen))
    }

    fn substitute(&mut self, m: &Macro, args: &mut Args, hide: u32, name: Token) -> Vec<Token> {
        let expansion = self.unit.map.add_expansion(m.name, name.loc);
        let mut out = Vec::with_capacity(m.body.len());
        self.substitute_range(m, 0, m.body.len(), args, expansion, &mut out);
        let mut out = fold_padding(out, true, false);
        for t in &mut out {
            t.hide = self.hides.union(t.hide, hide);
        }
        out
    }

    fn expanded_arg(&mut self, args: &mut Args, p: usize) -> (Vec<Token>, Run) {
        if let Some(done) = &args.expanded[p] {
            return done.clone();
        }
        let done = self.expand_with_padding(args.raw[p].clone());
        args.expanded[p] = Some(done.clone());
        done
    }

    /// Whether the variable arguments are present for `__VA_OPT__`: whether they have
    /// tokens after replacement, as GCC decides.
    fn va_present(&mut self, m: &Macro, args: &mut Args) -> bool {
        let Shape::Function { params, .. } = &m.shape else { return false };
        let last = params.len() - 1;
        !args.raw[last].is_empty() && !self.expanded_arg(args, last).0.is_empty()
    }

    fn body_token(&mut self, b: Token, expansion: u32) -> Token {
        Token { loc: self.unit.map.add_entry(b.loc, expansion), ..b }
    }

    #[allow(clippy::too_many_lines, clippy::many_single_char_names, reason = "one pass over the body")]
    fn substitute_range(
        &mut self,
        m: &Macro,
        start: usize,
        end: usize,
        args: &mut Args,
        expansion: u32,
        out: &mut Vec<Token>,
    ) {
        let body = &m.body;
        let params = &m.params;
        let (function, variadic, n) = match &m.shape {
            Shape::Function { params, variadic } => (true, *variadic, params.len()),
            _ => (false, false, 0),
        };
        let mut i = start;
        let mut paste = false;
        while i < end {
            let b = body[i];
            if self.over_budget(b.loc) {
                return;
            }
            let mut va_param = false;
            let (operand, next): (Vec<Token>, usize);
            if function && b.kind == Kind::Hash && i + 1 < end && params[i + 1] != NOT_PARAM {
                let raw = args.raw[params[i + 1] as usize].clone();
                operand = vec![self.stringify(&raw, b, expansion)];
                next = i + 2;
            } else if function
                && variadic
                && b.kind == Kind::Hash
                && i + 1 < end
                && body[i + 1].is_ident(sym::VA_OPT)
                && let Some((a, z, after)) = va_opt_bounds(body, i + 1, end)
            {
                let mut inner = Vec::new();
                if self.va_present(m, args) {
                    self.substitute_range(m, a, z, args, expansion, &mut inner);
                }
                let inner = fold_padding(inner, false, false);
                operand = vec![self.stringify(&inner, b, expansion)];
                next = after;
            } else if variadic
                && b.is_ident(sym::VA_OPT)
                && let Some((a, z, after)) = va_opt_bounds(body, i, end)
            {
                let mut inner = Vec::new();
                if self.va_present(m, args) {
                    self.substitute_range(m, a, z, args, expansion, &mut inner);
                }
                let mut inner = fold_padding(inner, false, true);
                if let Some(first) = inner.first_mut() {
                    first.flags = (first.flags & !(SPACE | LINE_START)) | (b.flags & SPACE);
                }
                operand = inner;
                next = after;
            } else if function && params[i] != NOT_PARAM {
                let p = params[i] as usize;
                let pasted = paste || i + 1 < end && body[i + 1].kind == Kind::HashHash;
                let mut tokens;
                if pasted {
                    let source = args.raw[p].clone();
                    tokens = Vec::with_capacity(source.len());
                    for (k, a) in source.into_iter().enumerate() {
                        let flags = if k == 0 {
                            Run::NONE.into_flags((a.flags & !(SPACE | LINE_START)) | (b.flags & SPACE))
                        } else {
                            a.flags
                        };
                        let loc = self.unit.map.add_entry(a.loc, expansion | ARGUMENT);
                        tokens.push(Token { loc, flags, ..a });
                    }
                } else {
                    // A mark for the parameter before the argument, unless it starts the
                    // body, and one without a source after it.
                    let (source, after) = self.expanded_arg(args, p);
                    let before = if i == start { Run::NONE } else { Run::mark(b.flags & SPACE != 0) };
                    tokens = Vec::with_capacity(source.len() + 1);
                    for (k, a) in source.into_iter().enumerate() {
                        let flags =
                            if k == 0 { before.then(Run::of(a.flags)).into_flags(a.flags) } else { a.flags };
                        let loc = self.unit.map.add_entry(a.loc, expansion | ARGUMENT);
                        tokens.push(Token { loc, flags, ..a });
                    }
                    let run = if tokens.is_empty() { before.then(after) } else { after }.then(Run::END);
                    tokens.push(Token::new(Kind::Padding, sym::EMPTY, b.loc, run.into_flags(0)));
                }
                operand = tokens;
                va_param = variadic && p + 1 == n;
                next = i + 1;
            } else {
                operand = vec![self.body_token(b, expansion)];
                next = i + 1;
            }
            let paste_next = next < end && body[next].kind == Kind::HashHash;
            if paste {
                let gnu_comma = va_param
                    && i >= 2
                    && body[i - 2].kind == Kind::Comma
                    && params[i - 2] == NOT_PARAM
                    && out.last().is_some_and(|t| t.kind == Kind::Comma);
                if gnu_comma {
                    // `, ## __VA_ARGS__`: the comma goes when the arguments are left out.
                    if args.absent {
                        out.pop();
                    } else {
                        out.extend(operand);
                    }
                } else if operand.is_empty() {
                    // An empty right operand leaves the left one as it is.
                } else if out.last().is_none_or(|t| t.kind == Kind::Placemarker) {
                    out.pop();
                    out.extend(operand);
                } else {
                    let lhs = out.pop().expect("a left operand");
                    let mut rest = operand.into_iter();
                    let rhs = rest.next().expect("a right operand");
                    let pasted = self.paste(lhs, rhs, expansion);
                    out.extend(pasted);
                    out.extend(rest);
                }
            } else if operand.is_empty() && paste_next {
                out.push(Token::new(Kind::Placemarker, sym::EMPTY, b.loc, 0));
            } else {
                out.extend(operand);
            }
            paste = paste_next;
            i = if paste_next { next + 1 } else { next };
        }
    }

    /// The `#` operator.
    fn stringify(&mut self, tokens: &[Token], op: Token, expansion: u32) -> Token {
        let mut text = vec![b'"'];
        for (k, t) in tokens.iter().enumerate() {
            if k > 0 && (spaced(t) || t.flags & LINE_START != 0) {
                text.push(b' ');
            }
            let written = self.written(t);
            let spelling = written.as_deref().unwrap_or_else(|| self.s.interner.get(t.sym));
            if matches!(t.kind, Kind::String | Kind::Char) {
                for &c in spelling {
                    if c == b'"' || c == b'\\' {
                        text.push(b'\\');
                    }
                    text.push(c);
                }
            } else {
                text.extend_from_slice(spelling);
            }
        }
        // An odd number of backslashes at the end would escape the closing quote; GCC
        // drops the last one.
        let backslashes = text.iter().rev().take_while(|&&b| b == b'\\').count();
        if backslashes % 2 == 1 {
            text.pop();
        }
        text.push(b'"');
        self.made_token(Kind::String, &text, op.flags & SPACE, expansion)
    }

    /// The spelling of an identifier as written in its file, where that differs from the
    /// spelling of its symbol: for identifiers with characters outside ASCII, which `#`
    /// keeps as written, as GCC does.
    fn written(&self, t: &Token) -> Option<Vec<u8>> {
        if t.kind != Kind::Ident || !self.spelling(t.sym).contains(&b'\\') {
            return None;
        }
        let loc = self.unit.map.spelling(t.loc);
        if !loc.is_file() {
            return None;
        }
        let (file, offset) = self.s.files.locate(loc);
        let text = &self.s.files.get(file).text;
        let len = if t.len == u16::MAX { lex::raw_len(text, offset as usize) } else { u32::from(t.len) };
        let raw = text.get(offset as usize..(offset + len) as usize)?;
        Some(lex::without_splices(raw))
    }

    /// A token spelled in the scratch text.
    fn made_token(&mut self, kind: Kind, text: &[u8], flags: u8, expansion: u32) -> Token {
        let sym = self.s.interner.intern(text);
        let scratch = self.unit.map.add_scratch(text);
        let loc = self.unit.map.add_entry(scratch, expansion);
        let len = u16::try_from(text.len()).unwrap_or(u16::MAX);
        Token { sym, loc, hide: 0, kind, flags, len }
    }

    /// The `##` operator.
    fn paste(&mut self, lhs: Token, rhs: Token, expansion: u32) -> Vec<Token> {
        let mut text = self.s.interner.get(lhs.sym).to_vec();
        text.extend_from_slice(self.s.interner.get(rhs.sym));
        if let Some((kind, sym)) = lex::single_token(&text, self.dialect, &mut self.s.interner) {
            let mut t = self.made_token(kind, &text, lhs.flags, expansion);
            // An identifier's symbol has the spelling all its spellings share.
            t.sym = sym;
            t.hide = self.hides.intersect(lhs.hide, rhs.hide);
            return vec![t];
        }
        let message = format!(
            "pasting \"{}\" and \"{}\" does not give a valid preprocessing token",
            self.name_text(lhs.sym),
            self.name_text(rhs.sym)
        );
        self.diagnose(lhs.loc, Severity::Error, message);
        vec![lhs, rhs]
    }

    /// The line number `__LINE__` shows at `loc`: that of the outermost macro use.
    fn presumed_line(&self, loc: Loc) -> i64 {
        let point = self.unit.map.expansion_point(loc);
        if !point.is_file() {
            return 0;
        }
        let delta = self.frames.last().map_or(0, |f| f.line_delta);
        // Line numbers are 32 bits wide, as in GCC.
        (i64::from(self.physical_line(point)) + delta).rem_euclid(1 << 32)
    }

    fn builtin(&mut self, builtin: Builtin, t: Token) -> Token {
        let (kind, text): (Kind, Vec<u8>) = match builtin {
            Builtin::File => {
                let presumed = self.frames.last().map_or(sym::EMPTY, |f| f.presumed);
                (Kind::String, quote(self.spelling(presumed)))
            }
            Builtin::FileName => {
                let presumed = self.frames.last().map_or(sym::EMPTY, |f| f.presumed);
                let path = self.spelling(presumed);
                let base = path.rsplit(|&b| b == b'/').next().unwrap_or(path);
                (Kind::String, quote(base))
            }
            Builtin::BaseFile => {
                self.poison();
                (Kind::String, quote(self.spelling(self.base_file)))
            }
            Builtin::Line => (Kind::Number, self.presumed_line(t.loc).to_string().into_bytes()),
            Builtin::Counter => {
                if let Some(recorder) = self.recorders.last_mut() {
                    recorder.uses_counter = true;
                }
                self.counter += 1;
                (Kind::Number, (self.counter - 1).to_string().into_bytes())
            }
            Builtin::IncludeLevel => {
                self.poison();
                (Kind::Number, self.frames.len().saturating_sub(1).to_string().into_bytes())
            }
            Builtin::Date => (Kind::String, self.date_and_time().0),
            Builtin::Time => (Kind::String, self.date_and_time().1),
            Builtin::Timestamp => (Kind::String, b"\"??? ??? ?? ??:??:?? ????\"".to_vec()),
            _ => return self.has_operator(builtin, t),
        };
        let expansion = self.unit.map.add_expansion(t.sym, t.loc);
        self.made_token(kind, &text, result_flags(t), expansion)
    }

    /// `__DATE__` and `__TIME__` from the configured `SOURCE_DATE_EPOCH`, as GCC formats
    /// them in UTC, or question marks. A value GCC would not accept is reported once.
    fn date_and_time(&mut self) -> (Vec<u8>, Vec<u8>) {
        if self.date_time.is_none() {
            let epoch = self.config.source_date_epoch.clone();
            let value = epoch.as_deref().map(parse_epoch);
            if value == Some(None) {
                let message = "environment variable 'SOURCE_DATE_EPOCH' must expand to a non-negative \
                               integer less than or equal to 253402300799";
                self.diagnose(Loc(0), Severity::Error, message.into());
            }
            let formatted = match value.flatten() {
                Some(seconds) => {
                    let (date, time) = format_epoch(seconds);
                    (quote(date.as_bytes()), quote(time.as_bytes()))
                }
                None => (b"\"??? ?? ????\"".to_vec(), b"\"??:??:??\"".to_vec()),
            };
            self.date_time = Some(formatted);
        }
        self.date_time.clone().unwrap_or_default()
    }

    fn number(&mut self, value: u64, t: Token) -> Token {
        let expansion = self.unit.map.add_expansion(t.sym, t.loc);
        self.made_token(Kind::Number, value.to_string().as_bytes(), result_flags(t), expansion)
    }

    /// `defined X` and `defined ( X )` in `#if`.
    fn defined_operator(&mut self, t: Token) -> Token {
        let mut operand = self.next_raw();
        let paren = operand.kind == Kind::LParen;
        if paren {
            operand = self.next_raw();
        }
        if operand.kind != Kind::Ident {
            self.diagnose(t.loc, Severity::Error, "operator \"defined\" requires an identifier".into());
            self.pending.push(operand);
            return self.number(0, t);
        }
        if paren {
            let close = self.next_raw();
            if close.kind != Kind::RParen {
                self.diagnose(t.loc, Severity::Error, "missing ')' after \"defined\"".into());
                self.pending.push(close);
            }
        }
        let value = u64::from(self.is_defined(operand.sym));
        self.number(value, t)
    }

    /// `__has_include (...)` and the other operators that answer a question about the
    /// environment.
    fn has_operator(&mut self, builtin: Builtin, t: Token) -> Token {
        let open = self.next_raw();
        if open.kind != Kind::LParen {
            let message = format!("missing '(' after \"{}\"", self.name_text(t.sym));
            self.diagnose(t.loc, Severity::Error, message);
            self.pending.push(open);
            return self.number(0, t);
        }
        let mut tokens = Vec::new();
        let mut depth = 0;
        loop {
            let x = self.next_raw();
            match x.kind {
                Kind::Eof => {
                    self.pending.push(x);
                    break;
                }
                Kind::LParen => depth += 1,
                Kind::RParen => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            tokens.push(x);
        }
        let name: String = tokens.iter().map(|x| self.name_text(x.sym)).collect();
        let profile = &self.config.profile;
        let value = match builtin {
            Builtin::HasInclude | Builtin::HasIncludeNext => {
                if let Some((header, angle)) = self.header_spec(tokens) {
                    u64::from(self.find_include(&header, angle, builtin == Builtin::HasIncludeNext).is_some())
                } else {
                    let message = "operator \"__has_include\" requires a header name".into();
                    self.diagnose(t.loc, Severity::Error, message);
                    0
                }
            }
            Builtin::HasEmbed => self.has_embed(tokens),
            Builtin::HasAttribute => profile.has_attribute(&name),
            Builtin::HasCppAttribute if self.cplusplus => profile.has_cpp_attribute(&name),
            Builtin::HasCppAttribute | Builtin::HasCAttribute => profile.has_c_attribute(&name),
            Builtin::HasBuiltinFunction => {
                let cxx = if self.cplusplus { profile.cxx_builtins.get(&name) } else { None };
                cxx.or_else(|| profile.builtins.get(&name)).copied().unwrap_or(0)
            }
            Builtin::HasFeature => profile.features.get(&name).copied().unwrap_or(0),
            Builtin::HasExtension => profile.extensions.get(&name).copied().unwrap_or(0),
            _ => 0,
        };
        self.number(value, t)
    }

    /// The header named by the tokens of `#include`, `__has_include` or `#embed`: its name
    /// and whether it was in angle brackets. Tokens of another form are replaced first.
    pub(crate) fn header_spec(&mut self, tokens: Vec<Token>) -> Option<(Vec<u8>, bool)> {
        let first = *tokens.first()?;
        let direct = match first.kind {
            Kind::HeaderName => true,
            Kind::String => self.spelling(first.sym).starts_with(b"\""),
            _ => false,
        };
        let tokens = if direct { tokens } else { self.expand_isolated(tokens) };
        let first = *tokens.first()?;
        let spelling = self.spelling(first.sym);
        match first.kind {
            Kind::HeaderName => Some((spelling[1..spelling.len() - 1].to_vec(), true)),
            Kind::String if spelling.starts_with(b"\"") && spelling.len() >= 2 => {
                Some((spelling[1..spelling.len() - 1].to_vec(), false))
            }
            Kind::Lt => {
                let mut name = Vec::new();
                for (k, t) in tokens[1..].iter().enumerate() {
                    if t.kind == Kind::Gt {
                        return Some((name, true));
                    }
                    if k > 0 && spaced(t) {
                        name.push(b' ');
                    }
                    name.extend_from_slice(self.spelling(t.sym));
                }
                None
            }
            _ => None,
        }
    }

    /// `_Pragma ( string-literal )`. Returns false if the operand is not of that form, in
    /// which case `_Pragma` is left as it is.
    fn pragma_operator(&mut self, t: Token) -> bool {
        let open = self.expand_inner();
        if open.kind != Kind::LParen {
            self.diagnose(t.loc, Severity::Error, "_Pragma takes a parenthesized string literal".into());
            self.pending.push(open);
            return false;
        }
        let string = self.expand_inner();
        let close = if string.kind == Kind::String { self.expand_inner() } else { string };
        if string.kind != Kind::String || close.kind != Kind::RParen {
            self.diagnose(t.loc, Severity::Error, "_Pragma takes a parenthesized string literal".into());
            self.pending.push(close);
            return false;
        }
        // Destringize: drop the prefix and quotes, and the backslashes of \" and \\.
        let spelling = self.spelling(string.sym);
        let start = spelling.iter().position(|&b| b == b'"').unwrap_or(0) + 1;
        let inner = &spelling[start..spelling.len().saturating_sub(1).max(start)];
        let mut text = Vec::with_capacity(inner.len());
        let mut k = 0;
        while k < inner.len() {
            if inner[k] == b'\\' && matches!(inner.get(k + 1), Some(b'"' | b'\\')) {
                k += 1;
            }
            text.push(inner[k]);
            k += 1;
        }
        let expansion = self.unit.map.add_expansion(t.sym, t.loc);
        let scratch = self.unit.map.add_scratch(&text);
        let lexed = lex::lex_all(&text, 0, self.dialect, &mut self.s.interner);
        let mut operands = Vec::with_capacity(lexed.len());
        for x in lexed {
            let loc =
                self.unit.map.add_entry(Loc::scratch(scratch.scratch_offset() + x.loc.0 as usize), expansion);
            operands.push(Token { loc, flags: x.flags & SPACE, ..x });
        }
        let hash = Token::new(Kind::Hash, sym::HASH, t.loc, LINE_START);
        let keyword = Token::new(Kind::Ident, sym::PRAGMA, t.loc, 0);
        if let Some(out) = self.pragma(hash, keyword, operands) {
            // Finished: never replaced again, and returned before anything else.
            for mut x in out.into_iter().rev() {
                if x.kind == Kind::Ident {
                    x.hide = self.hides.add(x.hide, x.sym);
                }
                self.ready.push(x);
            }
        }
        true
    }

    /// Carries out a pragma that the preprocessor handles; returns the tokens to output
    /// for the others, as a `#pragma` line.
    pub(crate) fn pragma(
        &mut self,
        hash: Token,
        keyword: Token,
        mut operands: Vec<Token>,
    ) -> Option<Vec<Token>> {
        let word = |k: usize| operands.get(k).filter(|t| t.kind == Kind::Ident).map(|t| t.sym);
        let (first, second) = (word(0), word(1));
        let word = |k: usize| if k == 0 { first } else { second };
        match word(0) {
            Some(sym::ONCE) => {
                if self.frames.len() <= 1 {
                    self.diagnose(hash.loc, Severity::Warning, "#pragma once in main file".into());
                } else if let Some(file) = self.frames.last().map(|f| f.file) {
                    self.mark_once(file);
                }
                return None;
            }
            Some(sym::PUSH_MACRO | sym::POP_MACRO) => {
                self.poison();
                let name = operands.get(2).filter(|t| t.kind == Kind::String).map(|t| {
                    let s = self.spelling(t.sym);
                    s[1..s.len().saturating_sub(1).max(1)].to_vec()
                });
                if let Some(name) = name {
                    let name = self.s.interner.intern(&name);
                    if word(0) == Some(sym::PUSH_MACRO) {
                        let def = self.defs.get(name.index()).and_then(Clone::clone);
                        self.pushed.entry(name).or_default().push(def);
                    } else if let Some(def) = self.pushed.get_mut(&name).and_then(Vec::pop) {
                        self.set_macro(name, def);
                    }
                }
                return None;
            }
            Some(sym::GCC) => match word(1) {
                Some(sym::POISON | sym::DEPENDENCY) => return None,
                Some(sym::SYSTEM_HEADER) => {
                    // GCC ignores it in the main file.
                    if self.frames.len() > 1 {
                        self.set_system(true);
                    }
                    return None;
                }
                Some(w @ (sym::WARNING | sym::ERROR)) => {
                    let severity = if w == sym::ERROR { Severity::Error } else { Severity::Warning };
                    let message: String = operands[2..].iter().map(|t| self.name_text(t.sym)).collect();
                    self.diagnose(hash.loc, severity, message);
                    return None;
                }
                _ => {}
            },
            Some(w) => {
                let expand = matches!(self.spelling(w), b"redefine_extname" | b"message")
                    || self.openmp && self.spelling(w) == b"omp";
                if expand {
                    let rest = operands.split_off(1);
                    operands.extend(self.expand_isolated(rest));
                }
            }
            None => {}
        }
        let mut out = Vec::with_capacity(operands.len() + 2);
        out.push(Token { flags: LINE_START | DIRECTIVE, ..hash });
        out.push(Token { flags: DIRECTIVE, ..keyword });
        for (k, x) in operands.into_iter().enumerate() {
            let space = if k == 0 || spaced(&x) { SPACE } else { 0 };
            out.push(Token { flags: space | DIRECTIVE, ..x });
        }
        Some(out)
    }
}
