use tx0_c::kind::{
    CASE_LABEL, DEFAULT_LABEL, DOT3, ENUM_SPEC, ENUMERATOR, ENUMERATOR_LIST, EQ, FIELD_EXPR, LITERAL, NAME,
    NAME_REF, PREFIX_EXPR, SWITCH_STMT, TYPEDEF_NAME,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{has_directive, unparen};
use crate::types::{derivations, type_of};

/// `switch (state)` on a variable of an enum defined in the file, without a `default`,
/// and with no `case` for some of its enumerators: a value added to the enum later, or
/// one forgotten, falls through the switch without any code noticing.
///
/// The enum must be defined in the file, its enumerators given values with literals or
/// not at all, and every `case` of the switch name one of them; a statement that calls a
/// name in capitals, which may be a macro that writes cases, makes the switch unreadable. Enumerators named as
/// counts or bounds, such as `COLOR_MAX`, `NUM_COLORS` or `COLOR_LAST`, are not expected.
pub(crate) struct SwitchMissingEnumerator(RuleInfo);

impl SwitchMissingEnumerator {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-missing-enumerator",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-478"],
            "a `switch` over an enum has no `default` and no case for some of its enumerators",
        ))
    }
}

impl Default for SwitchMissingEnumerator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchMissingEnumerator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for switch in cx.nodes_of(SWITCH_STMT) {
            let Some(subject) = switch.first_child() else { continue };
            let Some(body) = switch.children().last().filter(|b| *b != subject) else { continue };
            let Some(list) = subject_decl(&scopes, unparen(subject)).and_then(|d| enumerators(&scopes, &d))
            else {
                continue;
            };
            if has_directive(body) || macro_statement(body) {
                continue;
            }
            let mut covered: Vec<&[u8]> = Vec::new();
            let mut readable = true;
            for label in body.descendants().filter(|n| n.kind() == CASE_LABEL || n.kind() == DEFAULT_LABEL) {
                if label.ancestors().find(|a| a.kind() == SWITCH_STMT) != Some(switch) {
                    continue;
                }
                let value = label.first_child().map(unparen);
                match value {
                    Some(v)
                        if label.kind() == CASE_LABEL
                            && v.kind() == NAME_REF
                            && label.child_token(DOT3).is_none() =>
                    {
                        covered.push(v.text());
                    }
                    _ => readable = false,
                }
            }
            if !readable || covered.is_empty() {
                continue;
            }
            let missing: Vec<String> = list
                .iter()
                .filter(|(name, _)| !covered.contains(&name.as_slice()) && !bound_name(name))
                .map(|(name, _)| String::from_utf8_lossy(name).into_owned())
                .collect();
            if missing.is_empty() || !covered.iter().all(|c| list.iter().any(|(n, _)| n.as_slice() == *c)) {
                continue;
            }
            if !as_written(&scopes, switch) {
                continue;
            }
            let shown = if missing.len() > 4 {
                format!("{} and {} more", missing[..3].join(", "), missing.len() - 3)
            } else {
                missing.join(", ")
            };
            cx.report(subject, format!("this switch has no case for {shown} and no `default`"))
                .note("add the cases, or a `default` that says what happens to the others")
                .emit();
        }
    }
}

/// The variable, parameter or field a switch tests.
fn subject_decl<'a>(scopes: &Scopes<'a>, subject: SyntaxNode<'a>) -> Option<Decl<'a>> {
    if subject.kind() == NAME_REF {
        return scopes.decl_of(subject).filter(Decl::is_object);
    }
    if subject.kind() == FIELD_EXPR {
        let object = subject.first_child()?;
        let outer = type_of(scopes, object)?;
        let record = if subject.child_token(tx0_c::kind::ARROW).is_some() { outer.pointee()? } else { outer };
        let crate::types::Base::Record(Some(definition)) = record.base else { return None };
        return scopes.field(definition, subject.last_token()?.text());
    }
    None
}

/// The enumerators of the enum a declaration has as its type, with whether each has a
/// value of its own; `None` if the enum is not defined in the file or gives values with
/// anything but literals.
fn enumerators(scopes: &Scopes<'_>, decl: &Decl<'_>) -> Option<Vec<(Vec<u8>, bool)>> {
    if !decl.certain() || !derivations(decl.declarator?)?.is_empty() {
        return None;
    }
    let specifiers = decl.specifiers?;
    let mut spec = specifiers.children().find(|c| c.kind() == ENUM_SPEC);
    if spec.is_none() {
        let name = specifiers.children().find(|c| c.kind() == TYPEDEF_NAME)?;
        let Target::Decl(typedef) = scopes.resolve(name) else { return None };
        if typedef.kind != DeclKind::Typedef || !typedef.certain() {
            return None;
        }
        spec = typedef.specifiers?.children().find(|c| c.kind() == ENUM_SPEC);
    }
    let spec = spec?;
    let definition = if spec.child(ENUMERATOR_LIST).is_some() { spec } else { scopes.tag_of(spec)?.node };
    let list = definition.child(ENUMERATOR_LIST)?;
    let mut out = Vec::new();
    for enumerator in list.children().filter(|c| c.kind() == ENUMERATOR) {
        let name = enumerator.child(NAME)?.first_token()?.text().to_vec();
        let valued = enumerator.child_token(EQ).is_some();
        if valued {
            let value = enumerator.children().last().map(unparen)?;
            let literal = value.kind() == LITERAL
                || (value.kind() == PREFIX_EXPR && value.first_child().is_some_and(|c| c.kind() == LITERAL));
            if !literal {
                return None;
            }
        }
        out.push((name, valued));
    }
    let mut values: Vec<i128> = Vec::new();
    let mut next = 0;
    for enumerator in list.children().filter(|c| c.kind() == ENUMERATOR) {
        let value = if enumerator.child_token(EQ).is_some() {
            crate::facts::constant(enumerator.children().last()?)?
        } else {
            next
        };
        if values.contains(&value) {
            // Two enumerators with one value: a case for either covers both.
            return None;
        }
        values.push(value);
        next = value + 1;
    }
    (!out.is_empty()).then_some(out)
}

/// Whether an enumerator is named as a count or bound rather than a value of its own.
fn bound_name(name: &[u8]) -> bool {
    let upper = name.to_ascii_uppercase();
    let words: Vec<&[u8]> = upper.split(|&b| b == b'_').filter(|w| !w.is_empty()).collect();
    let marks: [&[u8]; 10] =
        [b"MAX", b"COUNT", b"NUM", b"LAST", b"END", b"NR", b"N", b"SIZE", b"LIMIT", b"TOTAL"];
    let ends = |w: &[u8]| marks.iter().any(|m| w == *m || w.starts_with(m) && w.len() <= m.len() + 1);
    words.first().is_some_and(|w| ends(w)) || words.last().is_some_and(|w| ends(w))
}

/// Whether a statement of a switch body calls a name in capitals, a macro that may expand
/// to labels, as `CASE_NAME(x);` does.
fn macro_statement(body: SyntaxNode<'_>) -> bool {
    body.children().any(|stmt| {
        let stmt = if stmt.kind() == tx0_c::kind::LABELED_STMT {
            stmt.children().last().unwrap_or(stmt)
        } else {
            stmt
        };
        (stmt.kind() == tx0_c::kind::EXPR_STMT || stmt.kind() == tx0_c::kind::MACRO_STMT)
            && stmt.first_child().and_then(crate::syntax::Call::of).is_some_and(|c| {
                let name = c.name();
                name.iter().any(u8::is_ascii_uppercase) && !name.iter().any(u8::is_ascii_lowercase)
            })
    })
}
