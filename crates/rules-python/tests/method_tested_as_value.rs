mod common;

use common::example;

#[test]
fn method_tested_as_value() {
    example(
        "method-tested-as-value",
        r#"
from abc import abstractmethod


class Job:
    def is_ready(self):
        return self.state == "ready"

    @abstractmethod
    def has_inputs(self):
        ...

    @property
    def done(self):
        return False

    def callback(self):
        pass

    def maybe(self):
        pass

    def run(self):
        if self.is_ready:  # want "`is_ready` is a method, so testing it without calling it is always true"
            return 1
        if not self.has_inputs and self.done:  # want "`has_inputs` is a method, so testing it without calling it is always true"
            return 2
        if self.is_ready():
            return 3
        if self.done:
            return 4
        if self.callback:
            return 5
        if self.maybe:  # want "`maybe` is a method, so testing it without calling it is always true"
            return 6

    def configure(self, maybe):
        self.callback = maybe


class Other:
    def check(self):
        return True

    check = check

    def run(self):
        while self.check:
            pass
"#,
    );
}
