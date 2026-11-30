mod common;

use common::example;

#[test]
fn return_skips_catch() {
    example(
        "return-skips-catch",
        r#"
async function fetchUser(id: string) {
  return id;
}
async function load(id: string) {
  try {
    return fetchUser(id); // want "this promise is returned without `await`"
  } catch (e) {
    return null;
  }
}
async function loadAwaited(id: string) {
  try {
    return await fetchUser(id);
  } catch (e) {
    return null;
  }
}
async function plain(id: string) {
  return fetchUser(id);
}
export async function get(url: string) {
  try { return fetch(url) } catch { return null } // want "this promise is returned without `await`"
}
export async function getJson(url: string, urls: string[]) {
  try {
    if (urls.length > 0) {
      return Promise.all(urls.map((u) => fetch(u))); // want "this promise is returned without `await`"
    }
    return fetch(url).then((r) => r.json()); // want "this promise is returned without `await`"
  } finally {
    done();
  }
}
export async function handled(url: string) {
  try {
    return fetch(url).then((r) => r.json()).catch(() => null);
  } catch {
    return null;
  }
}
export async function awaited(url: string) {
  try {
    return await fetch(url);
  } catch {
    return null;
  }
}
export async function local(url: string) {
  const fetch = (u: string) => u;
  try {
    return fetch(url);
  } catch {
    return null;
  }
}
export function notAsync(url: string) {
  try {
    return fetch(url);
  } catch {
    return null;
  }
}
declare function done(): void;
"#,
    );
}
