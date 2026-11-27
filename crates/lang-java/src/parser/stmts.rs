//! Blocks and statements.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Done, P, decls, exprs, lookahead, types};
use crate::kind::*;

/// The body of a method, constructor or lambda.
pub(super) fn method_body(p: &mut P<'_, '_>) {
    block(p);
}

pub(super) fn block(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let indent = p.line_indent();
    if p.expect(L_BRACE) {
        block_statements(p, indent, false);
        p.expect(R_BRACE);
    }
    m.complete(p, BLOCK)
}

/// Statements up to a `}`, or with `group`, up to the next `case` or `default` of a
/// `switch`. `indent` is that of the line that opened the enclosing braces.
fn block_statements(p: &mut P<'_, '_>, indent: u32, group: bool) {
    let mut indented = false;
    loop {
        let end = match p.current() {
            R_BRACE => true,
            CASE_KW | DEFAULT_KW => group,
            kind => kind == SyntaxKind::EOF,
        };
        if end || p.at_block_end(indent, &mut indented) {
            break;
        }
        let before = p.pos();
        block_statement(p);
        if p.pos() == before {
            p.error_and_skip("statement expected", TokenSet::new(&[R_BRACE]));
        }
    }
}

/// Whether the current token can only start a statement.
pub(super) fn at_definite_statement(p: &P<'_, '_>) -> bool {
    matches!(
        p.current(),
        IF_KW
            | WHILE_KW
            | DO_KW
            | SWITCH_KW
            | RETURN_KW
            | TRY_KW
            | FOR_KW
            | ASSERT_KW
            | BREAK_KW
            | CONTINUE_KW
            | THROW_KW
    )
}

/// What a statement turned out to be, for the places where declarations are not allowed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Parsed {
    Statement,
    Declaration,
    Nothing,
}

/// A statement in a block, where local variables and classes may be declared.
fn block_statement(p: &mut P<'_, '_>) -> Parsed {
    if !p.enter() {
        return Parsed::Statement;
    }
    let parsed = block_statement_inner(p);
    p.leave();
    parsed
}

fn block_statement_inner(p: &mut P<'_, '_>) -> Parsed {
    match p.current() {
        R_BRACE | CASE_KW | DEFAULT_KW => return Parsed::Nothing,
        AT | FINAL_KW | ABSTRACT_KW | STRICTFP_KW => {
            let m = p.start();
            let modifiers = decls::local_modifiers(p);
            if decls::at_type_declaration(p) {
                decls::type_declaration(p, m, modifiers);
            } else {
                local_variable(p, m, true);
            }
            return Parsed::Declaration;
        }
        CLASS_KW | INTERFACE_KW | ENUM_KW => {
            let m = p.start();
            decls::type_declaration(p, m, decls::Modifiers::default());
            return Parsed::Declaration;
        }
        YIELD_KW if lookahead::yield_statement_ahead(p) => {
            let m = p.start();
            p.bump();
            exprs::expr(p);
            p.expect(SEMICOLON);
            m.complete(p, YIELD_STMT);
            return Parsed::Statement;
        }
        RECORD_KW if p.nth_at_set(1, NAME_TOKENS) => {
            let m = p.start();
            decls::type_declaration(p, m, decls::Modifiers::default());
            return Parsed::Declaration;
        }
        SEALED_KW if lookahead::sealed_modifier_ahead(p, p.pos() + 1, true) => {
            return local_sealed_class(p);
        }
        IDENT if p.non_sealed_at(p.pos()) && lookahead::sealed_modifier_ahead(p, p.pos() + 3, true) => {
            return local_sealed_class(p);
        }
        _ => {}
    }
    if p.at_set(NAME_TOKENS) && p.nth_at(1, COLON) {
        let m = p.start();
        p.bump_node(NAME);
        p.bump();
        statement(p);
        m.complete(p, LABELED_STMT);
        return Parsed::Statement;
    }
    if p.at_set(NAME_TOKENS.union(PRIMITIVE_TYPES)) && lookahead::local_variable_ahead(p) {
        let m = p.start();
        local_variable(p, m, true);
        return Parsed::Declaration;
    }
    simple_statement(p);
    Parsed::Statement
}

fn local_sealed_class(p: &mut P<'_, '_>) -> Parsed {
    p.error("sealed or non-sealed local classes are not allowed");
    let m = p.start();
    let modifiers = decls::local_modifiers(p);
    decls::type_declaration(p, m, modifiers);
    Parsed::Declaration
}

