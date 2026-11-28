use tx0_php::kind::NAME;
use tx0_rule::Context;

rule! {
    /// A file that declares more than one class, interface, trait or enum: autoloaders that
    /// map one name to one file find only the first, and readers look for each class in a
    /// file of its name. Anonymous classes are not counted.
    MultipleClassesPerFile,
    "multiple-classes-per-file",
    Strict,
    Note,
    ["style"],
    "a file declares more than one class",
}

fn check(cx: &mut Context<'_>) {
    let mut declared: Vec<_> = [
        tx0_php::kind::CLASS_DECL,
        tx0_php::kind::INTERFACE_DECL,
        tx0_php::kind::TRAIT_DECL,
        tx0_php::kind::ENUM_DECL,
    ]
    .into_iter()
    .flat_map(|k| cx.nodes_of(k))
    .filter_map(|c| c.child(NAME))
    .collect();
    declared.sort_by_key(|n| n.text_range().start);
    for name in declared.into_iter().skip(1) {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` is another class in this file"))
            .note("move it to a file of its own")
            .emit();
    }
}
