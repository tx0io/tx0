use tx0_rule::Context;
use tx0_rust::kind::{CALL_EXPR, GENERIC_ARGS, METHOD_CALL_EXPR, PATH};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, MethodCall};

declare! {
    /// `mem::uninitialized()` and `MaybeUninit::uninit().assume_init()` produce a value from
    /// memory that was never written, which is undefined behaviour for almost every type:
    /// even reading an uninitialized integer is. `MaybeUninit` is meant to be written first
    /// and assumed initialized only after that. An array of `MaybeUninit`, as in
    /// `MaybeUninit::<[MaybeUninit<T>; N]>::uninit().assume_init()`, needs no
    /// initialization and is not reported.
    UninitializedMemory, "uninitialized-memory", Default, Error, ["bug", "security", "cwe-908"],
    "a value is made from uninitialized memory"
}

impl UninitializedMemory {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if Call::of(call).is_some_and(|c| c.path_ends_with(&["mem", "uninitialized"])) {
                cx.report(call, "`mem::uninitialized()` makes a value from memory that was never written")
                    .emit();
            }
        }
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("assume_init") {
                continue;
            }
            let Some(receiver) = Call::of(c.receiver) else { continue };
            if receiver.path_ends_with(&["MaybeUninit", "uninit"]) && !of_uninit(receiver.callee) {
                cx.report(
                    call,
                    "`assume_init` right after `uninit` claims memory is initialized that was never written",
                )
                .emit();
            }
        }
    }
}

/// Whether the type given to `MaybeUninit::<T>::uninit` is itself made of `MaybeUninit`,
/// such as `[MaybeUninit<u8>; 64]`, which is initialized whatever its bytes are.
fn of_uninit(callee: SyntaxNode<'_>) -> bool {
    let path = if callee.kind() == PATH { Some(callee) } else { callee.child(PATH) };
    let Some(args) = path.and_then(|p| p.child(GENERIC_ARGS)) else { return false };
    let text: String = String::from_utf8_lossy(args.text()).chars().filter(|c| !c.is_whitespace()).collect();
    let inner = text.trim_start_matches('<').trim_start_matches(['[', '(']);
    // `MaybeUninit<`, perhaps after the path to it, as `std::mem::MaybeUninit<`.
    inner.find("MaybeUninit<").is_some_and(|at| {
        let before = &inner[..at];
        before.chars().all(|c| c.is_alphanumeric() || c == '_' || c == ':')
            && (at == 0 || before.ends_with("::"))
    })
}
