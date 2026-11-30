use crate::common::example;

#[test]
fn transmute_to_static() {
    example(
        "transmute-to-static-lifetime",
        r#"
use std::mem;

fn extend<'a>(name: &'a str) -> &'static str {
    unsafe { mem::transmute::<&'a str, &'static str>(name) } // want "`transmute` makes this reference `'static`"
}

fn cached(buffer: &String) -> &'static str {
    let text: &'static str = unsafe { std::mem::transmute(buffer.as_str()) }; // want "`transmute` makes this reference `'static`"
    text
}

fn parser<'a>(input: Parser<'a>) -> Parser<'static> {
    unsafe { mem::transmute::<Parser<'a>, Parser<'static>>(input) } // want "`transmute` makes this reference `'static`"
}

fn documented<'a>(name: &'a str) -> &'static str {
    // SAFETY: the arena that owns `name` lives until the process exits.
    unsafe { mem::transmute::<&'a str, &'static str>(name) }
}

fn mapped<'a>(values: &[&'a [u8]]) -> Vec<&'static [u8]> {
    // SAFETY: the values are cleared before the buffer goes away.
    values.iter().map(|v| unsafe { mem::transmute::<&'a [u8], &'static [u8]>(*v) }).collect()
}

fn bits(value: f32) -> u32 {
    unsafe { mem::transmute::<f32, u32>(value) }
}

fn function(address: usize) -> fn() -> &'static str {
    let f: fn() -> &'static str = unsafe { mem::transmute(address) };
    f
}

fn from_pointer(pointer: *const u8) -> &'static u8 {
    unsafe { mem::transmute::<*const u8, &'static u8>(pointer) }
}

fn already(name: &'static str) -> &'static [u8] {
    unsafe { mem::transmute::<&'static str, &'static [u8]>(name) }
}
"#,
    );
}
