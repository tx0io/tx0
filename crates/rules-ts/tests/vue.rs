mod common;

use common::example;

#[test]
fn required_prop_with_default() {
    example(
        "required-prop-with-default",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  props: {
    size: { type: Number, required: true, default: 10 }, // want "the prop `size` is required, so its default is never used"
    label: { type: String, default: "" },
  },
});
"#,
    );
}

#[test]
fn prop_mutation() {
    example(
        "prop-mutation",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  props: ["value"],
  methods: {
    clear() {
      this.value = ""; // want "the prop `value` is assigned in the child"
    },
  },
});
"#,
    );
}

#[test]
fn untyped_props() {
    example(
        "untyped-props",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  props: ["size", "label"], // want "these props are declared without types"
});
"#,
    );
}

#[test]
fn emit_without_declaration() {
    example(
        "emit-without-declaration",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  methods: {
    pick() {
      this.$emit("picked", 1); // want "the event `picked` is not declared in `emits`"
    },
  },
});
"#,
    );
}

#[test]
fn async_computed() {
    example(
        "async-computed",
        r#"
import { computed, ref } from "vue";
const id = ref(1);
export const user = computed(async () => fetch(`/users/${id.value}`)); // want "this computed value is async"
export const name = computed(() => String(id.value));
"#,
    );
}

#[test]
fn computed_with_side_effect() {
    example(
        "computed-with-side-effect",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  data: () => ({ items: [3, 1, 2], count: 0 }),
  computed: {
    sorted() {
      return this.items.sort(); // want "the computed property `sorted` changes component state"
    },
  },
});
"#,
    );
}

#[test]
fn ref_used_without_value() {
    example(
        "ref-used-without-value",
        r#"
import { ref } from "vue";
const count = ref(0);
export const next = count + 1; // want "`count` is a ref; its value is `.value`"
export const fine = count.value + 1;
"#,
    );
}

#[test]
fn vue_prop_type_as_string() {
    example(
        "vue-prop-type-as-string",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  props: {
    label: { type: "String" }, // want "the type of `label` is the string"
    size: { type: Number },
  },
});
"#,
    );
}

#[test]
fn component_field_clash() {
    example(
        "component-field-clash",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  props: { title: String },
  data() {
    return { title: "", open: false }; // want "`title` is also defined in `props`"
  },
});
"#,
    );
}

#[test]
fn class_style_vue_component() {
    example(
        "class-style-vue-component",
        r#"
import { Component, Vue } from "vue-property-decorator"; // want "`vue-property-decorator` is deprecated"
export { Component, Vue };
"#,
    );
}

#[test]
fn vue_mixins_option() {
    example(
        "vue-mixins-option",
        r#"
import { defineComponent } from "vue";
const logging = { methods: { log() {} } };
export default defineComponent({
  mixins: [logging], // want "this component takes behaviour from mixins"
});
"#,
    );
}

#[test]
fn state_write_in_updated_hook() {
    example(
        "state-write-in-updated-hook",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  data: () => ({ renders: 0 }),
  updated() {
    this.renders++;
    this.renders = this.renders + 1; // want "this changes state after every render"
  },
});
"#,
    );
}

#[test]
fn ref_without_type() {
    example(
        "ref-without-type",
        r#"
import { ref } from "vue";
export const user = ref(null); // want "this ref has no type for the value it will hold"
export const count = ref(0);
export const typed = ref<string | null>(null);
"#,
    );
}

#[test]
fn component_data_object() {
    example(
        "component-data-object",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  data: { open: false }, // want "this `data` object is shared by every instance"
});
export const Panel = defineComponent({
  data() {
    return { open: false };
  },
});
"#,
    );
}

#[test]
fn props_destructured_in_setup() {
    example(
        "props-destructured-in-setup",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  props: { title: String },
  setup(props) {
    const { title } = props; // want "destructuring props here loses their reactivity"
    return { title };
  },
});
"#,
    );
}

#[test]
fn arrow_option_uses_this() {
    example(
        "arrow-option-uses-this",
        r#"
import { defineComponent } from "vue";
export default defineComponent({
  data: () => ({ count: 0 }),
  methods: {
    inc: () => this.count++, // want "this arrow function uses `this`, which is not the component"
    dec() {
      this.count--;
    },
  },
});
"#,
    );
}
