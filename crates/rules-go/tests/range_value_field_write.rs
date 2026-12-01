mod common;

use common::example;

#[test]
fn range_value_field_write() {
    example(
        "range-value-field-write",
        r#"package p

type Item struct {
	Name  string
	Count int
}

type Named = string

type Base struct{ Count int }

type Wrapped struct {
	*Base
	Name string
}

func reset(items []Item, byName map[string]Item, ptrs []*Item, names []Named) int {
	for _, item := range items {
		item.Count = 0 // want "`item.Count` changes a copy of the element, not the element"
	}
	for _, item := range byName {
		item.Count++ // want "`item.Count` changes a copy of the element, not the element"
	}
	for _, p := range ptrs {
		p.Count = 0
	}
	total := 0
	for _, item := range items {
		item.Count *= 2
		total += item.Count
	}
	for _, item := range items {
		item.Name = "x"
		use(item)
	}
	var wrapped []Wrapped
	for _, w := range wrapped {
		w.Count = 0
	}
	for i := range items {
		items[i].Count = 0
	}
	return total
}

func use(Item) {}
"#,
    );
}
