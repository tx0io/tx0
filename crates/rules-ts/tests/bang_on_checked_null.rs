mod common;

use common::example;

#[test]
fn bang_on_checked_null() {
    example(
        "bang-on-checked-null",
        r#"
interface User {
  id: string;
  name?: string;
}
export function show(user: User | null, other: User | undefined, count: number | null) {
  if (user == null) {
    console.log(user!.id); // want "`user` is asserted to be set where the check above found it is not"
  }
  if (other !== undefined) {
    console.log(other.id);
  } else {
    console.log(other!.id); // want "`other` is asserted to be set where the check above found it is not"
  }
  const label = !user ? user!.name : "none"; // want "`user` is asserted to be set where the check above found it is not"
  if (!user && count) {
    return user!.id; // want "`user` is asserted to be set where the check above found it is not"
  }
  if (!count) {
    return count!;
  }
  if (!user || count) {
    return user!.id;
  }
  if (user === null) {
    user = { id: "new" };
    return user!.id;
  }
  if (user != null) {
    return user!.id;
  }
  return label;
}

let client: User | null = null;
function connect() {
  client = { id: "c" };
}
export function getClient(): User {
  if (client === null) {
    connect();
    return client!;
  }
  return client;
}

export function later(user: User | null) {
  if (user === null) {
    return () => user!.id;
  }
  return () => user.id;
}
"#,
    );
}
