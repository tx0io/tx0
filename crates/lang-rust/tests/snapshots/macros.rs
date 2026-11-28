#[macro_export]
macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
    ($($rest:tt)*) => {{ 0 }};
}

macro_rules! paren_rules (
    () => ()
);

thread_local! {
    static LOCAL: u8 = 0;
}

lazy_static::lazy_static! {
    static ref MAP: u8 = 0;
}

foo!(a, b);
bar![x];

fn invocations(x: u8) {
    let v = vec![1, 2, 3];
    let zeros = vec![0; x as usize];
    let s = format!("{} {x:?} {name}", x, name = "n");
    println!("value: {}", x);
    eprintln!();
    assert_eq!(x, 1, "x was {}", x);
    assert!(x > 0);
    debug_assert_ne!(x, 2);
    write!(f, "{}", x)?;
    let m = matches!(x, 1 | 2 if x > 0);
    let d = dbg!(x + 1);
    todo!();
    unreachable!("never {}", x);
    custom!(anything goes => here; $ #);
    custom! { braces }
    let t = quote! { fn #name() {} };
    std::println!("path");
    let ty: square!(u8) = 0;
}

#[cfg_attr(feature = "serde", derive(Serialize))]
#[doc = "docs"]
#[path = "x.rs"]
#[unsafe(no_mangle)]
pub fn attributed(#[cfg(test)] a: u8) {
    #[allow(unused)]
    let x = 1;
    #[cfg(test)]
    {
        x;
    }
}
