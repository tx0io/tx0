//! Directives.

use std::sync::Arc;

use crate::config::{EmbedMode, MacroDump};
use crate::expr;
use crate::intern::sym;
use crate::macros::{Macro, NOT_PARAM, Shape};
use crate::map::LineMark;
use crate::pp::{Cond, Frame, Guard, Pp};
use crate::token::{DIRECTIVE, Kind, LINE_START, Loc, SPACE, Token, small};
use crate::{Severity, Sym};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Conditional {
    If,
    Ifdef,
    Ifndef,
    Elif,
    Elifdef,
    Elifndef,
    Else,
    Endif,
}

fn conditional(name: &[u8]) -> Option<Conditional> {
    Some(match name {
        b"if" => Conditional::If,
        b"ifdef" => Conditional::Ifdef,
        b"ifndef" => Conditional::Ifndef,
        b"elif" => Conditional::Elif,
        b"elifdef" => Conditional::Elifdef,
        b"elifndef" => Conditional::Elifndef,
        b"else" => Conditional::Else,
        b"endif" => Conditional::Endif,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum IncludeKind {
    Include,
    Next,
    Import,
}

/// The name of `#ifndef X` or `#if !defined X` or `#if !defined(X)`.
fn guard_name(kind: Conditional, tokens: &[Token]) -> Option<Sym> {
    let ident = |t: &Token| (t.kind == Kind::Ident).then_some(t.sym);
    match (kind, tokens) {
        (Conditional::Ifndef, [name]) => ident(name),
        (Conditional::If, [bang, defined, name])
            if bang.kind == Kind::Bang && defined.is_ident(sym::DEFINED) =>
        {
            ident(name)
        }
        (Conditional::If, [bang, defined, open, name, close])
            if bang.kind == Kind::Bang
                && defined.is_ident(sym::DEFINED)
                && open.kind == Kind::LParen
                && close.kind == Kind::RParen =>
        {
            ident(name)
        }
        _ => None,
    }
}

/// The frame of the file whose directive is read; directives are only read inside a file.
fn current(frames: &mut [Frame]) -> &mut Frame {
    frames.last_mut().expect("a directive is read inside a file")
}

impl Pp<'_> {
    fn rest_of_line(&mut self) -> Vec<Token> {
        let frame = current(&mut self.frames);
        frame.lexer.rest_of_line(&mut self.s.interner)
    }

    fn skip_rest_of_line(&mut self) {
        let frame = current(&mut self.frames);
        frame.lexer.skip_rest_of_line();
    }

    fn text_of(&self, tokens: &[Token]) -> String {
        let mut out = String::new();
        for (k, t) in tokens.iter().enumerate() {
            if k > 0 && t.flags & SPACE != 0 {
                out.push(' ');
            }
            out.push_str(&String::from_utf8_lossy(self.spelling(t.sym)));
        }
        out
    }

    /// Carries out the directive that starts with `hash`.
    pub(crate) fn directive(&mut self, hash: Token) {
        let frame = current(&mut self.frames);
        let was_start = frame.guard == Guard::Start;
        if matches!(frame.guard, Guard::Start | Guard::After(_)) {
            frame.guard = Guard::No;
        }
        let name = frame.lexer.peek(&mut self.s.interner);
        if name.kind == Kind::Eof || name.flags & LINE_START != 0 {
            return;
        }
        frame.lexer.next(&mut self.s.interner);
        if name.kind == Kind::Number {
            // GCC's line markers, `# 33 "file" 1`.
            let mut tokens = vec![name];
            tokens.extend(self.rest_of_line());
            self.do_line(hash, &tokens, true);
            return;
        }
        if name.kind != Kind::Ident {
            self.diagnose(name.loc, Severity::Error, "invalid preprocessing directive".into());
            self.skip_rest_of_line();
            return;
        }
        let spelling = self.spelling(name.sym).to_vec();
        if let Some(kind) = conditional(&spelling) {
            self.do_conditional(hash, kind, was_start);
            return;
        }
        match spelling.as_slice() {
            b"define" => self.do_define(),
            b"undef" => {
                let tokens = self.rest_of_line();
                match tokens.first() {
                    Some(t) if t.kind == Kind::Ident => {
                        self.set_macro(t.sym, None);
                        if matches!(self.config.macro_dump, MacroDump::Names | MacroDump::Definitions) {
                            self.dump_directive(hash, b"undef", vec![*t]);
                        }
                    }
                    _ => self.diagnose(
                        hash.loc,
                        Severity::Error,
                        "no macro name given in #undef directive".into(),
                    ),
                }
            }
            b"include" => self.do_include(hash, IncludeKind::Include),
            b"include_next" => self.do_include(hash, IncludeKind::Next),
            b"import" => self.do_include(hash, IncludeKind::Import),
            b"line" => {
                let tokens = self.rest_of_line();
                let tokens = self.expand_isolated(tokens);
                self.do_line(hash, &tokens, false);
            }
            b"error" | b"warning" => {
                let tokens = self.rest_of_line();
                let severity = if spelling == b"error" { Severity::Error } else { Severity::Warning };
                let message = format!("#{} {}", String::from_utf8_lossy(&spelling), self.text_of(&tokens));
                self.diagnose(hash.loc, severity, message);
            }
            b"pragma" => {
                let operands = self.rest_of_line();
                if let Some(out) = self.pragma(hash, name, operands) {
                    for t in out {
                        self.emit(t);
                    }
                }
            }
            b"ident" | b"sccs" => {
                // The string only; GCC drops anything after it.
                let operands = self.rest_of_line();
                if let Some(&string) = operands.first().filter(|t| t.kind == Kind::String) {
                    self.emit(Token { flags: LINE_START | DIRECTIVE, ..hash });
                    self.emit(Token { flags: DIRECTIVE, ..name });
                    self.emit(Token { flags: SPACE | DIRECTIVE, ..string });
                }
            }
            b"embed" => self.do_embed(hash),
            b"assert" | b"unassert" => {
                let tokens = self.rest_of_line();
                self.do_assert(hash, &tokens, spelling == b"assert");
            }
            _ => {
                let message =
                    format!("invalid preprocessing directive #{}", String::from_utf8_lossy(&spelling));
                self.diagnose(name.loc, Severity::Error, message);
                self.skip_rest_of_line();
            }
        }
    }

    fn do_conditional(&mut self, hash: Token, kind: Conditional, was_start: bool) {
        match kind {
            Conditional::If | Conditional::Ifdef | Conditional::Ifndef => {
                let tokens = self.rest_of_line();
                let candidate = if was_start { guard_name(kind, &tokens) } else { None };
                let value = match kind {
                    Conditional::If => self.eval_condition(tokens, hash.loc),
                    _ => match tokens.first() {
                        Some(t) if t.kind == Kind::Ident => {
                            self.is_defined(t.sym) == (kind == Conditional::Ifdef)
                        }
                        _ => {
                            self.diagnose(hash.loc, Severity::Error, "no macro name given".into());
                            false
                        }
                    },
                };
                let frame = current(&mut self.frames);
                frame.conds.push(Cond { taken: value, seen_else: false, loc: hash.loc });
                if let Some(name) = candidate {
                    frame.guard = Guard::Inside(name, frame.conds.len() - 1);
                }
                if !value {
                    self.skip_group();
                }
            }
            Conditional::Endif => {
                self.skip_rest_of_line();
                let frame = current(&mut self.frames);
                if frame.conds.pop().is_none() {
                    self.diagnose(hash.loc, Severity::Error, "#endif without #if".into());
                    return;
                }
                if let Guard::Inside(name, depth) = frame.guard
                    && depth == frame.conds.len()
                {
                    frame.guard = Guard::After(name);
                }
            }
            _ => {
                // The group that ends here was taken: the rest of the conditional is not.
                self.skip_rest_of_line();
                let frame = current(&mut self.frames);
                let depth = frame.conds.len();
                let Some(cond) = frame.conds.last_mut() else {
                    self.diagnose(hash.loc, Severity::Error, "#else or #elif without #if".into());
                    return;
                };
                let after_else = cond.seen_else;
                if kind == Conditional::Else {
                    cond.seen_else = true;
                }
                cond.taken = true;
                if let Guard::Inside(_, d) = frame.guard
                    && d + 1 == depth
                {
                    frame.guard = Guard::No;
                }
                if after_else {
                    self.diagnose(hash.loc, Severity::Error, "#else or #elif after #else".into());
                }
                self.skip_group();
            }
        }
    }

    /// Skips the lines of a group that is not taken, up to the directive that ends it and
    /// starts a group that is, or ends the conditional.
    fn skip_group(&mut self) {
        let mut depth = 0usize;
        loop {
            let frame = current(&mut self.frames);
            if !frame.lexer.next_directive_line() {
                return;
            }
            let kind = conditional(frame.lexer.directive_name());
            match kind {
                Some(Conditional::If | Conditional::Ifdef | Conditional::Ifndef) => {
                    depth += 1;
                    frame.lexer.skip_line();
                }
                Some(Conditional::Endif) => {
                    frame.lexer.skip_line();
                    if depth > 0 {
                        depth -= 1;
                        continue;
                    }
                    frame.conds.pop();
                    if let Guard::Inside(name, d) = frame.guard
                        && d == frame.conds.len()
                    {
                        frame.guard = Guard::After(name);
                    }
                    return;
                }
                Some(kind) if depth == 0 => {
                    let level = frame.conds.len();
                    if let Guard::Inside(_, d) = frame.guard
                        && d + 1 == level
                    {
                        frame.guard = Guard::No;
                    }
                    let Some(cond) = frame.conds.last_mut() else { return };
                    let loc = cond.loc;
                    if cond.seen_else {
                        frame.lexer.skip_line();
                        self.diagnose(loc, Severity::Error, "#else or #elif after #else".into());
                        continue;
                    }
                    if kind == Conditional::Else {
                        cond.seen_else = true;
                    }
                    if cond.taken {
                        frame.lexer.skip_line();
                        continue;
                    }
                    let value = if kind == Conditional::Else {
                        frame.lexer.skip_line();
                        true
                    } else {
                        {
                            let tokens = frame.lexer.rest_of_line(&mut self.s.interner);
                            match kind {
                                Conditional::Elif => self.eval_condition(tokens, loc),
                                _ => match tokens.first() {
                                    Some(t) if t.kind == Kind::Ident => {
                                        self.is_defined(t.sym) == (kind == Conditional::Elifdef)
                                    }
                                    _ => false,
                                },
                            }
                        }
                    };
                    if value {
                        let frame = current(&mut self.frames);
                        if let Some(cond) = frame.conds.last_mut() {
                            cond.taken = true;
                        }
                        return;
                    }
                }
                _ => frame.lexer.skip_line(),
            }
        }
    }

    fn eval_condition(&mut self, tokens: Vec<Token>, loc: Loc) -> bool {
        if tokens.is_empty() {
            self.diagnose(loc, Severity::Error, "#if with no expression".into());
            return false;
        }
        self.in_if = true;
        let expanded = self.expand_isolated(tokens);
        self.in_if = false;
        let unsigned_char = self.char_unsigned();
        let context = expr::Context { interner: &self.s.interner, c23: self.c23, unsigned_char };
        match expr::evaluate(&expanded, &context) {
            Ok(value) => value != 0,
            Err(message) => {
                self.diagnose(loc, Severity::Error, message);
                false
            }
        }
    }

    fn char_unsigned(&mut self) -> bool {
        let name = self.s.interner.intern(b"__CHAR_UNSIGNED__");
        self.defs.get(name.index()).is_some_and(Option::is_some)
    }

    #[allow(clippy::too_many_lines, reason = "the steps of reading a definition, in order")]
    fn do_define(&mut self) {
        let tokens = self.rest_of_line();
        let Some(&name) = tokens.first() else {
            let loc = self.frames.last().map_or(Loc(0), |f| Loc(small(f.lexer.text().len())));
            self.diagnose(loc, Severity::Error, "no macro name given in #define directive".into());
            return;
        };
        if name.kind != Kind::Ident || name.sym == sym::DEFINED {
            self.diagnose(name.loc, Severity::Error, "macro names must be identifiers".into());
            return;
        }
        let mut i = 1;
        let mut shape = Shape::Object;
        if tokens.get(1).is_some_and(|t| t.kind == Kind::LParen && t.flags & SPACE == 0) {
            let mut params = Vec::new();
            let mut variadic = false;
            i = 2;
            loop {
                let Some(t) = tokens.get(i) else {
                    self.diagnose(name.loc, Severity::Error, "missing ')' in macro parameter list".into());
                    return;
                };
                i += 1;
                match t.kind {
                    Kind::RParen if params.is_empty() && !variadic => break,
                    Kind::Ident if !variadic => {
                        if params.contains(&t.sym) {
                            self.diagnose(t.loc, Severity::Error, "duplicate macro parameter".into());
                            return;
                        }
                        params.push(t.sym);
                        if tokens.get(i).is_some_and(|t| t.kind == Kind::Ellipsis) {
                            variadic = true;
                            i += 1;
                        }
                    }
                    Kind::Ellipsis if !variadic => {
                        params.push(sym::VA_ARGS);
                        variadic = true;
                    }
                    _ => {
                        self.diagnose(t.loc, Severity::Error, "expected a parameter name".into());
                        return;
                    }
                }
                match tokens.get(i).map(|t| t.kind) {
                    Some(Kind::Comma) if !variadic => i += 1,
                    Some(Kind::RParen) => {
                        i += 1;
                        break;
                    }
                    _ => {
                        self.diagnose(
                            name.loc,
                            Severity::Error,
                            "expected ',' or ')' in parameter list".into(),
                        );
                        return;
                    }
                }
            }
            shape = Shape::Function { params, variadic };
        }
        let mut body: Vec<Token> = tokens[i..].to_vec();
        // `## ##` is one operator, as in GCC.
        body.dedup_by(|b, a| a.kind == Kind::HashHash && b.kind == Kind::HashHash);
        if let Some(first) = body.first_mut() {
            first.flags &= !(SPACE | LINE_START);
        }
        let param_index: Vec<u16> = match &shape {
            Shape::Function { params, .. } => body
                .iter()
                .map(|t| {
                    if t.kind == Kind::Ident {
                        params
                            .iter()
                            .position(|p| *p == t.sym)
                            .and_then(|p| u16::try_from(p).ok())
                            .unwrap_or(NOT_PARAM)
                    } else {
                        NOT_PARAM
                    }
                })
                .collect(),
            _ => vec![NOT_PARAM; body.len()],
        };
        if body.first().is_some_and(|t| t.kind == Kind::HashHash)
            || body.len() > 1 && body.last().is_some_and(|t| t.kind == Kind::HashHash)
        {
            self.diagnose(
                name.loc,
                Severity::Error,
                "'##' cannot appear at either end of a macro expansion".into(),
            );
            return;
        }
        if body.len() == 1 && body[0].kind == Kind::HashHash {
            self.diagnose(
                name.loc,
                Severity::Error,
                "'##' cannot appear at either end of a macro expansion".into(),
            );
            return;
        }
        if let Shape::Function { variadic, .. } = &shape {
            for (k, t) in body.iter().enumerate() {
                if t.kind == Kind::Hash
                    && param_index.get(k + 1) == Some(&NOT_PARAM)
                    && !(*variadic && body.get(k + 1).is_some_and(|n| n.is_ident(sym::VA_OPT)))
                {
                    self.diagnose(t.loc, Severity::Error, "'#' is not followed by a macro parameter".into());
                    return;
                }
            }
        }
        let def = Macro { name: name.sym, shape, body, params: param_index, loc: name.loc };
        if matches!(self.config.macro_dump, MacroDump::Names | MacroDump::Definitions) {
            let names_only = self.config.macro_dump == MacroDump::Names;
            let tokens = self.definition_tokens(&def, names_only);
            self.dump_directive(name, b"define", tokens);
        }
        self.set_macro(name.sym, Some(Arc::new(def)));
    }

    /// The tokens of a definition after `#define`: the name, the parameters and the body.
    pub(crate) fn definition_tokens(&mut self, def: &Macro, names_only: bool) -> Vec<Token> {
        let at = def.loc;
        let mut out = vec![Token::new(Kind::Ident, def.name, at, 0)];
        if names_only {
            return out;
        }
        if let Shape::Function { params, variadic } = &def.shape {
            let punct =
                |pp: &mut Self, text: &[u8], kind: Kind| Token::new(kind, pp.s.interner.intern(text), at, 0);
            out.push(punct(self, b"(", Kind::LParen));
            for (k, &param) in params.iter().enumerate() {
                if k > 0 {
                    out.push(punct(self, b",", Kind::Comma));
                }
                if param != sym::VA_ARGS {
                    out.push(Token::new(Kind::Ident, param, at, 0));
                }
                if *variadic && k + 1 == params.len() {
                    out.push(punct(self, b"...", Kind::Ellipsis));
                }
            }
            out.push(punct(self, b")", Kind::RParen));
        }
        for (k, t) in def.body.iter().enumerate() {
            let space = if k == 0 { SPACE } else { t.flags & SPACE };
            out.push(Token { flags: space, hide: 0, ..*t });
        }
        out
    }

    /// Puts `#name operands` in the output as a line of its own, also while the
    /// predefined macros are read, as GCC's `-d` options show them.
    pub(crate) fn dump_directive(&mut self, at: Token, name: &[u8], operands: Vec<Token>) {
        let keyword = self.s.interner.intern(name);
        self.unit.tokens.push(Token::new(Kind::Hash, sym::HASH, at.loc, LINE_START | DIRECTIVE));
        self.unit.tokens.push(Token::new(Kind::Ident, keyword, at.loc, DIRECTIVE));
        for (k, t) in operands.into_iter().enumerate() {
            let space = if k == 0 { SPACE } else { t.flags & SPACE };
            self.unit.tokens.push(Token { flags: space | DIRECTIVE, hide: 0, ..t });
        }
    }

    fn do_include(&mut self, hash: Token, kind: IncludeKind) {
        let frame = current(&mut self.frames);
        let header = frame.lexer.header_name(&mut self.s.interner);
        let mut tokens: Vec<Token> = header.into_iter().collect();
        tokens.extend(self.rest_of_line());
        let Some((name, angle)) = self.header_spec(tokens) else {
            self.diagnose(hash.loc, Severity::Error, "#include expects \"FILENAME\" or <FILENAME>".into());
            return;
        };
        let Some((file, path, dir_index)) = self.find_include(&name, angle, kind == IncludeKind::Next) else {
            let message = format!("{}: No such file or directory", String::from_utf8_lossy(&name));
            self.diagnose(hash.loc, Severity::Fatal, message);
            return;
        };
        if self.config.dump_includes && !self.frames.last().is_some_and(|f| f.discard) {
            let mut spelled = Vec::with_capacity(name.len() + 2);
            spelled.push(if angle { b'<' } else { b'"' });
            spelled.extend_from_slice(&name);
            spelled.push(if angle { b'>' } else { b'"' });
            let header = Token::new(
                if angle { Kind::HeaderName } else { Kind::String },
                self.s.interner.intern(&spelled),
                hash.loc,
                0,
            );
            let keyword = match kind {
                IncludeKind::Include => &b"include"[..],
                IncludeKind::Next => b"include_next",
                IncludeKind::Import => b"import",
            };
            self.dump_directive(hash, keyword, vec![header]);
        }
        if self.collecting > 0 {
            self.include_in_arguments(file, path, dir_index, hash.loc, kind == IncludeKind::Import);
        } else {
            self.enter_include(file, path, dir_index, Some(hash.loc), kind == IncludeKind::Import);
        }
    }

    /// `#line`, or with `marker` a line marker `# 33 "file" 1 3`, whose flag 3 says
    /// that a system header follows.
    fn do_line(&mut self, hash: Token, tokens: &[Token], marker: bool) {
        // GCC keeps line numbers in 32 bits; a larger one wraps, with a warning.
        let number = tokens.first().filter(|t| t.kind == Kind::Number).and_then(|t| {
            let s = self.spelling(t.sym);
            let digits = s.iter().all(u8::is_ascii_digit).then_some(s)?;
            let wide =
                digits.iter().fold(0u64, |n, d| n.saturating_mul(10).saturating_add(u64::from(d - b'0')));
            let line = digits.iter().fold(0u32, |n, d| n.wrapping_mul(10).wrapping_add(u32::from(d - b'0')));
            Some((line, wide != u64::from(line)))
        });
        let Some((line, wrapped)) = number else {
            self.diagnose(
                hash.loc,
                Severity::Error,
                "#line directive requires a simple digit sequence".into(),
            );
            return;
        };
        if wrapped {
            self.diagnose(hash.loc, Severity::Warning, "line number out of range".into());
        }
        let name = tokens.get(1).filter(|t| t.kind == Kind::String).map(|t| {
            let s = self.spelling(t.sym);
            let inner = &s[1..s.len().saturating_sub(1).max(1)];
            let mut out = Vec::with_capacity(inner.len());
            let mut k = 0;
            while k < inner.len() {
                if inner[k] == b'\\' && k + 1 < inner.len() {
                    k += 1;
                }
                out.push(inner[k]);
                k += 1;
            }
            out
        });
        let name = name.map(|n| self.s.interner.intern(&n));
        let physical = i64::from(self.physical_line(hash.loc));
        let frame = current(&mut self.frames);
        frame.line_delta = i64::from(line) - (physical + 1);
        if let Some(name) = name {
            frame.presumed = name;
        }
        self.unit.map.line_marks.push(LineMark { at: hash.loc, line, name });
        if marker {
            let system =
                tokens.iter().skip(2).any(|t| t.kind == Kind::Number && self.spelling(t.sym) == b"3");
            self.set_system(system);
        }
    }

    /// `#embed`: the bytes of a resource as integer constants separated by commas.
    fn do_embed(&mut self, hash: Token) {
        let frame = current(&mut self.frames);
        let header = frame.lexer.header_name(&mut self.s.interner);
        let mut tokens: Vec<Token> = header.into_iter().collect();
        tokens.extend(self.rest_of_line());
        let Some(embed) = self.parse_embed(tokens, hash.loc) else { return };
        let Some((file, path, _)) = self.find_include(&embed.name, embed.angle, false) else {
            let message = format!("{}: No such file or directory", String::from_utf8_lossy(&embed.name));
            self.diagnose(hash.loc, Severity::Fatal, message);
            return;
        };
        let text = self.s.files.get(file).text.clone();
        let bytes = embed.bytes(&text);
        let at = embed.loc;
        let mut out = Vec::new();
        if bytes.is_empty() {
            out = embed.if_empty;
        } else {
            out.extend(embed.prefix);
            match self.embed_mode() {
                EmbedMode::Tokens => {
                    for (k, b) in bytes.iter().enumerate() {
                        if k > 0 {
                            out.push(Token::new(Kind::Comma, sym::COMMA, at, 0));
                        }
                        let number = self.s.interner.intern(b.to_string().as_bytes());
                        out.push(Token::new(Kind::Number, number, at, if k == 0 { SPACE } else { 0 }));
                    }
                }
                EmbedMode::Opaque => {
                    let quoted = crate::expand::quote(path.as_os_str().as_encoded_bytes());
                    let sym = self.s.interner.intern(&quoted);
                    out.push(Token::new(Kind::Other, sym, at, SPACE));
                }
            }
            out.extend(embed.suffix);
        }
        // Read next, as GCC does: the parameters are replaced, and inside the arguments of
        // a macro, the tokens are part of them.
        self.pending.extend(out.into_iter().rev());
    }

    /// `__has_embed (...)`: 0 if the resource is not found or a parameter is not known, 2
    /// if it is empty, 1 otherwise.
    pub(crate) fn has_embed(&mut self, tokens: Vec<Token>) -> u64 {
        let loc = tokens.first().map_or(Loc(0), |t| t.loc);
        let Some(embed) = self.parse_embed(tokens, loc) else { return 0 };
        if embed.unknown {
            return 0;
        }
        let Some((file, _, _)) = self.find_include(&embed.name, embed.angle, false) else { return 0 };
        let text = self.s.files.get(file).text.clone();
        if embed.bytes(&text).is_empty() { 2 } else { 1 }
    }

    fn parse_embed(&mut self, tokens: Vec<Token>, loc: Loc) -> Option<Embed> {
        let first = *tokens.first()?;
        let direct = first.kind == Kind::HeaderName || first.kind == Kind::String;
        let tokens = if direct { tokens } else { self.expand_isolated(tokens) };
        let (name_len, (name, angle)) = match tokens.first()?.kind {
            Kind::Lt => {
                let end = tokens.iter().position(|t| t.kind == Kind::Gt)?;
                (end + 1, self.header_spec(tokens[..=end].to_vec())?)
            }
            _ => (1, self.header_spec(tokens[..1].to_vec())?),
        };
        let mut embed = Embed {
            name,
            angle,
            limit: None,
            offset: 0,
            prefix: Vec::new(),
            suffix: Vec::new(),
            if_empty: Vec::new(),
            unknown: false,
            loc: tokens[0].loc,
        };
        let mut i = name_len;
        while i < tokens.len() {
            // A parameter name, possibly scoped as `gnu::offset`.
            let mut word = String::from_utf8_lossy(self.spelling(tokens[i].sym)).into_owned();
            i += 1;
            while i + 1 < tokens.len()
                && (tokens[i].kind == Kind::ColonColon
                    || tokens[i].kind == Kind::Colon && tokens[i + 1].kind == Kind::Colon)
            {
                i += if tokens[i].kind == Kind::ColonColon { 1 } else { 2 };
                word.push_str("::");
                word.push_str(&String::from_utf8_lossy(self.spelling(tokens.get(i)?.sym)));
                i += 1;
            }
            let mut operand = Vec::new();
            if tokens.get(i).is_some_and(|t| t.kind == Kind::LParen) {
                let mut depth = 0;
                i += 1;
                while let Some(&t) = tokens.get(i) {
                    i += 1;
                    match t.kind {
                        Kind::LParen => depth += 1,
                        Kind::RParen if depth == 0 => break,
                        Kind::RParen => depth -= 1,
                        _ => {}
                    }
                    operand.push(t);
                }
            }
            let word = word.trim_start_matches("__").trim_end_matches("__").to_owned();
            match word.as_str() {
                "limit" | "gnu::offset" | "clang::offset" => {
                    let value = self.constant(operand, loc)?;
                    if word == "limit" {
                        embed.limit = Some(value);
                    } else {
                        embed.offset = value;
                    }
                }
                "prefix" => embed.prefix = operand,
                "suffix" => embed.suffix = operand,
                "if_empty" => embed.if_empty = operand,
                _ => embed.unknown = true,
            }
        }
        Some(embed)
    }

    /// A constant expression in a parameter of `#embed`.
    fn constant(&mut self, tokens: Vec<Token>, loc: Loc) -> Option<u64> {
        self.in_if = true;
        let expanded = self.expand_isolated(tokens);
        self.in_if = false;
        let unsigned_char = self.char_unsigned();
        let context = expr::Context { interner: &self.s.interner, c23: self.c23, unsigned_char };
        match expr::evaluate(&expanded, &context) {
            Ok(v) => Some(v),
            Err(message) => {
                self.diagnose(loc, Severity::Error, message);
                None
            }
        }
    }
}

struct Embed {
    name: Vec<u8>,
    angle: bool,
    limit: Option<u64>,
    offset: u64,
    prefix: Vec<Token>,
    suffix: Vec<Token>,
    if_empty: Vec<Token>,
    unknown: bool,
    loc: Loc,
}

impl Embed {
    fn bytes<'t>(&self, text: &'t [u8]) -> &'t [u8] {
        let start = usize::try_from(self.offset).unwrap_or(usize::MAX).min(text.len());
        let rest = &text[start..];
        match self.limit {
            Some(limit) => &rest[..usize::try_from(limit).unwrap_or(usize::MAX).min(rest.len())],
            None => rest,
        }
    }
}
