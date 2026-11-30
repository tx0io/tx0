mod common;

use common::example_tsx;

#[test]
fn state_set_during_render() {
    example_tsx(
        "state-set-during-render",
        r#"
import { useState } from "react";
export function Counter() {
  const [count, setCount] = useState(0);
  setCount(count + 1); // want "this state is set on every render"
  return <p>{count}</p>;
}
export function Derived({ value }: { value: number }) {
  const [last, setLast] = useState(value);
  if (last !== value) {
    setLast(value);
  }
  return <p>{last}</p>;
}
"#,
    );
}

#[test]
fn state_set_to_itself() {
    example_tsx(
        "state-set-to-itself",
        r#"
import { useState } from "react";
export function Toggle() {
  const [on, setOn] = useState(false);
  return <button type="button" onClick={() => setOn(on)}>x</button>; // want "this sets the state to the value it already has"
}
export function Flip() {
  const [on, setOn] = useState(false);
  return <button type="button" onClick={() => setOn(!on)}>x</button>;
}
"#,
    );
}

#[test]
fn random_key() {
    example_tsx(
        "random-key",
        r#"
export function List({ items }: { items: string[] }) {
  return <ul>{items.map((item) => <li key={Math.random()}>{item}</li>)}</ul>; // want "this key is new on every render"
}
export function Stable({ items }: { items: { id: string }[] }) {
  return <ul>{items.map((item) => <li key={item.id}>x</li>)}</ul>;
}
"#,
    );
}

#[test]
fn render_result_used() {
    example_tsx(
        "render-result-used",
        r#"
import ReactDOM from "react-dom";
export const instance = ReactDOM.render(<div />, document.body); // want "the value of the legacy `ReactDOM.render` is used"
ReactDOM.render(<div />, document.body);
"#,
    );
}

#[test]
fn state_setter_naming() {
    example_tsx(
        "state-setter-naming",
        r#"
import { useState } from "react";
export function Form() {
  const [name, updateName] = useState(""); // want "the setter of `name` is conventionally named `setName`"
  const [age, setAge] = useState(0);
  return <p onClick={() => { updateName("x"); setAge(age); }}>{name}</p>;
}
"#,
    );
}

#[test]
fn set_state_reads_state() {
    example_tsx(
        "set-state-reads-state",
        r#"
import { Component } from "react";
export class Counter extends Component<object, { n: number }> {
  state = { n: 0 };
  inc() {
    this.setState({ n: this.state.n + 1 }); // want "this reads `this.state` to compute an update"
  }
  dec() {
    this.setState((s) => ({ n: s.n - 1 }));
  }
}
"#,
    );
}

#[test]
fn component_function_reads_this() {
    example_tsx(
        "component-function-reads-this",
        r#"
export function Greeting(props: { name: string }) {
  return <p>{this.props.name}</p>; // want "`this` is `undefined` in a function component"
}
export function Plain(props: { name: string }) {
  return <p>{props.name}</p>;
}
"#,
    );
}

#[test]
fn pure_component_update_check() {
    example_tsx(
        "pure-component-update-check",
        r#"
import { PureComponent } from "react";
export class Row extends PureComponent<{ id: string }> {
  shouldComponentUpdate() { // want "a `PureComponent` with `shouldComponentUpdate`"
    return true;
  }
  render() {
    return <div>{this.props.id}</div>;
  }
}
"#,
    );
}

#[test]
fn find_dom_node_call() {
    example_tsx(
        "find-dom-node-call",
        r#"
import ReactDOM from "react-dom";
export function size(c: any) {
  return ReactDOM.findDOMNode(c); // want "`findDOMNode` is removed from React"
}
"#,
    );
}

#[test]
fn is_mounted_call() {
    example_tsx(
        "is-mounted-call",
        r#"
import { Component } from "react";
export class Clock extends Component {
  tick() {
    if (this.isMounted()) { // want "`isMounted` is not available on class components"
      this.forceUpdate();
    }
  }
}
"#,
    );
}

