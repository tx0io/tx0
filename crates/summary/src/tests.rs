use super::*;

#[test]
fn paths_are_cut_at_the_depth_limit() {
    let mut path = AccessPath::root(Root::Param(0));
    for _ in 0..6 {
        path = path.with(Field::Elem);
    }
    assert_eq!(path.fields.len(), MAX_PATH_DEPTH);
    assert!(path.star);
    assert_eq!(path.depth(), MAX_PATH_DEPTH + 1);
}

#[test]
fn the_unknown_summary_is_canonical_and_opaque() {
    let u = Summary::unknown();
    assert_eq!(u.clone().canonical(), u);
    assert!(u.completeness.has(Completeness::OPAQUE));
    assert_eq!(Summary::decode(&u.encode()), Ok(u));
}

#[test]
fn the_empty_summary_encodes_in_a_few_bytes() {
    let bytes = Summary::default().encode();
    assert_eq!(bytes, [SUMMARY_VERSION, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}