/// A local variable declaration from its type, after the modifiers that `m` precedes.
/// With `semicolon`, the declaration ends with `;`, as in a block.
fn local_variable(p: &mut P<'_, '_>, m: super::Marker, semicolon: bool) -> Done {
    let var = types::type_with(p, true).is_some_and(|parsed| parsed.var);
    local_declarators(p, var);
    if semicolon {
        p.expect(SEMICOLON);
    }
    m.complete(p, LOCAL_VAR_DECL)
}

/// The variables of a local declaration, after the type. `var` reports what the compiler
/// does not allow with `var`.
fn local_declarators(p: &mut P<'_, '_>, var: bool) {
    let mut count = 0;
    loop {
        count += 1;
        let m = p.start();
        let underscore = p.at(UNDERSCORE);
        decls::variable_name(p);
        if types::at_dims(p) {
            if var {
                p.error("`var` is not allowed as the element type of an array");
            }
            types::dims(p);
        }
        if p.eat(EQ) {
            decls::variable_initializer(p);
        } else if underscore && !p.at(COLON) {
            p.error("`=` expected");
        }
        if var && count == 2 {
            p.error("`var` is not allowed in a compound declaration");
        }
        m.complete(p, DECLARATOR);
        if !p.eat(COMMA) {
            break;
        }
    }
}

/// A statement where declarations are not allowed: the body of `if`, a loop or a label.
pub(super) fn statement(p: &mut P<'_, '_>) {
    let start = p.pos();
    if block_statement(p) == Parsed::Declaration {
        let _ = start;
        p.error("declarations are not allowed here; use a block");
    }
}

fn simple_statement(p: &mut P<'_, '_>) {
    match p.current() {
        L_BRACE => {
            block(p);
        }
        SEMICOLON => {
            p.bump_node(EMPTY_STMT);
        }
        IF_KW => if_stmt(p),
        WHILE_KW => {
            let m = p.start();
            p.bump();
            paren_condition(p);
            statement(p);
            m.complete(p, WHILE_STMT);
        }
        DO_KW => {
            let m = p.start();
            p.bump();
            statement(p);
            p.expect(WHILE_KW);
            paren_condition(p);
            p.expect(SEMICOLON);
            m.complete(p, DO_STMT);
        }
        FOR_KW => for_stmt(p),
        TRY_KW => try_stmt(p),
        SWITCH_KW => {
            let m = p.start();
            p.bump();
            paren_condition(p);
            switch_block(p, false);
            m.complete(p, SWITCH_STMT);
        }
        SYNCHRONIZED_KW => {
            let m = p.start();
            p.bump();
            paren_condition(p);
            block(p);
            m.complete(p, SYNCHRONIZED_STMT);
        }
        RETURN_KW => {
            let m = p.start();
            p.bump();
            if !p.at(SEMICOLON) {
                exprs::expr(p);
            }
            p.expect(SEMICOLON);
            m.complete(p, RETURN_STMT);
        }
        THROW_KW => {
            let m = p.start();
            p.bump();
            exprs::expr(p);
            p.expect(SEMICOLON);
            m.complete(p, THROW_STMT);
        }
        BREAK_KW | CONTINUE_KW => {
            let m = p.start();
            let kind = if p.at(BREAK_KW) { BREAK_STMT } else { CONTINUE_STMT };
            p.bump();
            if p.at_set(NAME_TOKENS) {
                p.bump();
            }
            p.expect(SEMICOLON);
            m.complete(p, kind);
        }
        ASSERT_KW => {
            let m = p.start();
            p.bump();
            exprs::expr(p);
            if p.eat(COLON) {
                exprs::expr(p);
            }
            p.expect(SEMICOLON);
            m.complete(p, ASSERT_STMT);
        }
        ELSE_KW | CATCH_KW | FINALLY_KW => {
            let message = match p.current() {
                ELSE_KW => "`else` without `if`",
                CATCH_KW => "`catch` without `try`",
                _ => "`finally` without `try`",
            };
            p.error(message);
            let m = p.start();
            p.bump();
            if p.at(L_PAREN) {
                p.skip_balanced();
            }
            if p.at(L_BRACE) {
                block(p);
            }
            m.complete(p, SyntaxKind::ERROR);
        }
        _ => expression_statement(p),
    }
}

/// `if`, where `else if` nests an `IF_STMT`. A long chain of them is parsed in a loop, so
/// that it is not limited like nesting.
fn if_stmt(p: &mut P<'_, '_>) {
    let mut open = Vec::new();
    loop {
        open.push(p.start());
        p.bump();
        paren_condition(p);
        statement(p);
        if p.eat(ELSE_KW) {
            if p.at(IF_KW) {
                continue;
            }
            statement(p);
        }
        break;
    }
    while let Some(m) = open.pop() {
        m.complete(p, IF_STMT);
    }
}

