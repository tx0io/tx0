use tx0_rule::Context;
use tx0_rust::kind::{GENERIC_ARGS, PATH, PATH_TYPE, TYPE_ARG};

use crate::syntax::path_text;

declare! {
    /// `Box<Vec<T>>`, `Box<String>` and `Box<HashMap<K, V>>` put a small handle on the heap
    /// that points to more heap: the collection already stores its contents there, so the
    /// box adds an allocation and an indirection for nothing.
    BoxedCollection, "boxed-collection", Strict, Note, ["performance"],
    "a heap-allocated collection is boxed"
}

const COLLECTIONS: [&str; 8] =
    ["Vec", "String", "HashMap", "BTreeMap", "HashSet", "BTreeSet", "VecDeque", "PathBuf"];

impl BoxedCollection {
    fn run(cx: &mut Context<'_>) {
        for ty in cx.nodes_of(PATH_TYPE) {
            if path_text(ty).rsplit("::").next() != Some("Box") {
                continue;
            }
            let Some(args) = ty.child(PATH).and_then(|p| p.child(GENERIC_ARGS)) else { continue };
            let Some(inner) =
                args.children().find(|a| a.kind() == TYPE_ARG).and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            if inner.kind() != PATH_TYPE {
                continue;
            }
            let name = path_text(inner).rsplit("::").next().unwrap_or("").to_owned();
            if COLLECTIONS.contains(&name.as_str()) {
                cx.report(ty, format!("`Box<{name}>` boxes a collection that already lives on the heap"))
                    .emit();
            }
        }
    }
}
