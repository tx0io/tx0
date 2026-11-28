fn operators(a: u32, b: u32) -> bool {
    let x = a + b * 2 - (a / b) % 3;
    let y = a << 2 | b >> 1 & 0xff ^ 7;
    let z = !true || a == b && a != b && a < b && a <= b && a > b && a >= b;
    let mut w = 0;
    w += 1;
    w -= 1;
    w >>= 2;
    w <<= 2;
    let r = 0..10;
    let s = ..=5;
    let t = a as u64 as f64;
    let neg = -x;
    let d = *&w;
    let rf = &mut w;
    let raw = &raw const w;
    z
}

fn postfix(v: Vec<(u8, (u8, u8))>) -> Option<u8> {
    let first = v[0].1.0;
    let len = v.len();
    let m = v.iter().map(|(a, _)| *a).max()?;
    let field = v.get(0)?.0;
    Some(first + m + field)
}

async fn awaiting() -> Result<(), Error> {
    let body = fetch().await?;
    let block = async move { 1 }.await;
    Ok(())
}

fn control(items: &[u8]) -> u8 {
    let x = if items.is_empty() { 0 } else if items.len() == 1 { 1 } else { 2 };
    let y = match x {
        0 => 10,
        1 | 2 if x > 0 => {
            20
        }
        _ => 30,
    };
    'outer: for i in 0..10 {
        while let Some(x) = it.next() {
            if x == i {
                continue 'outer;
            }
            break 'outer;
        }
    }
    let value = loop {
        break 5;
    };
    let labeled = 'block: {
        if x == 0 {
            break 'block 1;
        }
        2
    };
    unsafe { danger() };
    const { assert!(true) };
    x + y
}

fn structs() {
    let p = Point { x: 1, y: 2 };
    let q = Point { x: 3, ..p };
    let r = Point { x, y };
    let t = Tuple { 0: 1, 1: 2 };
    let u = ();
    let tup = (1,);
    let arr = [0u8; 16];
    let list = [1, 2, 3];
    if p == (Point { x: 1, y: 2 }) {}
    for x in (Point { x: 0, y: 0 }).iter() {}
}

fn closures() {
    let add = |a: u8, b: u8| -> u8 { a + b };
    let unit = || ();
    let moved = move || items.len();
    let asynchronous = async || 1;
    let nested = |x| move |y| x + y;
    let hr = for<'a> |x: &'a u8| -> &'a u8 { x };
}

fn chains() -> Result<(), E> {
    let a = if let Some(x) = opt && let Ok(y) = res && x > y { x } else { 0 };
    while let Some(x) = stack.pop() && x > 0 {}
    match x {
        _ => {}
    }
    .to_string();
    (_, b) = (1, 2);
    Ok(())
}
