use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    BLOCK, CREATE_FUNCTION_STMT, CREATE_PACKAGE_BODY_STMT, CREATE_PACKAGE_STMT, CREATE_PROCEDURE_STMT,
    END_KW, OBJECT_NAME, ROUTINE_BODY, SUBPROGRAM,
};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use super::info;
use crate::syntax::{is_name_token, normalize, parts, subprogram_name};

/// `PROCEDURE p IS ... END q;`: in PL/SQL the name after `END` must be the name of the
/// unit it ends, and Oracle rejects any other name. It is usually left over from copying a
/// subprogram.
pub(crate) struct EndNameMismatch(RuleInfo);

impl EndNameMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "end-name-mismatch",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "the name after `END` differs from the name of the subprogram or package it ends",
        ))
    }
}

impl Default for EndNameMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EndNameMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let units: Vec<SyntaxNode<'_>> = [
            SUBPROGRAM,
            CREATE_PROCEDURE_STMT,
            CREATE_FUNCTION_STMT,
            CREATE_PACKAGE_STMT,
            CREATE_PACKAGE_BODY_STMT,
        ]
        .into_iter()
        .flat_map(|k| cx.nodes_of(k))
        .collect();
        for unit in units {
            let declared = if unit.kind() == SUBPROGRAM {
                subprogram_name(unit).map(|n| normalize(n.as_bytes()))
            } else {
                unit.child(OBJECT_NAME).and_then(|n| parts(n).pop())
            };
            let Some(declared) = declared else { continue };
            let Some(end) = end_name(unit) else { continue };
            let written = normalize(end.text());
            if written != declared {
                let shown = String::from_utf8_lossy(end.text()).into_owned();
                super::report_token(cx, end, format!("`END {shown}` ends `{declared}`")).emit();
            }
        }
    }
}

/// The name after the `END` that ends a unit, if one is written.
fn end_name(unit: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    let holder = if unit.kind() == CREATE_PACKAGE_STMT || unit.kind() == CREATE_PACKAGE_BODY_STMT {
        unit
    } else {
        unit.child(ROUTINE_BODY)?.child(BLOCK)?
    };
    let mut tokens = holder.child_tokens().skip_while(|t| t.kind() != END_KW);
    tokens.next()?;
    let name: Vec<SyntaxToken<'_>> = tokens.filter(|t| is_name_token(*t)).collect();
    name.last().copied()
}
