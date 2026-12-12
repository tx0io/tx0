//! The shell grammar as far as the rules read it: simple commands between operators, and
//! the patterns of `case` branches, which would otherwise read as commands joined by `|`.

use tx0_syntax::Parser;

use crate::kind::*;

pub(crate) fn script(p: &mut Parser<'_>) {
    // The `case` commands that are open, and whether a pattern comes next.
    let mut cases = 0usize;
    let mut pattern_next = false;
    while !p.at_eof() {
        if p.at(NEWLINE) || p.at(HEREDOC_BODY) {
            p.bump();
            continue;
        }
        if pattern_next {
            pattern_next = false;
            if p.at(WORD) && p.current_text() == b"esac" {
                cases -= 1;
                command(p);
            } else {
                pattern(p);
            }
            continue;
        }
        if p.at(CASE_END) {
            p.bump();
            pattern_next = cases > 0;
            continue;
        }
        if p.at(WORD) || p.at(REDIRECT) {
            let first = p.current_text();
            if first == b"case" {
                case_head(p);
                cases += 1;
                pattern_next = true;
            } else {
                if first == b"esac" {
                    cases = cases.saturating_sub(1);
                }
                command(p);
            }
            continue;
        }
        p.bump();
    }
}

/// The words and redirections of a simple command.
fn command(p: &mut Parser<'_>) {
    let m = p.start();
    while p.at(WORD) || p.at(REDIRECT) {
        p.bump();
    }
    m.complete(p, COMMAND);
}

/// `case WORD in`, as a command of its own, so that a pattern on the same line is not one
/// of its words.
fn case_head(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    if p.at(WORD) {
        p.bump();
    }
    if p.at(WORD) && p.current_text() == b"in" {
        p.bump();
    }
    m.complete(p, COMMAND);
}

/// `(a | b)` or `a | b)`: the patterns of a branch, up to its `)`.
fn pattern(p: &mut Parser<'_>) {
    let m = p.start();
    p.eat(L_PAREN);
    while !p.at_eof() && !p.at(R_PAREN) && !p.at(NEWLINE) {
        p.bump();
    }
    p.eat(R_PAREN);
    m.complete(p, PATTERN);
}
