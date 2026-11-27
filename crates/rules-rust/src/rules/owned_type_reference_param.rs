use tx0_rule::Context;
use tx0_rust::kind::{FN, MUT_KW, PARAM, PARAM_LIST, PATH_TYPE, REF_TYPE};

use crate::syntax::{is_type, path_text};

declare! {
    /// A parameter of type `&Vec<T>`, `&String` or `&PathBuf` accepts only that owned type,
    /// while `&[T]`, `&str` and `&Path` accept it and every other way to hold the same data,
    /// at no cost: the owned types deref to them.
    OwnedTypeReferenceParam, "owned-type-reference-param", Strict, Note, ["style"],
    "a parameter takes `&Vec`, `&String` or `&PathBuf` where a slice type would accept more"
}

impl OwnedTypeReferenceParam {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            let Some(params) = function.child(PARAM_LIST) else { continue };
            for param in params.children().filter(|p| p.kind() == PARAM) {
                let Some(ty) = param.children().filter(|c| is_type(c.kind())).last() else { continue };
                if ty.kind() != REF_TYPE || ty.child_token(MUT_KW).is_some() {
                    continue;
                }
                let Some(inner) = ty.children().find(|c| c.kind() == PATH_TYPE) else { continue };
                let name = path_text(inner);
                let better = match name.rsplit("::").next().unwrap_or("") {
                    "Vec" => "&[T]",
                    "String" => "&str",
                    "PathBuf" => "&Path",
                    "OsString" => "&OsStr",
                    _ => continue,
                };
                cx.report(ty, format!("`&{name}` accepts less than `{better}`, which it derefs to")).emit();
            }
        }
    }
}
