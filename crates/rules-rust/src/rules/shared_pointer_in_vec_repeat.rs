use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `vec![elem; n]` clones `elem`. For `Rc` and `Arc` a clone is another pointer to the same
    /// value, so `vec![Arc::new(Mutex::new(0)); 4]` holds one mutex four times, not four
    /// mutexes. `(0..n).map(|_| Arc::new(...)).collect()` makes separate values.
    SharedPointerInVecRepeat, "vec-repeat-shares-pointer", Recommended, Warning, ["bug"],
    "`vec![Rc::new(x); n]` clones the pointer, so every element shares one value"
}

impl SharedPointerInVecRepeat {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            if macro_name(call) != Some("vec") {
                continue;
            }
            let Some(args) = call.child(MACRO_ARGS) else { continue };
            if args.child_token(SEMICOLON).is_none() {
                continue;
            }
            let Some(element) = args.first_child().and_then(Call::of) else { continue };
            let Some(path) = element.path() else { continue };
            let pointer = ["Rc", "Arc"].into_iter().find(|p| ends_with(&path, &[p, "new"]));
            if let Some(pointer) = pointer {
                cx.report(
                    call,
                    format!("every element is a clone of one `{pointer}`, pointing to the same value"),
                )
                .note("build each element separately, for example with `(0..n).map(|_| ...).collect()`")
                .emit();
            }
        }
    }
}
