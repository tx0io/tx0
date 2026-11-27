//! Assertions, a GNU extension: `#assert pred(answer)`, `#unassert pred(answer)` or
//! `#unassert pred`, and `#pred(answer)` or `#pred` in `#if`.
//!
//! A predicate has a list of answers, each a list of tokens. Predicates live apart from
//! macros, and neither predicates nor answers are replaced. Two answers are the same when
//! their tokens have the same spellings and, after the first, the same whitespace before
//! them, as GCC compares them. The profile predefines some, such as `#cpu(x86_64)`.
//!
//! A header that asserts, unasserts or tests an assertion is not cached.

use crate::Severity;
use crate::intern::{Sym, sym};
use crate::pp::Pp;
use crate::token::{Kind, LINE_START, Loc, SPACE, Token};

/// An answer: the spelling of each token and whether whitespace comes before it, never for
/// the first.
pub(crate) type Answer = Vec<(Sym, bool)>;

impl Pp<'_> {
    /// `#assert` and, without `assert`, `#unassert`.
    pub(crate) fn do_assert(&mut self, hash: Token, tokens: &[Token], assert: bool) {
        self.poison();
        let name = if assert { "#assert" } else { "#unassert" };
        self.deprecated(hash.loc, &format!("{name} is a deprecated GCC extension"));
        let mut rest = tokens.iter().copied();
        let Some((pred, answer)) = self.read_assertion(&mut || rest.next(), hash.loc, assert) else {
            return;
        };
        if rest.next().is_some() {
            self.diagnose(hash.loc, Severity::Warning, format!("extra tokens at end of {name} directive"));
        }
        let answers = self.assertions.entry(pred).or_default();
        match (assert, answer) {
            (true, Some(answer)) => {
                if !answers.contains(&answer) {
                    answers.push(answer);
                }
            }
            (false, Some(answer)) => answers.retain(|a| *a != answer),
            _ => answers.clear(),
        }
        if answers.is_empty() {
            self.assertions.remove(&pred);
        }
    }

    /// `#pred` or `#pred(answer)` in `#if`, after the `#`: 1 if the predicate has the
    /// answer, or any answer, and 0 otherwise.
    pub(crate) fn assertion_operator(&mut self, hash: Token) -> u64 {
        self.poison();
        self.deprecated(hash.loc, "assertions are a deprecated extension");
        let pred = self.next_raw();
        if pred.kind != Kind::Ident {
            let message = if pred.kind == Kind::Eof {
                "assertion without predicate"
            } else {
                "predicate must be an identifier"
            };
            self.diagnose(hash.loc, Severity::Error, message.into());
            self.pending.push(pred);
            return 0;
        }
        // The answer is optional here: the token after the predicate is put back when it
        // is not `(`.
        let open = self.next_raw();
        let answer = if open.kind == Kind::LParen {
            let mut tokens = vec![pred, open];
            loop {
                let x = self.next_raw();
                if x.kind == Kind::Eof {
                    self.pending.push(x);
                    break;
                }
                tokens.push(x);
                if x.kind == Kind::RParen {
                    break;
                }
            }
            let mut rest = tokens.into_iter();
            match self.read_assertion(&mut || rest.next(), hash.loc, true) {
                Some((_, answer)) => answer,
                None => return 0,
            }
        } else {
            self.pending.push(open);
            None
        };
        let answers = self.assertions.get(&pred.sym);
        u64::from(match answer {
            Some(answer) => answers.is_some_and(|a| a.contains(&answer)),
            None => answers.is_some_and(|a| !a.is_empty()),
        })
    }

    /// GCC's warning about assertions, which it gives outside system headers and the
    /// predefined text.
    fn deprecated(&mut self, loc: Loc, message: &str) {
        if self.frames.last().is_some_and(|f| !f.discard && !f.system) {
            self.diagnose(loc, Severity::Warning, message.to_owned());
        }
    }

    /// Reads `pred` or `pred ( answer )`; the answer is required with `need_answer`.
    fn read_assertion(
        &mut self,
        next: &mut dyn FnMut() -> Option<Token>,
        loc: Loc,
        need_answer: bool,
    ) -> Option<(Sym, Option<Answer>)> {
        let Some(pred) = next() else {
            self.diagnose(loc, Severity::Error, "assertion without predicate".into());
            return None;
        };
        if pred.kind != Kind::Ident || pred.sym == sym::DEFINED {
            self.diagnose(pred.loc, Severity::Error, "predicate must be an identifier".into());
            return None;
        }
        match next() {
            Some(t) if t.kind == Kind::LParen => {}
            None if !need_answer => return Some((pred.sym, None)),
            _ => {
                self.diagnose(pred.loc, Severity::Error, "missing '(' after predicate".into());
                return None;
            }
        }
        let mut answer = Answer::new();
        loop {
            match next() {
                Some(t) if t.kind == Kind::RParen => break,
                Some(t) => {
                    let space = !answer.is_empty() && t.flags & (SPACE | LINE_START) != 0;
                    answer.push((t.sym, space));
                }
                None => {
                    self.diagnose(loc, Severity::Error, "missing ')' to complete answer".into());
                    return None;
                }
            }
        }
        if answer.is_empty() {
            self.diagnose(loc, Severity::Error, "predicate's answer is empty".into());
            return None;
        }
        Some((pred.sym, Some(answer)))
    }
}
