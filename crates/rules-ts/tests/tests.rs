mod common;

use common::{example, example_tsx};

#[test]
fn focused_test() {
    example(
        "focused-test",
        r#"
describe("math", () => {
  it.only("adds", () => {}); // want "only this test or suite runs"
  it("subtracts", () => {});
});
"#,
    );
}

#[test]
fn skipped_test() {
    example(
        "skipped-test",
        r#"
describe("cache", () => {
  it.skip("expires", () => {}); // want "this test is skipped and does not run"
  it("refreshes", () => {});
});
"#,
    );
}

#[test]
fn early_return_in_test() {
    example(
        "early-return-in-test",
        r#"
it("reads the token", () => {
  if (!process.env.TOKEN) {
    return; // want "this test returns early"
  }
  expect(process.env.TOKEN).toBeTruthy();
});
"#,
    );
}

#[test]
fn test_checks_nothing() {
    example(
        "test-checks-nothing",
        r#"
it("loads the config", () => { // want "this test calls nothing, so it checks nothing"
  const config = { port: 80 };
});
it("parses", () => {
  expect(parse("1")).toBe(1);
});
declare function parse(s: string): number;
"#,
    );
}

#[test]
fn test_sleeps_fixed_time() {
    example(
        "test-sleeps-fixed-time",
        r#"
it("shows the banner", async () => {
  await sleep(500); // want "this test waits for a fixed time"
  expect(banner()).toBe(true);
});
declare function sleep(ms: number): Promise<void>;
declare function banner(): boolean;
"#,
    );
}

#[test]
fn expect_without_matcher() {
    example(
        "expect-without-matcher",
        r#"
it("works", () => {
  expect(add(1, 2)); // want "this `expect` has no matcher"
  expect(add(1, 2)).toBe(3);
});
declare function add(a: number, b: number): number;
"#,
    );
}

#[test]
fn expected_value_first() {
    example(
        "expected-value-first",
        r#"
it("counts", () => {
  expect(3).toBe(count()); // want "the expected literal is given where the actual value goes"
  assert.equal(3, count()); // want "the expected literal is given"
  expect(count()).toBe(3);
});
declare function count(): number;
declare const assert: { equal(a: unknown, b: unknown): void };
"#,
    );
}

#[test]
fn assertion_compares_value_to_itself() {
    example(
        "assertion-compares-value-to-itself",
        r#"
it("keeps the name", () => {
  const user = { name: "a" };
  expect(user.name).toBe(user.name); // want "this assertion compares a value with itself"
  expect(user.name).toBe("a");
});
"#,
    );
}

#[test]
fn literal_only_assertion() {
    example(
        "literal-only-assertion",
        r#"
it("placeholder", () => {
  expect(true).toBe(true); // want "this assertion compares literals"
  expect(run()).toBe(true);
});
declare function run(): boolean;
"#,
    );
}

#[test]
fn comparison_wrapped_in_matcher() {
    example(
        "comparison-wrapped-in-matcher",
        r#"
it("compares", () => {
  expect(total() === 3).toBe(true); // want "this asserts the boolean of a comparison"
  expect(total()).toBe(3);
});
declare function total(): number;
"#,
    );
}

#[test]
fn throw_assertion_without_error() {
    example(
        "throw-assertion-without-error",
        r#"
it("rejects bad input", () => {
  expect(() => parse("")).toThrow(); // want "this accepts any error"
  expect(() => parse("")).toThrow(SyntaxError);
});
declare function parse(s: string): number;
"#,
    );
}

#[test]
fn code_after_done() {
    example(
        "code-after-done",
        r#"
it("emits", (done) => {
  emitter.on("x", () => {});
  done();
  expect(emitter.count).toBe(1); // want "this runs after `done()` has ended the test"
});
declare const emitter: { on(e: string, f: () => void): void; count: number };
"#,
    );
}

