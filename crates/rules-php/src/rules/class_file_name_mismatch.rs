use tx0_php::kind::NAME;
use tx0_rule::Context;

rule! {
    /// `class OrderItem` in `order.php`: autoloaders that follow PSR-4 look for a class in
    /// the file of the same name, so a class in a file of another name is not found
    /// unless something includes the file by hand. Only files that declare exactly one
    /// class and whose name starts with an uppercase letter, as such autoloaded files do,
    /// are checked.
    ClassFileNameMismatch,
    "class-file-name-mismatch",
    Strict,
    Note,
    ["style"],
    "a class is declared in a file of another name",
}

fn check(cx: &mut Context<'_>) {
    let declared: Vec<_> = crate::syntax::CLASSES
        .into_iter()
        .filter(|k| *k != tx0_php::kind::ANON_CLASS)
        .flat_map(|k| cx.nodes_of(k))
        .filter_map(|c| c.child(NAME))
        .collect();
    let [name] = declared[..] else { return };
    let file = cx.path().rsplit('/').next().unwrap_or_default();
    let Some(stem) = file.strip_suffix(".php") else { return };
    if !stem.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
        return;
    }
    let text = crate::syntax::text(name);
    if text != stem {
        cx.report(name, format!("`{text}` is declared in `{file}`"))
            .note(format!("name the file `{text}.php`"))
            .emit();
    }
}
