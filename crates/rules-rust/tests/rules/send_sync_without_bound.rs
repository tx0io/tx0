use crate::common::example;

#[test]
fn send_sync_without_bound() {
    example(
        "send-sync-impl-without-bound",
        r#"
use std::marker::PhantomData;

pub struct Handle<T> {
    ptr: *mut T,
}

// SAFETY: the handle is only used from one owner at a time.
unsafe impl<T> Send for Handle<T> {} // want "`Send` is implemented for `Handle<T>` without requiring `T: Send` or `T: Sync`"
// SAFETY: as above.
unsafe impl<T: ?Sized + Clone> std::marker::Sync for Handle<T> {} // want "`Sync` is implemented for `Handle<T>`"

pub struct Bounded<T> {
    ptr: *mut T,
}

unsafe impl<T: Send> Send for Bounded<T> {}
unsafe impl<T> Sync for Bounded<T> where T: Sync {}

pub struct Tagged<T> {
    id: u64,
    marker: PhantomData<T>,
}

unsafe impl<T> Send for Tagged<T> {}

pub struct Custom<T> {
    value: *const T,
}

unsafe impl<T: Message> Send for Custom<T> {}

pub struct Pair<A, B> {
    a: *mut A,
    b: *mut B,
}

unsafe impl<A: Send, B> Send for Pair<A, B> {} // want "without requiring `B: Send`"

struct Private<T> {
    ptr: *mut T,
}

unsafe impl<T> Send for Private<T> {}

pub(crate) struct CrateOnly<T> {
    ptr: *mut T,
}

unsafe impl<T> Send for CrateOnly<T> {}

pub struct Plain {
    ptr: *mut u8,
}

unsafe impl Send for Plain {}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        Handle { ptr: self.ptr }
    }
}
"#,
    );
}
