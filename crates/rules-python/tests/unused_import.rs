mod common;

use common::example;

#[test]
fn unused_import() {
    example(
        "unused-import",
        r#"
import os
import sys  # want "`sys` is imported but never used"
from typing import List, Dict  # want "`Dict` is imported but never used"
from collections import OrderedDict as OrderedDict
from __future__ import annotations
import json as js  # want "`js` is imported but never used"

try:
    import numpy
except ImportError:
    numpy = None


def run(values: "List[int]"):
    return os.path.join(*values)
"#,
    );
}
