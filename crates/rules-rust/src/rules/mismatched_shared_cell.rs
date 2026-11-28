use tx0_rule::Context;
use tx0_rust::kind::{GENERIC_ARGS, PATH, PATH_TYPE, TYPE_ARG};
use tx0_syntax::SyntaxNode;

use crate::syntax::path_text;

declare! {
    /// `Rc<Mutex<T>>` pays for a lock that can never be contended, since an `Rc` never leaves
    /// its thread; `Rc<RefCell<T>>` does the same job. `Arc<RefCell<T>>` and `Arc<Cell<T>>`
    /// are the reverse: an `Arc` exists to be shared between threads, but a `RefCell` is not
    /// `Sync`, so the `Arc` can never be sent; `Arc<Mutex<T>>` is what was meant.
    MismatchedSharedCell, "mismatched-shared-cell", Recommended, Warning, ["smell", "concurrency"],
    "`Rc` holds a lock, or `Arc` holds a `RefCell` or `Cell`"
}

fn last_segment(ty: SyntaxNode<'_>) -> String {
    path_text(ty).rsplit("::").next().unwrap_or("").to_owned()
}

fn first_arg(ty: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let args = ty.child(PATH)?.child(GENERIC_ARGS)?;
    args.children().find(|a| a.kind() == TYPE_ARG)?.first_child().filter(|t| t.kind() == PATH_TYPE)
}

impl MismatchedSharedCell {
    fn run(cx: &mut Context<'_>) {
        for ty in cx.nodes_of(PATH_TYPE) {
            let outer = last_segment(ty);
            if outer != "Rc" && outer != "Arc" {
                continue;
            }
            let Some(inner) = first_arg(ty) else { continue };
            let inner = last_segment(inner);
            let message = match (outer.as_str(), inner.as_str()) {
                ("Rc", "Mutex" | "RwLock") => format!(
                    "`Rc<{inner}>` locks data that never leaves its thread; `RefCell` does that without a lock"
                ),
                ("Arc", "RefCell" | "Cell") => {
                    format!("`Arc<{inner}>` cannot be shared between threads, since `{inner}` is not `Sync`")
                }
                _ => continue,
            };
            cx.report(ty, message).emit();
        }
    }
}