#[test]
fn oversized_test_timeout() {
    example(
        "oversized-test-timeout",
        r#"
describe("slow", function () {
  this.timeout(99999999999); // want "this timeout is larger than timers allow"
  this.timeout(5000);
});
"#,
    );
}

#[test]
fn negated_assertion_with_detail() {
    example(
        "negated-assertion-with-detail",
        r#"
it("does not throw", () => {
  expect(run).to.not.throw(TypeError); // want "this negated assertion also passes"
  expect(run).to.not.throw();
});
declare function run(): void;
"#,
    );
}

#[test]
fn duplicate_test_title() {
    example(
        "duplicate-test-title",
        r#"
describe("sum", () => {
  it("adds", () => {});
  it("adds", () => {}); // want "another test in this suite has the same title"
});
describe("product", () => {
  it("adds", () => {});
});
"#,
    );
}

/// Playwright names suites and hooks after `test`: the same title in two `test.describe`
/// blocks is no duplicate (keycloak, kratos, documenso).
#[test]
fn duplicate_test_title_in_playwright_suites() {
    example(
        "duplicate-test-title",
        r#"
test.describe("Desktop view", () => {
  test.beforeEach(async () => {});
  test("shows the menu", async () => {});
});
test.describe.serial("Mobile view", () => {
  test("shows the menu", async () => {});
  test("shows the menu", async () => {}); // want "another test in this suite has the same title"
});
"#,
    );
}

#[test]
fn empty_test_title() {
    example(
        "empty-test-title",
        r#"
it("", () => {}); // want "this title is empty"
it("works", () => {});
"#,
    );
}

#[test]
fn hook_after_test() {
    example(
        "hook-after-test",
        r#"
describe("db", () => {
  it("reads", () => {});
  beforeEach(() => {}); // want "`beforeEach` comes after tests it also applies to"
});
test.describe("api", () => {
  test("reads", async () => {});
  test.afterEach(async () => {}); // want "`afterEach` comes after tests it also applies to"
});
"#,
    );
}

#[test]
fn forced_ui_action() {
    example(
        "forced-ui-action",
        r#"
declare const cy: any;
it("submits", () => {
  cy.get("button").click({ force: true }); // want "`click` is forced"
  cy.get("button").click();
});
"#,
    );
}

#[test]
fn assertion_outside_test() {
    example(
        "assertion-outside-test",
        r#"
describe("config", () => {
  const config = load();
  expect(config).toBeDefined(); // want "this assertion runs while tests are collected"
  it("has a port", () => {
    expect(config.port).toBe(80);
  });
});
declare function load(): { port: number };
"#,
    );
}

#[test]
fn async_describe_callback() {
    example(
        "async-describe-callback",
        r#"
describe("api", async () => { // want "this suite callback is async"
  it("works", () => {});
});
"#,
    );
}

