fn patterns(value: Option<(u8, &str)>, shape: Shape, list: &[u8]) {
    let (a, mut b) = (1, 2);
    let Point { x, y: renamed, .. } = point;
    let [first, .., last] = list else { return };
    let [head, rest @ ..] = list else { panic!() };
    let &(ref r, ref mut m) = &(1, 2);
    match value {
        Some((0..=9, "digit")) => {}
        Some((10.., _)) | None => {}
        Some((n @ 1..10, s)) if s.is_empty() => {}
        _ => {}
    }
    match shape {
        Shape::Empty => {}
        Shape::Circle(r) if r > 1.0 => {}
        Shape::Rect { w, h: 0 } => {}
        Shape::Rect { .. } => {}
        Shape::Code => {}
    }
    match c {
        'a'..='z' | 'A'..='Z' => {}
        '0'..='9' => {}
        i32::MIN..=-1 => {}
        -5 => {}
        CONST => {}
        path::to::CONST => {}
        <T as Trait>::ASSOC => {}
        (x, y) => {}
        [a, b, ..] => {}
        &mut v => {}
        ref v => {}
        mac!() => {}
    }
    if let Some(x) | Some(x) = value {}
    let | a | b = c;
}
