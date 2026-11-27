mod common;

use common::example;

#[test]
fn debugger_call() {
    example(
        "debugger-call",
        r#"
import pdb
import ipdb as debugger


def work(x):
    breakpoint()  # want "`breakpoint` stops the program in a debugger"
    pdb.set_trace()  # want "`pdb.set_trace` stops"
    debugger.set_trace()  # want "`ipdb.set_trace` stops"
    return x


class Runner:
    def set_trace(self):
        self.set_trace()
"#,
    );
}
