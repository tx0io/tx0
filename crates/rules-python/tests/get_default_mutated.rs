mod common;

use common::example;

#[test]
fn get_default_mutated() {
    example(
        "get-default-mutated",
        r#"
def group(groups, counts, key, item):
    groups.get(key, []).append(item)  # want "when the key is missing, `append` changes a new default that is then thrown away"
    groups.get(key, set()).add(item)  # want "when the key is missing, `add` changes a new default that is then thrown away"
    counts.get(key, {})["n"] = 1  # want "when the key is missing, this item is set in a new default that is then thrown away"
    groups.setdefault(key, []).append(item)
    groups.get(key, default_list).append(item)
    groups.get(key).append(item)
    found = groups.get(key, [])
    found.append(item)
    total = groups.get(key, []) + [item]
    return total


def shadowed(list, groups, key):
    groups.get(key, list()).append(1)
"#,
    );
}
