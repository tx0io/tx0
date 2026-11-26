mod toy;

use toy::parse;
use tx0_fingerprint::Fingerprint;
use tx0_testkit::{Rng, for_each_seed};

/// Random nested lists, printed with random layout. The same seed for `shape` gives the
/// same tokens; `layout` only changes whitespace and plain comments.
fn render(shape: u64, layout: u64) -> String {
    fn list(shape: &mut Rng, layout: &mut Rng, depth: u32, out: &mut String) {
        out.push('(');
        for _ in 0..shape.below(4) {
            gap(layout, out);
            if depth < 3 && shape.chance(1, 3) {
                list(shape, layout, depth + 1, out);
            } else {
                out.push_str(shape.pick(&["a", "b", "cd"]));
            }
        }
        gap(layout, out);
        out.push(')');
    }
    fn gap(layout: &mut Rng, out: &mut String) {
        out.push_str(layout.pick(&[" ", "  ", "\n", " ;note\n", "\t"]));
    }
    let (mut shape, mut layout) = (Rng::new(shape), Rng::new(layout));
    let mut out = String::new();
    for _ in 0..=shape.below(5) {
        list(&mut shape, &mut layout, 0, &mut out);
        gap(&mut layout, &mut out);
    }
    out
}

fn items(text: &str) -> Vec<Fingerprint> {
    parse(text.as_bytes()).fingerprint().items.into_iter().map(|(_, fp)| fp).collect()
}

#[test]
fn layout_does_not_change_fingerprints() {
    for_each_seed(500, |seed| {
        let a = parse(render(seed, 1).as_bytes()).fingerprint();
        let b = parse(render(seed, 2).as_bytes()).fingerprint();
        assert_eq!(a.file, b.file);
        assert_eq!(
            a.items.iter().map(|i| i.1).collect::<Vec<_>>(),
            b.items.iter().map(|i| i.1).collect::<Vec<_>>()
        );
    });
}

#[test]
fn an_edit_changes_only_its_item() {
    let before = items("(a b) (c (d)) (e)");
    let after = items("(a b) (c (x)) (e)");
    assert_eq!(before.len(), 3);
    assert_eq!(before[0], after[0]);
    assert_ne!(before[1], after[1]);
    assert_eq!(before[2], after[2]);
    assert_ne!(
        parse(b"(a b) (c (d)) (e)").fingerprint().file,
        parse(b"(a b) (c (x)) (e)").fingerprint().file
    );
}

#[test]
fn structure_and_text_both_count() {
    let file = |text: &str| parse(text.as_bytes()).fingerprint().file;
    assert_ne!(file("(a b)"), file("(a (b))"));
    assert_ne!(file("(a b)"), file("(ab)"));
    assert_ne!(file("(a) (b)"), file("(a b)"));
    assert_ne!(file("(a)"), file("(a) #"));
    assert_eq!(file("(a)"), file(" (a) ; trailing"));
}

#[test]
fn directives_count_and_comments_do_not() {
    let file = |text: &str| parse(text.as_bytes()).fingerprint().file;
    assert_eq!(file("(a)"), file(";plain\n(a)"));
    assert_ne!(file("(a)"), file(";!dir\n(a)"));
    assert_ne!(file(";!one\n(a)"), file(";!two\n(a)"));
    assert_eq!(items(";!dir\n(a) (b)")[1], items("(a) (b)")[1]);
    assert_ne!(items(";!dir\n(a) (b)")[0], items("(a) (b)")[0]);
}

#[test]
fn moving_an_item_keeps_its_fingerprint() {
    let a = items("(a) (b c)");
    let b = items("(b c) (a)");
    assert_eq!(a[0], b[1]);
    assert_eq!(a[1], b[0]);
}
