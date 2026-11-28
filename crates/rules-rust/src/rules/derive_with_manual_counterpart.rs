use tx0_rule::Context;
use tx0_rust::kind::{ENUM, GENERIC_ARGS, IDENT, IMPL, STRUCT, TOKEN_TREE, UNION};

use crate::syntax::{attrs, is_type, item_name, path_text, text};

declare! {
    /// `Hash` must agree with `PartialEq`: values that are equal must hash the same, or
    /// hash maps lose them. A derived `Hash` next to a hand-written `PartialEq` breaks that
    /// as soon as the equality ignores a field. The same holds for a derived `Ord` with a
    /// hand-written `PartialOrd`, which must order alike. Either derive both or write both.
    DeriveWithManualCounterpart, "derive-with-manual-counterpart", Recommended, Warning, ["bug"],
    "`Hash` or `Ord` is derived while `PartialEq` or `PartialOrd` is written by hand"
}

const PAIRS: [(&str, &str); 2] = [("Hash", "PartialEq"), ("Ord", "PartialOrd")];

impl DeriveWithManualCounterpart {
    fn run(cx: &mut Context<'_>) {
        // Hand-written implementations in the file: (trait, type).
        let mut manual: Vec<(String, String)> = Vec::new();
        for item in cx.nodes_of(IMPL) {
            let types: Vec<_> = item.children().filter(|c| is_type(c.kind())).collect();
            if let [tr, ty] = types.as_slice() {
                let trait_name = path_text(*tr).rsplit("::").next().unwrap_or("").to_owned();
                let type_name = path_text(*ty).rsplit("::").next().unwrap_or("").to_owned();
                // `impl PartialEq<str> for Name` compares with another type, which the derived
                // `Hash` does not need to agree with.
                let with_other = tr.descendants().filter(|d| d.kind() == GENERIC_ARGS).any(|args| {
                    let inner = String::from_utf8_lossy(args.text()).into_owned();
                    let inner = inner.trim_start_matches('<').trim_end_matches('>').trim().to_owned();
                    inner != "Self" && inner != type_name
                });
                if !with_other {
                    manual.push((trait_name, type_name));
                }
            }
        }
        if manual.is_empty() {
            return;
        }
        for kind in [STRUCT, ENUM, UNION] {
            for item in cx.nodes_of(kind) {
                let Some(name) = item_name(item) else { continue };
                let derived: Vec<String> = attrs(item)
                    .filter(|a| path_text(*a) == "derive")
                    .filter_map(|a| a.child(TOKEN_TREE))
                    .flat_map(|t| {
                        t.tokens()
                            .filter(|t| t.kind() == IDENT)
                            .map(|t| text(t).to_owned())
                            .collect::<Vec<_>>()
                    })
                    .collect();
                for (derived_trait, counterpart) in PAIRS {
                    let hand_written = manual.iter().any(|(t, ty)| t == counterpart && ty == name);
                    if derived.iter().any(|d| d == derived_trait) && hand_written {
                        let name = name.to_owned();
                        cx.report(item.child(tx0_rust::kind::NAME).unwrap_or(item), format!("`{name}` derives `{derived_trait}` but implements `{counterpart}` by hand"))
                            .note(format!("the derived `{derived_trait}` must agree with `{counterpart}`; write both or derive both"))
                            .emit();
                    }
                }
            }
        }
    }
}