#[test]
fn unsafe_will_lifecycle() {
    example_tsx(
        "unsafe-will-lifecycle",
        r#"
import { Component } from "react";
export class Feed extends Component {
  componentWillMount() { // want "`componentWillMount` runs before renders"
    this.setState({});
  }
  componentDidMount() {
    this.setState({});
  }
}
"#,
    );
}

#[test]
fn react_api_gone_in_v19() {
    example_tsx(
        "react-api-gone-in-v19",
        r#"
import React from "react";
import ReactDOM from "react-dom";
ReactDOM.render(<div />, document.body); // want "`ReactDOM.render` is deprecated since React 18"
export const types = React.PropTypes; // want "`React.PropTypes` is removed"
"#,
    );
}

#[test]
fn render_without_return() {
    example_tsx(
        "render-without-return",
        r#"
import { Component } from "react";
export class Card extends Component {
  render() { // want "this `render` never returns what it should show"
    <div>card</div>;
  }
}
export class Good extends Component {
  render() {
    return <div>card</div>;
  }
}
"#,
    );
}

#[test]
fn number_before_jsx_and() {
    example_tsx(
        "number-before-jsx-and",
        r#"
export function List({ items }: { items: string[] }) {
  return <div>{items.length && <ul>x</ul>}</div>; // want "when `length` is 0, this renders `0`"
}
export function Fine({ items }: { items: string[] }) {
  return <div>{items.length > 0 && <ul>x</ul>}</div>;
}
"#,
    );
}

#[test]
fn children_prop() {
    example_tsx(
        "children-prop",
        r#"
export const A = () => <div children="text" />; // want "`children` is passed as an attribute"
export const B = () => <div>text</div>;
"#,
    );
}

#[test]
fn unstable_context_value() {
    example_tsx(
        "unstable-context-value",
        r#"
import { createContext } from "react";
const Theme = createContext({ dark: false });
export function App({ dark }: { dark: boolean }) {
  return <Theme.Provider value={{ dark }}>x</Theme.Provider>; // want "this value is new on every render"
}
"#,
    );
}

#[test]
fn jsx_prop_new_function() {
    example_tsx(
        "jsx-prop-new-function",
        r#"
declare const Row: (p: { onPick: () => void }) => null;
export function List({ pick }: { pick: (n: number) => void }) {
  return <Row onPick={() => pick(1)} />; // want "this attribute gets a new function on every render"
}
export function Plain({ pick }: { pick: () => void }) {
  return <Row onPick={pick} />;
}
"#,
    );
}

#[test]
fn component_defined_in_render() {
    example_tsx(
        "component-defined-in-render",
        r#"
export function Page({ title }: { title: string }) {
  const Header = () => <h1>{title}</h1>; // want "`Header` is a new component on every render"
  return <main><Header /></main>;
}
"#,
    );
}

#[test]
fn component_name_not_pascal_case() {
    example_tsx(
        "component-name-not-pascal-case",
        r#"
declare const My_Button: () => null;
declare const UserCard: () => null;
export const A = () => <My_Button />; // want "the component `My_Button` is not named in PascalCase"
export const B = () => <UserCard />;
"#,
    );
}

#[test]
fn lowercase_tag_names_local_component() {
    example_tsx(
        "lowercase-tag-names-local-component",
        r#"
function banner() {
  return <p>hello</p>;
}
export const A = () => <banner />; // want "`<banner>` renders an HTML element, not the function `banner`"
export const B = () => <p>{banner()}</p>;
"#,
    );
}

#[test]
fn async_effect_callback() {
    example_tsx(
        "async-effect-callback",
        r#"
import { useEffect } from "react";
export function Feed({ load }: { load: () => Promise<void> }) {
  useEffect(async () => { // want "this async effect returns a promise"
    await load();
  }, [load]);
  useEffect(() => {
    void load();
  }, [load]);
  return null;
}
"#,
    );
}

