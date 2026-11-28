use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Each element of a `LinkedList` is a separate allocation, so iteration misses the cache
    /// and memory use is higher. The standard library's own documentation recommends `Vec` or
    /// `VecDeque` in nearly all cases.
    LinkedListUse, "linked-list", Strict, Warning, ["performance"],
    "a `LinkedList` is used, which is slower than `Vec` or `VecDeque` for almost every use"
}

impl LinkedListUse {
    fn run(cx: &mut Context<'_>) {
        for path in cx.nodes_of(PATH_TYPE) {
            let written = path_text(path);
            if written == "LinkedList" || ends_with(&written, &["collections", "LinkedList"]) {
                cx.report(path, "`LinkedList` is slower than `Vec` or `VecDeque` for almost every use")
                    .emit();
            }
        }
    }
}
