use tx0_rule::Context;
use tx0_rust::kind::{GENERIC_ARGS, PATH, PATH_TYPE, TYPE_ARG};

use crate::syntax::path_text;

declare! {
    /// A `Mutex<bool>` or `Mutex<usize>` guards a single value that an atomic type holds
    /// without a lock, with less overhead and no risk of poisoning. A mutex is needed only
    /// when several values must change together.
    MutexOfPrimitive, "mutex-of-primitive", Strict, Note, ["performance", "concurrency"],
    "a `Mutex` guards a single boolean or integer"
}

const PRIMITIVES: [&str; 11] =
    ["bool", "u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize"];

impl MutexOfPrimitive {
    fn run(cx: &mut Context<'_>) {
        for ty in cx.nodes_of(PATH_TYPE) {
            if path_text(ty).rsplit("::").next() != Some("Mutex") {
                continue;
            }
            let Some(args) = ty.child(PATH).and_then(|p| p.child(GENERIC_ARGS)) else { continue };
            let inner: Vec<_> = args.children().filter(|a| a.kind() == TYPE_ARG).collect();
            let [arg] = inner.as_slice() else { continue };
            let Some(t) = arg.first_child().filter(|t| t.kind() == PATH_TYPE) else { continue };
            let name = path_text(t);
            if PRIMITIVES.contains(&name.as_str()) {
                let atomic = if name == "bool" {
                    "AtomicBool".to_owned()
                } else {
                    format!("Atomic{}", name[..1].to_uppercase() + &name[1..])
                };
                cx.report(ty, format!("`Mutex<{name}>` can be an `{atomic}`")).emit();
            }
        }
    }
}
