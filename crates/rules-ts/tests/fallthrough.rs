mod common;

use common::example;

#[test]
fn fallthrough() {
    example(
        "fallthrough",
        r#"
function run(kind: number, log: (s: string) => void) {
  switch (kind) {
    case 1:
      log("one");
    case 2: // want "the case before `case 2:` runs on into it"
      log("two");
      break;
    case 3:
    case 4:
      log("three or four");
      // falls through
    case 5:
      if (kind) {
        return;
      }
      log("five");
    default: // want "the case before `default:` runs on into it"
      log("other");
  }
  switch (kind) {
    case 1: {
      log("one");
      // fallthrough
    }
    case 2:
      throwError("two");
    case 3:
      if (kind) {
        break;
      } else {
        return;
      }
    case 4:
      log("four");
  }
}

declare function throwError(message: string): never;
"#,
    );
}

#[test]
fn fallthrough_after_try_switch_and_labels() {
    example(
        "fallthrough",
        r#"
function compound(kind: number, items: number[], log: (s: string) => void) {
  switch (kind) {
    case 0:
      try {
        return 0;
      } finally {
        log("finally");
      }
    case 1:
      try {
        log("try");
      } finally {
        return 1;
      }
    case 2:
      try {
        return 2;
      } catch {
        log("caught");
      }
    case 3: // want "the case before `case 3:` runs on into it"
      try {
        return 3;
      } catch (e) {
        throw e;
      }
    case 4:
      switch (items.length) {
        case 0:
          return 4;
        default:
          return 5;
      }
    case 5:
      switch (items.length) {
        case 0:
          break;
        default:
          return 6;
      }
    case 6: // want "the case before `case 6:` runs on into it"
      switch (items.length) {
        case 0:
          return 7;
      }
    case 7: // want "the case before `case 7:` runs on into it"
      switch (items.length) {
        case 0:
          return 8;
        default:
          log("other");
      }
    case 8: // want "the case before `case 8:` runs on into it"
      outer: {
        if (items.length) break outer;
        return 9;
      }
    case 9: // want "the case before `case 9:` runs on into it"
      stop: {
        return 10;
      }
    case 10:
      log("ten");
  }
}
"#,
    );
}

#[test]
fn fallthrough_after_loops() {
    example(
        "fallthrough",
        r#"
function loops(kind: number, items: number[], log: (s: string) => void) {
  switch (kind) {
    case 0:
      while (true) {
        if (items.length) return 0;
      }
    case 1:
      while (true) {
        for (const item of items) {
          break;
        }
        switch (kind) {
          default:
            break;
        }
        inner: while (kind) {
          break inner;
        }
        const later = () => {
          while (kind) break;
        };
        return later;
      }
    case 2:
      while (true) {
        if (items.length) break;
      }
    case 3: // want "the case before `case 3:` runs on into it"
      for (;;) {
        log("forever");
      }
    case 4:
      for (let i = 0; ; i++) {
        log("forever");
      }
    case 5:
      for (let i = 0; i < 3; i++) {
        log("three times");
      }
    case 6: // want "the case before `case 6:` runs on into it"
      while (kind) {
        log("maybe");
      }
    case 7: // want "the case before `case 7:` runs on into it"
      outer: for (;;) {
        for (const item of items) {
          break outer;
        }
      }
    case 8: // want "the case before `case 8:` runs on into it"
      for (const item of items) {
        return item;
      }
    case 9: // want "the case before `case 9:` runs on into it"
      log("nine");
  }
}
"#,
    );
}

#[test]
fn fallthrough_after_calls_that_never_return() {
    example(
        "fallthrough",
        r#"
function calls(kind: number, fns: (() => void)[], other: { exit(code: number): void }) {
  switch (kind) {
    case 0:
      process.exit(1);
    case 1:
      assertNever(kind);
    case 2:
      other.exit(2);
    case 3: // want "the case before `case 3:` runs on into it"
      fns[0]();
    case 4: // want "the case before `case 4:` runs on into it"
      (fail)("four");
    case 5: // want "the case before `case 5:` runs on into it"
      (fail("five"));
    case 6:
      exit(6);
    case 7: // want "the case before `case 7:` runs on into it"
      return;
  }
}

declare const process: { exit(code: number): never };
declare function assertNever(value: unknown): never;
declare function fail(message: string): never;
declare function exit(code: number): void;
"#,
    );
}
