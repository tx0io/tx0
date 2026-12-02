use tx0_c::kind::{ASSIGN_EXPR, CAST_EXPR, EQ, NAME_REF, PAREN_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::needed_values;
use tx0_ir::{Def, Inst, ValueId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use crate::macros::MacroWords;

/// `status = parse(buf); status = check(buf);`: a value is assigned to a local variable and
/// no path reads it before the variable is assigned again or the function ends. Either
/// the assignment is useless or a read of the variable is missing.
///
/// ```c
/// err = write_header(f);
/// err = write_body(f);      // the result of write_header is lost
/// return err;
/// ```
///
/// The rule follows each function through the shared IR: a value assigned with `=` in an
/// expression is dead when no instruction and no condition needs it on any path, also
/// through the values of the variable at the joins of paths. Assignments of constants,
/// such as `p = NULL;` after a `free`, are left alone, as are initializers in declarations
/// and variables whose address is taken. In the file as written, a variable given to
/// something that may be a macro counts as read. Dead stores are often deliberate, as a
/// result kept for a debugger or a value reset out of habit, so the rule is in the strict
/// tier.
///
/// Left alone are variables that the body of a macro the function uses names, which may
/// read them where it expands, and values cast to a vector type.
pub(crate) struct DeadStore(RuleInfo);

impl DeadStore {
    pub(crate) fn new() -> Self {
        Self(info(
            "dead-store",
            Tier::Strict,
            Level::Warning,
            &["smell", "cwe-563"],
            "a value assigned to a local variable is never read",
        ))
    }
}

impl Default for DeadStore {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeadStore {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let macros = MacroWords::of(cx);
        let mut found = Vec::new();
        for body in flow.bodies() {
            let needed = needed_values(body);
            for (index, info) in body.values.iter().enumerate() {
                if needed[index] {
                    continue;
                }
                let value = ValueId(u32::try_from(index).unwrap_or(u32::MAX));
                let Some(name) = info.name.map(|s| body.symbol(s)).filter(|n| !n.is_empty()) else {
                    continue;
                };

                if !matches!(info.def, Def::Inst { .. }) {
                    continue;
                }
                if matches!(
                    body.def_inst(value),
                    Some(Inst::Const { .. } | Inst::Alloc { .. } | Inst::Intrinsic { .. }) | None
                ) {
                    continue;
                }
                let Some(node) = flow.node(cx, info.span) else { continue };
                let mut up = node;
                while let Some(p) = up.parent().filter(|p| p.kind() == PAREN_EXPR || p.kind() == CAST_EXPR) {
                    up = p;
                }
                let Some(assign) =
                    up.parent().filter(|p| p.kind() == ASSIGN_EXPR && p.child_token(EQ).is_some())
                else {
                    continue;
                };
                let target = assign.first_child().map(crate::syntax::unparen);
                let assigns_name =
                    target.is_some_and(|t| t.kind() == NAME_REF && t.text() == name.as_bytes());
                // A cast to a vector type, such as `(__vector unsigned short)`, is not
                // read reliably, and neither are the uses after it.
                let vector = cx.text_of(up).contains("vector ");
                let in_macro = assign
                    .ancestors()
                    .find(|a| a.kind() == tx0_c::kind::FUNCTION_DEF)
                    .is_some_and(|function| macros.mention_in(name.as_bytes(), function));
                if assigns_name && assign.children().nth(1) == Some(up) && !vector && !in_macro {
                    let range = assign.text_range();
                    found.push((tx0_ir::Span::new(range.start, range.end), name.to_owned()));
                }
            }
        }
        found.sort();
        found.dedup();
        for (span, name) in found {
            let message = format!("the value assigned to `{name}` is never read");
            flow.emit(cx, span, message, None, "it is overwritten or the function ends before any read");
        }
    }
}