#[test]
fn hook_in_plain_function() {
    example_tsx(
        "hook-in-plain-function",
        r#"
import { useState } from "react";
function makeCounter() {
  const [n] = useState(0); // want "`useState` is called outside a component or hook"
  return n;
}
export function useCounter() {
  const [n] = useState(0);
  return n + makeCounter();
}
"#,
    );
}

#[test]
fn hook_in_nested_callback() {
    example_tsx(
        "hook-in-nested-callback",
        r#"
import { useEffect, useState, useContext, createContext } from "react";
const Ctx = createContext(0);
export function Panel({ ids }: { ids: number[] }) {
  useEffect(() => {
    useContext(Ctx); // want "`useContext` is called inside a callback"
  }, []);
  const [n] = useState(0);
  return <ul>{ids.map((id) => <li key={id}>{n}</li>)}</ul>;
}
"#,
    );
}

#[test]
fn effect_without_dependencies_sets_state() {
    example_tsx(
        "effect-without-dependencies-sets-state",
        r#"
import { useEffect, useState } from "react";
export function Width() {
  const [w, setW] = useState(0);
  useEffect(() => {
    setW(window.innerWidth); // want "this effect has no dependency list and sets state"
  });
  useEffect(() => {
    setW(window.innerWidth);
  }, []);
  return <p>{w}</p>;
}
"#,
    );
}

#[test]
fn memo_without_dependencies() {
    example_tsx(
        "memo-without-dependencies",
        r#"
import { useMemo } from "react";
export function Total({ items }: { items: number[] }) {
  const sum = useMemo(() => items.reduce((a, b) => a + b, 0)); // want "`useMemo` without a dependency list"
  const max = useMemo(() => Math.max(...items), [items]);
  return <p>{sum + max}</p>;
}
"#,
    );
}

#[test]
fn debounce_recreated_each_render() {
    example_tsx(
        "debounce-recreated-each-render",
        r#"
import { debounce } from "lodash";
export function Search({ find }: { find: (q: string) => void }) {
  const run = debounce(find, 300); // want "this creates a new debounced function on every render"
  return <input onChange={(e) => run(e.target.value)} />;
}
"#,
    );
}

#[test]
fn unused_component_method() {
    example_tsx(
        "unused-component-method",
        r#"
import { Component } from "react";
class Panel extends Component {
  helper() { // want "`helper` is never used"
    return 1;
  }
  open = () => this.forceUpdate();
  render() {
    return <button type="button" onClick={this.open}>x</button>;
  }
}
export const panel = <Panel />;
"#,
    );
}

#[test]
fn effect_subscription_without_cleanup() {
    example_tsx(
        "effect-subscription-without-cleanup",
        r#"
import { useEffect, useState } from "react";
export function Clock() {
  const [now, setNow] = useState(Date.now());
  const [width, setWidth] = useState(0);
  useEffect(() => {
    setInterval(() => setNow(Date.now()), 1000); // want "this effect starts an interval and returns no cleanup to stop it"
  }, []);
  useEffect(() => {
    const onResize = () => setWidth(window.innerWidth);
    window.addEventListener("resize", onResize); // want "this effect adds a listener to `window` and returns no cleanup to remove it"
  }, []);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  useEffect(() => {
    const onKey = () => setNow(0);
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
  useEffect(() => {
    window.addEventListener("load", () => setNow(1), { once: true });
    setTimeout(() => setNow(2), 100);
  }, []);
  useEffect(() => {
    if (width > 100) {
      window.addEventListener("scroll", () => setNow(3));
    }
  }, [width]);
  return <p>{now}{width}</p>;
}
"#,
    );
}

#[test]
fn effect_updates_own_dependency() {
    example_tsx(
        "effect-updates-own-dependency",
        r#"
import { useEffect, useState } from "react";
export function List({ item }: { item: string }) {
  const [count, setCount] = useState(0);
  const [items, setItems] = useState<string[]>([]);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    setCount(count + 1); // want "this effect depends on `count` and changes it on every run, so it never stops"
  }, [count]);
  useEffect(() => {
    setItems([...items, item]); // want "this effect depends on `items` and changes it on every run, so it never stops"
  }, [items, item]);
  useEffect(() => setOpen((o) => !o), [open]); // want "this effect depends on `open` and changes it on every run, so it never stops"
  useEffect(() => {
    setItems(items.filter((i) => i !== item)); // want "this effect depends on `items` and changes it on every run, so it never stops"
  }, [item, items]);
  useEffect(() => {
    if (count < 10) {
      setCount(count + 1);
    }
  }, [count]);
  useEffect(() => {
    setCount(count + 1);
  }, [item]);
  useEffect(() => {
    setItems([...items]);
    setOpen(false);
    setCount(count * 1);
  }, [items, open, count]);
  return <p>{count}{items.length}{String(open)}</p>;
}
"#,
    );
}

