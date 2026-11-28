mod common;

use common::example;

#[test]
fn memoize_ignores_extra_arguments() {
    example(
        "memoize-ignores-extra-arguments",
        r#"
import _ from "lodash";
export const price = _.memoize((item: string, currency: string) => lookup(item, currency)); // want "this caches by the first of 2 arguments only"
export const name = _.memoize((id: string) => lookup(id, ""));
declare function lookup(a: string, b: string): number;
"#,
    );
}

#[test]
fn whole_library_import() {
    example(
        "whole-library-import",
        r#"
import _ from "lodash"; // want "this imports all of `lodash` into the bundle"
import { debounce } from "lodash";
export const f = [_, debounce];
"#,
    );
}

#[test]
fn lodash_native_equivalent() {
    example(
        "lodash-native-equivalent",
        r#"
import _ from "lodash";
export const names = _.map([1, 2], String); // want "`_.map` does what `Array.prototype.map` does"
export const deep = _.cloneDeep({ a: 1 });
"#,
    );
}

#[test]
fn shallow_clone_nested_write() {
    example(
        "shallow-clone-nested-write",
        r#"
import _ from "lodash";
export function rename(user: { address: { city: string } }) {
  const copy = _.clone(user);
  copy.address.city = "Berlin"; // want "this changes a nested object that the shallow copy shares"
  return copy;
}
"#,
    );
}

#[test]
fn jquery_utility_call() {
    example(
        "jquery-utility-call",
        r##"
declare const $: any;
export const t = $.trim(" a "); // want "`$.trim` does what `String.prototype.trim` does built in"
export const el = $("#a");
"##,
    );
}

#[test]
fn axios_legacy_helper() {
    example(
        "axios-legacy-helper",
        r#"
declare const axios: any;
export const both = axios.all([axios.get("/a"), axios.get("/b")]); // want "this deprecated Axios helper does what `Promise.all` does"
"#,
    );
}
