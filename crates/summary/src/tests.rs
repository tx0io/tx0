use super::*;

#[test]
fn paths_are_cut_at_the_depth_limit() {
    let mut path = AccessPath::root(Root::Param(0));
    for _ in 0..6 {
        path = path.with(Field::Elem);
    }
    assert_eq!(path.fields.len(), MAX_PATH_DEPTH);
    assert!(path.star);
}