#[test]
fn state_mutated_in_place() {
    example_tsx(
        "state-mutated-in-place",
        r#"
import { useState } from "react";
export function Todos() {
  const [todos, setTodos] = useState<{ done: boolean; title: string }[]>([]);
  const [form, setForm] = useState(() => ({ title: "", address: { city: "" } }));
  const [cache] = useState(() => new Map<string, string>());
  const [root, setRoot] = useState<HTMLElement | null>(null);
  const [stack, setStack] = useState(() => createStack());
  const add = (title: string) => {
    todos.push({ done: false, title }); // want "this changes the state `todos` in place, which React does not notice"
    setTodos(todos);
  };
  const finish = (i: number) => {
    todos[i].done = true; // want "this changes the state `todos` in place, which React does not notice"
    setTodos([...todos]);
  };
  const rename = (city: string) => {
    form.address.city = city; // want "this changes the state `form` in place, which React does not notice"
    setForm({ ...form });
  };
  const sortAll = () => setTodos((prev) => prev.sort((a, b) => a.title.localeCompare(b.title))); // want "this changes the state `prev` in place, which React does not notice"
  const fine = (title: string) => {
    setTodos([...todos, { done: false, title }]);
    setTodos((prev) => prev.map((t) => ({ ...t, done: true })));
    const copy = [...todos];
    copy.sort();
    cache.set(title, title);
    setForm({ ...form, title });
    if (root) {
      root.style.height = "10px";
      setRoot(root);
    }
    stack.push(title);
    setStack(stack);
  };
  return <ul onClick={() => { add("a"); finish(0); rename("b"); sortAll(); fine("c"); }}>{todos.map((t) => <li key={t.title}>{t.title}</li>)}</ul>;
}
function createStack() {
  return { push: (s: string) => s };
}
"#,
    );
}

#[test]
fn effect_fetch_race() {
    example_tsx(
        "effect-fetch-race",
        r#"
import { useEffect, useState } from "react";
import axios from "axios";
export function Profile({ id }: { id: string }) {
  const [user, setUser] = useState<unknown>(null);
  const [posts, setPosts] = useState<unknown[]>([]);
  const [all, setAll] = useState<unknown[]>([]);
  useEffect(() => { // want "this effect stores the answer of a request without dropping answers for old dependencies"
    fetch(`/users/${id}`).then((r) => r.json()).then(setUser);
  }, [id]);
  useEffect(() => { // want "this effect stores the answer of a request without dropping answers for old dependencies"
    async function load() {
      const res = await axios.get(`/posts?user=${id}`);
      setPosts(res.data);
    }
    load();
  }, [id]);
  useEffect(() => {
    let ignore = false;
    fetch(`/users/${id}`).then((r) => r.json()).then((u) => {
      if (!ignore) setUser(u);
    });
    return () => {
      ignore = true;
    };
  }, [id]);
  useEffect(() => {
    const controller = new AbortController();
    fetch(`/posts/${id}`, { signal: controller.signal }).then((r) => r.json()).then(setPosts);
  }, [id]);
  useEffect(() => {
    fetch("/all").then((r) => r.json()).then(setAll);
  }, []);
  return <p>{String(user)}{posts.length}{all.length}</p>;
}
"#,
    );
}
