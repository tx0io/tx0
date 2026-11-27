mod common;

use common::example_tsx;

#[test]
fn state_write_without_render() {
    example_tsx(
        "state-write-without-render",
        r#"
import { Component } from "react";
export class Counter extends Component<{}, { count: number }> {
  constructor(props: {}) {
    super(props);
    this.state = { count: 0 };
  }
  bump() {
    this.state.count = this.state.count + 1; // want "assigning to `this.state` does not render"
    this.setState({ count: 1 });
  }
  render() {
    return <p>{this.state.count}</p>;
  }
}
"#,
    );
}