fn paren_condition(p: &mut P<'_, '_>) {
    if p.expect(L_PAREN) {
        exprs::expr(p);
        p.expect(R_PAREN);
    }
}

fn expression_statement(p: &mut P<'_, '_>) {
    if !exprs::at_expression_start(p) {
        p.error("statement expected");
        return;
    }
    let m = p.start();
    let start = p.pos();
    if let Some(expr) = exprs::expr(p) {
        check_statement_expression(p, expr, start);
    }
    p.expect(SEMICOLON);
    m.complete(p, EXPR_STMT);
}

/// Reports an expression that cannot stand as a statement, such as `a + 1;`.
fn check_statement_expression(p: &mut P<'_, '_>, expr: Done, start: usize) {
    let ok = match expr.kind() {
        ASSIGN_EXPR | METHOD_CALL | NEW_EXPR | POSTFIX_EXPR | SyntaxKind::ERROR => true,
        PREFIX_EXPR => matches!(p.kind_at(start), PLUS2 | MINUS2),
        _ => false,
    };
    if !ok {
        p.error("not a statement");
    }
}

fn for_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if !p.expect(L_PAREN) {
        statement(p);
        m.complete(p, FOR_STMT);
        return;
    }
    if !p.at(SEMICOLON) {
        let declaration = decls::at_modifier(p, decls::Place::Member)
            || p.at_set(NAME_TOKENS.union(PRIMITIVE_TYPES)) && lookahead::local_variable_ahead(p);
        if declaration {
            let init = p.start();
            let decl = p.start();
            decls::local_modifiers(p);
            let var = types::type_with(p, true).is_some_and(|parsed| parsed.var);
            let after_type = p.pos();
            let one_name = p.at_set(NAME_TOKENS.union(TokenSet::new(&[UNDERSCORE])))
                && matches!(p.nth(1), COLON | L_BRACK);
            if one_name && foreach_ahead(p) {
                let declarator = p.start();
                decls::variable_name(p);
                if types::at_dims(p) {
                    if var {
                        p.error("`var` is not allowed as the element type of an array");
                    }
                    types::dims(p);
                }
                declarator.complete(p, DECLARATOR);
                decl.complete(p, LOCAL_VAR_DECL);
                init.abandon(p);
                p.bump();
                exprs::expr(p);
                p.expect(R_PAREN);
                statement(p);
                m.complete(p, FOREACH_STMT);
                return;
            }
            let _ = after_type;
            local_declarators(p, var);
            decl.complete(p, LOCAL_VAR_DECL);
            init.complete(p, FOR_INIT);
        } else {
            let init = p.start();
            statement_expressions(p);
            if p.at(COLON) {
                p.error("a variable declaration is expected before `:`");
            }
            init.complete(p, FOR_INIT);
        }
    }
    p.expect(SEMICOLON);
    if !p.at(SEMICOLON) {
        exprs::expr(p);
    }
    p.expect(SEMICOLON);
    if !p.at(R_PAREN) {
        let update = p.start();
        statement_expressions(p);
        update.complete(p, FOR_UPDATE);
    }
    p.expect(R_PAREN);
    statement(p);
    m.complete(p, FOR_STMT);
}

/// Whether the variable at the current name is followed by `:`, after dimensions.
fn foreach_ahead(p: &P<'_, '_>) -> bool {
    let mut at = p.pos() + 1;
    while p.kind_at(at) == L_BRACK && p.kind_at(at + 1) == R_BRACK {
        at += 2;
    }
    p.kind_at(at) == COLON
}