/// Vitest awaits an async suite callback while it collects the tests (axios, hono, trpc).
#[test]
fn async_describe_callback_under_vitest() {
    use tx0_rule::testing::{Setup, run_as};
    let rule = common::rule("async-describe-callback");
    let text = "describe(\"api\", async () => {\n  it(\"works\", () => {});\n});\n";
    let count = |text: &str, project: Option<&str>| {
        let setup = Setup { path: "test/api.test.ts", project, ..Setup::default() };
        run_as(&tx0_ts_rules::pack(tx0_ts::Dialect::TYPESCRIPT), rule.as_ref(), text, &setup).findings.len()
    };
    assert_eq!(count(text, None), 1);
    assert_eq!(count(text, Some("")), 1);
    assert_eq!(count(text, Some("vitest")), 0);
    // A Mocha spec that the patterns of the Vitest config leave out is still reported
    // (matomo: Vue unit tests on Vitest, UI specs on Mocha).
    let spec = |path: &str, project: &str| {
        let setup = Setup { path, project: Some(project), ..Setup::default() };
        run_as(&tx0_ts_rules::pack(tx0_ts::Dialect::TYPESCRIPT), rule.as_ref(), text, &setup).findings.len()
    };
    assert_eq!(spec("tests/UI/specs/PeriodSelector_spec.js", "vitest"), 1);
    assert_eq!(spec("plugins/A/tests/UI/A_spec.js", "vitest\nplugins/*/vue/**/*.spec.[tj]s"), 1);
    assert_eq!(spec("plugins/A/vue/src/A.spec.ts", "vitest\nplugins/*/vue/**/*.spec.[tj]s"), 0);
    let imported = format!("import {{ describe, it }} from \"vitest\";\n{text}");
    assert_eq!(count(&imported, None), 0);
    // node:test awaits an async suite too (release-it).
    let node = format!("import {{ describe, test }} from 'node:test';\n{text}");
    assert_eq!(count(&node, None), 0);
    let required = format!("const {{ describe }} = require('node:test');\n{text}");
    assert_eq!(count(&required, None), 0);
    // A Mocha spec that requires `node:test` inside a test, as a value (node-red).
    let inside = format!("{text}\nit(\"loads\", function () {{\n  require(\"node:test\");\n}});\n");
    assert_eq!(count(&inside, None), 1);
}

#[test]
fn unawaited_async_assertion() {
    example(
        "unawaited-async-assertion",
        r#"
it("loads", async () => {
  expect(load()).resolves.toBe(1); // want "this assertion on a promise is not awaited"
  await expect(load()).resolves.toBe(1);
});
declare function load(): Promise<number>;
"#,
    );
}

#[test]
fn done_callback_with_promise() {
    example(
        "done-callback-with-promise",
        r#"
it("saves", async (done) => { // want "this test takes a completion callback and is async"
  await save();
  done();
});
declare function save(): Promise<void>;
"#,
    );
}

#[test]
fn interpolated_inline_snapshot() {
    example(
        "interpolated-inline-snapshot",
        r#"
it("renders", () => {
  const name = "a";
  expect(render(name)).toMatchInlineSnapshot(`<p>${name}</p>`); // want "this inline snapshot has substitutions"
  expect(render(name)).toMatchInlineSnapshot(`<p>a</p>`);
});
declare function render(s: string): string;
"#,
    );
}

#[test]
fn test_table_without_rows() {
    example(
        "test-table-without-rows",
        r#"
it.each([])("parses %s", (input) => { // want "this table has no rows"
  expect(input).toBeDefined();
});
"#,
    );
}

#[test]
fn duplicate_test_table_row() {
    example(
        "duplicate-test-table-row",
        r#"
it.each([
  [1, 2],
  [1, 2], // want "this row repeats an earlier one"
  [2, 3],
])("adds %i", (a, b) => {
  expect(a + 1).toBe(b);
});
"#,
    );
}

#[test]
fn ui_test_debug_call() {
    example(
        "ui-test-debug-call",
        r#"
declare const cy: any;
it("logs in", () => {
  cy.visit("/");
  cy.pause(); // want "`cy.pause` is a debugging call"
});
"#,
    );
}

#[test]
fn double_act_wrapping() {
    example_tsx(
        "double-act-wrapping",
        r#"
import { render, fireEvent, act } from "@testing-library/react";
declare const App: () => null;
it("clicks", () => {
  act(() => { // want "Testing Library wraps this call in `act` already"
    render(<App />);
  });
  act(() => {
    jest.runAllTimers();
  });
});
declare const jest: any;
"#,
    );
}

#[test]
fn global_regex_in_query() {
    example(
        "global-regex-in-query",
        r#"
import { screen } from "@testing-library/react";
it("finds", () => {
  screen.getByText(/save/gi); // want "`getByText` with a `g` regular expression"
  screen.getByText(/save/i);
});
"#,
    );
}

