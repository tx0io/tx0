use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `fn get(&self) -> &mut T` hands out a mutable reference through a shared one. Two calls
    /// give two `&mut` to the same value, which is undefined behaviour; with interior
    /// mutability the function returns a guard or a `RefMut` instead.
    MutFromShared, "mutable-from-shared-reference", Default, Error, ["bug", "unsafe"],
    "a function takes only shared references and returns a mutable one, which lets two `&mut` to the same data exist"
}

impl MutFromShared {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            let Some(ret) = function.child(RET_TYPE) else { continue };
            let Some(returned) = ret.first_child() else { continue };
            if returned.kind() != REF_TYPE || returned.child_token(MUT_KW).is_none() {
                continue;
            }
            let Some(params) = function.child(PARAM_LIST) else { continue };
            let mut references = 0;
            let mut shared_only = true;
            for param in params.children() {
                match param.kind() {
                    SELF_PARAM => {
                        if param.child_token(AMP).is_some() {
                            references += 1;
                            shared_only &= param.child_token(MUT_KW).is_none();
                        } else {
                            shared_only = false;
                        }
                    }
                    PARAM => {
                        let ty = param.children().last();
                        match ty {
                            Some(t) if t.kind() == REF_TYPE => {
                                references += 1;
                                shared_only &= t.child_token(MUT_KW).is_none();
                            }
                            Some(t) if t.kind() == PTR_TYPE => shared_only = false,
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            if references == 0 || !shared_only {
                continue;
            }
            let name = item_name(function).unwrap_or("this function").to_owned();
            cx.report(
                function.child(NAME).unwrap_or(function),
                format!("`{name}` returns `&mut` from shared references only"),
            )
            .note("take `&mut self`, or return a guard such as `RefMut` or `MutexGuard`")
            .emit();
        }
    }
}