fn statement_expressions(p: &mut P<'_, '_>) {
    loop {
        let start = p.pos();
        if let Some(expr) = exprs::expr(p) {
            check_statement_expression(p, expr, start);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
}

fn try_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    let resources = p.at(L_PAREN);
    if resources {
        let spec = p.start();
        p.bump();
        loop {
            if p.at(R_PAREN) {
                break;
            }
            let before = p.pos();
            resource(p);
            if p.pos() == before || !p.eat(SEMICOLON) {
                break;
            }
        }
        p.expect(R_PAREN);
        spec.complete(p, RESOURCE_SPEC);
    }
    block(p);
    let mut handlers = false;
    while p.at(CATCH_KW) {
        handlers = true;
        let c = p.start();
        p.bump();
        if p.expect(L_PAREN) {
            let param = p.start();
            decls::modifiers(p, decls::Place::Param);
            let ty = p.start();
            let first = types::ty(p);
            if p.at(PIPE) {
                while p.eat(PIPE) {
                    types::ty(p);
                }
                ty.complete(p, UNION_TYPE);
            } else {
                ty.abandon(p);
            }
            if first.is_some() {
                decls::variable_name(p);
                if types::at_dims(p) {
                    types::dims(p);
                }
            }
            param.complete(p, PARAM);
            p.expect(R_PAREN);
        }
        block(p);
        c.complete(p, CATCH_CLAUSE);
    }
    if p.at(FINALLY_KW) {
        handlers = true;
        let f = p.start();
        p.bump();
        block(p);
        f.complete(p, FINALLY_CLAUSE);
    }
    if !handlers && !resources {
        p.error("`try` without `catch`, `finally` or resource declarations");
    }
    m.complete(p, TRY_STMT);
}

fn resource(p: &mut P<'_, '_>) {
    let m = p.start();
    let declaration = p.at(FINAL_KW)
        || p.at(AT)
        || p.at_set(NAME_TOKENS.union(PRIMITIVE_TYPES)) && lookahead::local_variable_ahead(p);
    if declaration {
        decls::modifiers(p, decls::Place::Param);
        types::type_with(p, true);
        decls::variable_name(p);
        if types::at_dims(p) {
            types::dims(p);
        }
        if p.expect(EQ) {
            exprs::expr(p);
        }
    } else if let Some(expr) = exprs::expr(p)
        && !matches!(expr.kind(), NAME_REF | FIELD_ACCESS | THIS_EXPR)
    {
        p.error("a resource must be a variable or a field");
    }
    m.complete(p, RESOURCE);
}

/// The block of a `switch` statement or expression. In a switch expression, the body of a
/// rule may be any expression.
pub(super) fn switch_block(p: &mut P<'_, '_>, expression: bool) {
    let m = p.start();
    let indent = p.line_indent();
    if !p.expect(L_BRACE) {
        m.complete(p, SWITCH_BLOCK);
        return;
    }
    let mut indented = false;
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent, &mut indented) {
        if !p.at(CASE_KW) && !p.at(DEFAULT_KW) {
            p.error_and_skip("`case`, `default` or `}` expected", TokenSet::new(&[R_BRACE]));
            continue;
        }
        let case = p.start();
        let pattern = switch_label(p);
        if p.eat(ARROW) {
            rule_body(p, expression);
            case.complete(p, SWITCH_RULE);
        } else {
            if !p.eat(COLON) {
                p.error("`:` or `->` expected");
            }
            let _ = pattern;
            block_statements(p, indent, true);
            case.complete(p, SWITCH_GROUP);
        }
    }
    p.expect(R_BRACE);
    m.complete(p, SWITCH_BLOCK);
}

/// A `case` or `default` label with its guard. Returns whether its last item is a
/// pattern.
fn switch_label(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    if p.eat(DEFAULT_KW) {
        if p.at(WHEN_KW) {
            p.error("a guard is only allowed after a pattern");
            guard(p);
        }
        m.complete(p, SWITCH_LABEL);
        return false;
    }
    p.bump();
    let mut pattern;
    let mut default_ok = false;
    loop {
        pattern = false;
        if p.at(DEFAULT_KW) {
            if !default_ok {
                p.error("`default` is only allowed after `null` here");
            }
            p.bump();
        } else if decls::at_modifier(p, decls::Place::Param) || lookahead::pattern_ahead(p) {
            exprs::pattern(p, false);
            pattern = true;
        } else {
            default_ok = p.at(NULL_KW) && matches!(p.nth(1), COMMA);
            exprs::expr_no_lambda(p);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    if p.at(WHEN_KW) {
        if !pattern {
            p.error("a guard is only allowed after a pattern");
        }
        guard(p);
    }
    m.complete(p, SWITCH_LABEL);
    pattern
}

fn guard(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    exprs::expr_no_lambda(p);
    m.complete(p, GUARD);
}

/// The body of a rule, after `->`.
fn rule_body(p: &mut P<'_, '_>, expression: bool) {
    match p.current() {
        L_BRACE => {
            block(p);
        }
        THROW_KW => simple_statement(p),
        _ if expression => {
            let m = p.start();
            exprs::expr(p);
            p.expect(SEMICOLON);
            m.complete(p, EXPR_STMT);
        }
        _ => {
            let statement = !exprs::at_expression_start(p)
                || p.at_set(NAME_TOKENS) && p.nth_at(1, COLON)
                || p.at_set(NAME_TOKENS.union(PRIMITIVE_TYPES)) && lookahead::local_variable_ahead(p);
            if statement {
                p.error("unexpected statement in a switch rule: expected an expression, a block or `throw`");
                block_statement(p);
            } else {
                expression_statement(p);
            }
        }
    }
}
