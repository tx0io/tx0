use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, CALL_EXPR, FUNC_DECL, IDENT, NAME, PARAM_DECL, PARAM_LIST, RECEIVER};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, spreads, unparen};

/// `func (s Status) String() string { return fmt.Sprintf("status %v", s) }`: `fmt` prints a
/// value that has a `String` method by calling that method, which formats the receiver
/// again, and so on until the stack overflows. The same holds for `Error`. Converting the
/// receiver to its underlying type first, as in `int(s)`, breaks the cycle.
///
/// The method must be named `String` or `Error`, take no parameters and return a string,
/// and call a printing or formatting function of `fmt` with its receiver itself as an
/// argument that is printed with `%v`, `%s` or `%q` (not `%#v`, which calls `GoString`), or by `Sprint` or `Sprintln`. Both
/// value and pointer receivers are checked.
pub(crate) struct RecursiveStringMethod(RuleInfo);

impl RecursiveStringMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "recursive-string-method",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `String` or `Error` method formats its own receiver with `fmt`, which calls the method again",
        ))
    }
}

impl Default for RecursiveStringMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecursiveStringMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL]).imports(&["fmt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"fmt") {
            return;
        }
        let scopes = Scopes::of(cx);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(method @ (b"String" | b"Error")) =
                function.child_token(IDENT).map(tx0_syntax::SyntaxToken::text)
            else {
                continue;
            };
            let takes_nothing =
                function.child(PARAM_LIST).is_some_and(|p| p.children().all(|c| c.kind() != PARAM_DECL));
            let Some(body) = function.child(BLOCK) else { continue };
            if function.child(RECEIVER).is_none() || !takes_nothing {
                continue;
            }
            let method = String::from_utf8_lossy(method).into_owned();
            for call in body.descendants().filter(|n| n.kind() == CALL_EXPR) {
                let Some((b"fmt", function_name)) = called(&scopes, call) else { continue };
                if spreads(call) {
                    continue;
                }
                let args = arguments(call);
                let printed: Vec<SyntaxNode<'_>> = match function_name {
                    b"Sprint" | b"Sprintln" | b"Print" | b"Println" => args,
                    b"Sprintf" | b"Printf" | b"Errorf" => {
                        let Some((format, rest)) = args.split_first() else { continue };
                        let Some(format) = scopes.constant_string(*format) else { continue };
                        let Some(verbs) = verbs(&format) else { continue };
                        if verbs.len() != rest.len() {
                            continue;
                        }
                        rest.iter()
                            .zip(verbs)
                            .filter(|(_, v)| matches!(v, b'v' | b's' | b'q'))
                            .map(|(a, _)| *a)
                            .collect()
                    }
                    _ => continue,
                };
                let Some(receiver) = printed.into_iter().map(unparen).find(|a| is_receiver(&scopes, *a))
                else {
                    continue;
                };
                let name = String::from_utf8_lossy(receiver.text()).into_owned();
                cx.report(receiver, format!("formatting `{name}` here calls `{method}` again, without end"))
                    .note(format!("convert `{name}` to its underlying type before formatting it"))
                    .emit();
            }
        }
    }
}

fn is_receiver(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    expr.kind() == NAME && matches!(scopes.resolve(expr), Target::Decl(Decl { kind: DeclKind::Receiver, .. }))
}

/// The verb letters of a format, or `None` if it picks arguments by index or takes a
/// width or precision from the arguments.
fn verbs(format: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        let mut sharp = false;
        while format.get(i).is_some_and(|b| b"#0+- .".contains(b) || b.is_ascii_digit()) {
            sharp |= format[i] == b'#';
            i += 1;
        }
        match format.get(i) {
            Some(b'%') => {}
            Some(b'[' | b'*') | None => return None,
            // `%#v` calls `GoString` rather than `String`.
            Some(&verb) => out.push(if sharp { b'#' } else { verb }),
        }
        i += 1;
    }
    Some(out)
}
