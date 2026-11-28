use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, NAME_REF, NAME_TOKENS, STATIC_KW, THIS_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl;
use crate::scope::{Scopes, VarKind};
use crate::syntax::Call;

/// Objects that are equal must have the same hash code, as the contract of
/// `Object.hashCode` says. When `hashCode` mixes in a field that `equals` ignores, two
/// objects that differ only in that field are equal but hash differently, so a `HashMap`
/// or `HashSet` fails to find one by the other.
///
/// Reported is a field of the class that `hashCode()` reads but that `equals(Object)` does
/// not mention at all, not even through a getter named after it. A class whose `equals`
/// calls `super.equals` or another method of its own object, other than getters, is left
/// alone, since that may compare more, and so is a
/// field that `hashCode` assigns or that is named for a hash, which caches the hash.
pub(crate) struct HashFieldNotInEquals(RuleInfo);

impl HashFieldNotInEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "hash-field-not-in-equals",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "hashCode mixes in a field that equals ignores, so equal objects can hash differently",
        ))
    }
}

impl Default for HashFieldNotInEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HashFieldNotInEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let methods: Vec<_> = decl::members(class).collect();
            let equals =
                methods.iter().find(|m| decl::is_method(**m, "equals", 1)).and_then(|m| decl::body(*m));
            let hash =
                methods.iter().find(|m| decl::is_method(**m, "hashCode", 0)).and_then(|m| decl::body(*m));
            let (Some(equals), Some(hash)) = (equals, hash) else { continue };
            if equals.text().windows(12).any(|w| w == b"super.equals") || delegates(equals) {
                continue;
            }
            let words: Vec<&[u8]> = equals
                .tokens()
                .filter(|t| NAME_TOKENS.contains(t.kind()))
                .map(tx0_syntax::SyntaxToken::text)
                .collect();
            let mut seen: Vec<&[u8]> = Vec::new();
            for name in hash.descendants().filter(|n| n.kind() == NAME_REF) {
                let Some(var) = scopes.variable_of(name) else { continue };
                if var.kind != VarKind::Field || var.owner != Some(class) || var.has_modifier(STATIC_KW) {
                    continue;
                }
                let field = var.name.text();
                if seen.contains(&field) {
                    continue;
                }
                seen.push(field);
                // A field that `hashCode` assigns caches the hash rather than adding to it.
                if super::facts::changes(&scopes, hash, var)
                    || field.to_ascii_lowercase().windows(4).any(|w| w == b"hash")
                {
                    continue;
                }
                let mentioned = words.iter().any(|w| *w == field || getter_of(w, field));
                if !mentioned {
                    found.push((name, String::from_utf8_lossy(field).into_owned()));
                }
            }
        }
        for (name, field) in found {
            cx.report(name, format!("`hashCode` reads `{field}`, which `equals` does not compare")).emit();
        }
    }
}

/// Whether `equals` calls a method of its own object other than `getClass` and getters,
/// which may compare more fields.
fn delegates(body: tx0_syntax::SyntaxNode<'_>) -> bool {
    body.descendants().filter_map(Call::of).any(|call| {
        let own = call.receiver.is_none_or(|r| r.kind() == THIS_EXPR && r.first_child().is_none());
        let name = call.name.text();
        own && name != b"getClass" && !name.starts_with(b"get") && !name.starts_with(b"is")
    })
}

/// Whether `word` is a getter named after `field`, as `getName` or `isName` for `name`.
fn getter_of(word: &[u8], field: &[u8]) -> bool {
    let rest = word.strip_prefix(b"get").or_else(|| word.strip_prefix(b"is"));
    rest.is_some_and(|r| r.len() == field.len() && r.eq_ignore_ascii_case(field))
}