#[test]
fn action_in_wait_for() {
    example(
        "action-in-wait-for",
        r#"
declare const screen: any;
declare const fireEvent: any;
declare function waitFor(f: () => void): Promise<void>;
it("opens", async () => {
  await waitFor(() => {
    fireEvent.click(screen.getByText("Open")); // want "this event is fired again every time"
  });
});
"#,
    );
}

#[test]
fn fire_event_on_promise() {
    example(
        "fire-event-on-promise",
        r#"
import { screen } from "@testing-library/react";
import { fireEvent } from "@testing-library/react";
it("clicks", async () => {
  fireEvent.click(screen.findByText("Go")); // want "this is a promise of the element"
  fireEvent.click(await screen.findByText("Go"));
});
"#,
    );
}

#[test]
fn snapshot_in_wait_for() {
    example(
        "snapshot-in-wait-for",
        r#"
declare function waitFor(f: () => void): Promise<void>;
declare const container: any;
it("renders", async () => {
  await waitFor(() => expect(container).toMatchSnapshot()); // want "this snapshot is taken on every retry"
});
"#,
    );
}

#[test]
fn wait_for_instead_of_find() {
    example(
        "wait-for-instead-of-find",
        r#"
import { screen } from "@testing-library/react";
declare function waitFor(f: () => unknown): Promise<void>;
it("shows", async () => {
  await waitFor(() => screen.getByText("Done")); // want "a `findBy` query waits for the element"
  await screen.findByText("Done");
});
"#,
    );
}

#[test]
fn unawaited_find_query() {
    example(
        "unawaited-find-query",
        r#"
import { screen } from "@testing-library/react";
it("shows", async () => {
  screen.findByText("Done"); // want "this query's promise is dropped"
  await screen.findByText("Done");
});
"#,
    );
}

#[test]
fn query_presence_mismatch() {
    example(
        "query-presence-mismatch",
        r#"
import { screen } from "@testing-library/react";
it("hides", () => {
  expect(screen.getByText("Menu")).not.toBeInTheDocument(); // want "`getByText` throws when the element is missing"
  expect(screen.queryByText("Menu")).not.toBeInTheDocument();
});
"#,
    );
}

#[test]
fn unawaited_user_event() {
    example(
        "unawaited-user-event",
        r#"
declare const userEvent: any;
declare const screen: any;
it("types", async () => {
  const user = userEvent.setup();
  user.click(screen.getByRole("button")); // want "`click` returns a promise that is not awaited"
  await user.click(screen.getByRole("button"));
});
"#,
    );
}

#[test]
fn awaited_sync_query() {
    example(
        "awaited-sync-query",
        r#"
import { screen } from "@testing-library/react";
it("shows", async () => {
  const el = await screen.getByText("Done"); // want "`getByText` returns at once"
  expect(el).toBeTruthy();
});
"#,
    );
}

#[test]
fn async_callback_in_throw_assertion() {
    example(
        "async-callback-in-throw-assertion",
        r#"
it("fails", async () => {
  expect(async () => fetchUser()).toThrow(); // want "an async function rejects instead of throwing"
  await expect(fetchUser()).rejects.toThrow();
});
declare function fetchUser(): Promise<void>;
"#,
    );
}

#[test]
fn combined_assertion() {
    example(
        "combined-assertion",
        r#"
it("is valid", () => {
  expect(user.name && user.email).toBeTruthy(); // want "this assertion joins several conditions"
  expect(user.name).toBeTruthy();
});
declare const user: { name: string; email: string };
"#,
    );
}

#[test]
fn mock_call_not_at_top_level() {
    example(
        "mock-call-not-at-top-level",
        r#"
declare const jest: any;
jest.mock("./db");
it("reads", () => {
  jest.mock("./cache"); // want "this mock is inside a function"
});
"#,
    );
}

#[test]
fn quiet_network_wait() {
    example(
        "quiet-network-wait",
        r#"
declare const page: any;
it("loads", async () => {
  await page.goto("/", { waitUntil: "networkidle" }); // want "waiting for an idle network"
  await page.goto("/");
});
"#,
    );
}
